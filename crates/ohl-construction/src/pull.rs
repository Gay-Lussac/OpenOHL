// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Clipping offsets for one pull (roadmap O30.2): a wire pulled through
//! consecutive sections ([`crate::pick::pull_chain`]), each section
//! sagged in the blocks at the pull's sagging temperature and dead-ended,
//! then clipped in at the clipping temperature. Per structure the
//! clipping offset of its section's Sagging panel table
//! ([`ohl_line::sagging::sagging_table`],
//! [`ohl_sagtension::sagging::clipping_offsets`]): the distance along the
//! unstressed wire from the mark at the block to the point to clamp,
//! **positive ahead** (into the span ahead: the clamp point lies ahead of
//! the mark, wire taken out of the span ahead into the span behind),
//! zero at every dead-end; and their total. Post-processing only.

use std::time::Duration;

use ohl_cables::Library;
use ohl_core::budget::Budget;
use ohl_line::Line;
use ohl_line::sagging::SaggingOptions;

/// What a pull's offsets are made for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PullOptions {
    /// Wire temperature at sagging, °C.
    pub sag_temperature: f64,
    /// Wire temperature at clipping in, °C.
    pub clip_temperature: f64,
}

/// What a structure of the pull is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullPoint {
    /// The dead-end where the pull begins.
    Start,
    /// A suspension structure: the wire clamped in there.
    Suspension,
    /// A dead-end between two sections of the pull.
    Joint,
    /// The dead-end where the pull ends.
    End,
}

impl PullPoint {
    /// Its name as shown.
    pub fn name(self) -> &'static str {
        match self {
            PullPoint::Start => "dead-end, start",
            PullPoint::Suspension => "suspension",
            PullPoint::Joint => "dead-end between sections",
            PullPoint::End => "dead-end, end",
        }
    }
}

/// A structure of the pull.
#[derive(Debug, Clone, PartialEq)]
pub struct PullRow {
    /// Its id.
    pub structure: String,
    /// The section it is in (at a joint: the one ending there, then the
    /// one beginning).
    pub section: String,
    /// What it is.
    pub point: PullPoint,
    /// The clipping offset there, m along the unstressed wire, positive
    /// ahead (zero at a dead-end).
    pub offset: f64,
    /// The span ahead of it (none at the end): horizontal span, m.
    pub span_ahead: Option<f64>,
    /// Its horizontal tension at sagging, N (per wire of a bundle).
    pub tension_ahead: Option<f64>,
    /// Its sag at sagging, m.
    pub sag_ahead: Option<f64>,
}

/// The clipping offsets of one pull.
#[derive(Debug, Clone, PartialEq)]
pub struct Pull {
    /// Its sections, in order.
    pub sections: Vec<String>,
    /// The wire pulled.
    pub wire: String,
    /// What they are made for.
    pub options: PullOptions,
    /// How the sections lie in the blocks (the calculation options).
    pub blocks: ohl_line::InTheBlocks,
    /// Its structures, in order.
    pub rows: Vec<PullRow>,
    /// The offsets' sizes added up, m: the wire moved at all the clamps.
    pub total: f64,
    /// The largest offset in size: where, and how much (signed), m.
    pub largest: Option<(String, f64)>,
    /// What to look at.
    pub warnings: Vec<String>,
}

/// The clipping offsets of the pull through `sections` (in order, as
/// [`crate::pick::pull_chain`] gives them) of `line`.
///
/// Expected cost: one Sagging panel table per section (a still-air
/// section solve and five sag-tension solves, some 5–50 ms).
pub fn pull(
    line: &Line,
    library: &Library,
    sections: &[String],
    options: &PullOptions,
    cancel: Option<ohl_core::budget::CancelToken>,
) -> Result<Pull, String> {
    // The line's lookups made once (the same answers, found faster).
    ohl_line::lookups::indexed(line, Some(library), || {
        pull_in(line, library, sections, options, cancel)
    })
}

/// [`pull`] with the line's lookups open.
fn pull_in(
    line: &Line,
    library: &Library,
    sections: &[String],
    options: &PullOptions,
    cancel: Option<ohl_core::budget::CancelToken>,
) -> Result<Pull, String> {
    if sections.is_empty() {
        return Err("a pull needs a section".into());
    }
    let mut out = Pull {
        sections: sections.to_vec(),
        wire: String::new(),
        options: *options,
        blocks: crate::blocks_of(line, sections),
        rows: Vec::new(),
        total: 0.0,
        largest: None,
        warnings: Vec::new(),
    };
    let mut tensions: Vec<(String, f64)> = Vec::new();
    let wires = crate::pick::wires_of(line);
    for (k, id) in sections.iter().enumerate() {
        let section = line
            .sections
            .iter()
            .find(|s| &s.id == id)
            .ok_or_else(|| format!("no section {id}"))?;
        let wire = wires[section.id.as_str()].clone();
        if k == 0 {
            out.wire = wire.clone();
        } else if wire != out.wire {
            return Err(format!(
                "section {id} is strung with {wire}, the pull with {}: one pull is one wire",
                out.wire
            ));
        }
        if section.stringing.clipped() {
            out.warnings.push(format!(
                "section {id} is clipped in already: its offsets are those it would have \
                 sagged in the blocks"
            ));
        }
        let cable = library
            .get(&wire)
            .ok_or_else(|| format!("wire type {wire} not in the wire library"))?;
        let mut budget = Budget::new()
            .max_iterations(200)
            .time_limit(Duration::from_secs(60));
        if let Some(t) = &cancel {
            budget = budget.cancel_token(t.clone());
        }
        let table = ohl_loads::implausible::sagging_table(
            line,
            section,
            cable,
            &SaggingOptions {
                temperature: Some(options.sag_temperature),
                clip_temperature: Some(options.clip_temperature),
                ..SaggingOptions::default()
            },
            &budget,
        )
        .map_err(|e| format!("section {id}: {e}"))?;
        tensions.push((id.clone(), table.horizontal_tension));
        for w in table.warnings {
            out.warnings.push(format!("section {id}: {w}"));
        }
        let n = section.points.len();
        for (j, p) in section.points.iter().enumerate() {
            let ahead = table.spans.get(j);
            let at_end = j + 1 == n;
            let point = match (j, at_end, k == 0, k + 1 == sections.len()) {
                (0, _, true, _) => PullPoint::Start,
                // A joint is written once: with the section beginning there.
                (0, _, false, _) => PullPoint::Joint,
                (_, true, _, true) => PullPoint::End,
                (_, true, _, false) => continue,
                _ => PullPoint::Suspension,
            };
            let section_words = if point == PullPoint::Joint {
                format!("{} | {id}", sections[k - 1])
            } else {
                id.clone()
            };
            // The offset at structure j is span j-1's (after it).
            let offset = match point {
                PullPoint::Suspension => table.spans.get(j - 1).map_or(0.0, |s| s.clip_offset),
                _ => 0.0,
            };
            out.rows.push(PullRow {
                structure: p.structure.clone(),
                section: section_words,
                point,
                offset,
                span_ahead: (!at_end).then(|| ahead.map(|s| s.span)).flatten(),
                tension_ahead: (!at_end)
                    .then(|| ahead.map(|s| s.horizontal_tension))
                    .flatten(),
                sag_ahead: (!at_end).then(|| ahead.map(|s| s.sag)).flatten(),
            });
        }
    }
    let (lo, hi) = tensions
        .iter()
        .fold((f64::MAX, 0f64), |(a, b), (_, h)| (a.min(*h), b.max(*h)));
    if tensions.len() > 1 && hi > lo * 1.001 {
        out.warnings.push(format!(
            "the sections are strung at different tensions ({:.2} to {:.2} kN at sagging): \
             each is sagged to its own",
            lo / 1000.0,
            hi / 1000.0
        ));
    }
    out.total = out.rows.iter().map(|r| r.offset.abs()).sum();
    out.largest = out
        .rows
        .iter()
        .filter(|r| r.offset != 0.0)
        .max_by(|a, b| a.offset.abs().total_cmp(&b.offset.abs()))
        .map(|r| (r.structure.clone(), r.offset));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_line::sagging::sagging_table;

    /// A pull of one section gives its Sagging panel's offsets, each at
    /// the structure after its span; dead-ends zero.
    #[test]
    fn one_section_gives_its_sagging_table_offsets() {
        let (line, library) = crate::tests::example();
        let options = PullOptions {
            sag_temperature: 15.0,
            clip_temperature: 35.0,
        };
        let p = pull(&line, &library, &["S1".to_owned()], &options, None).unwrap();
        let section = line.sections.iter().find(|s| s.id == "S1").unwrap();
        let panel = sagging_table(
            &line,
            section,
            library.get("acsr-drake-26-7").unwrap(),
            &SaggingOptions {
                temperature: Some(15.0),
                clip_temperature: Some(35.0),
                ..SaggingOptions::default()
            },
            &Budget::new().max_iterations(200),
        )
        .unwrap();
        let ids: Vec<&str> = p.rows.iter().map(|r| r.structure.as_str()).collect();
        assert_eq!(ids, ["T1", "T2", "T3", "T4", "T5"]);
        assert_eq!(p.rows[0].point, PullPoint::Start);
        assert_eq!(p.rows[4].point, PullPoint::End);
        assert_eq!(p.rows[0].offset, 0.0);
        assert_eq!(p.rows[4].offset, 0.0);
        for k in 1..4 {
            assert_eq!(p.rows[k].point, PullPoint::Suspension);
            assert_eq!(p.rows[k].offset, panel.spans[k - 1].clip_offset);
            assert!(p.rows[k].offset.abs() > 1e-5, "an offset when warmer");
        }
        assert_eq!(p.rows[1].span_ahead, Some(panel.spans[1].span));
        assert!(p.rows[4].span_ahead.is_none());
        // The far dead-end's offset is zero by construction (rounding
        // only): written as 0.
        assert!(panel.spans[3].clip_offset.abs() < 1e-9);
        let total: f64 = panel.spans[..3].iter().map(|s| s.clip_offset.abs()).sum();
        assert!((p.total - total).abs() < 1e-12);
        assert!(p.largest.is_some());
        // Clipped at the sagging temperature: no offsets.
        let same = pull(
            &line,
            &library,
            &["S1".to_owned()],
            &PullOptions {
                sag_temperature: 15.0,
                clip_temperature: 15.0,
            },
            None,
        )
        .unwrap();
        assert!(same.total < 1e-9, "{}", same.total);
    }

    /// A pull of two sections joined at a dead-end: each section's
    /// offsets, the joint written once.
    #[test]
    fn two_sections_join_at_their_dead_end() {
        let country = ohl_synth::country(&ohl_synth::Settings {
            pylons: 60,
            section_spans: 4.0,
            ..Default::default()
        })
        .unwrap();
        let line = country.line;
        let library =
            ohl_cables::Library::load(&crate::tests::root().join("libraries/cables")).unwrap();
        let (first, next) = line
            .sections
            .iter()
            .filter(|s| s.points.len() > 2)
            .find_map(|s| {
                crate::pick::pull_ahead(&line, &s.id)
                    .ok()
                    .flatten()
                    .map(|n| (s.id.clone(), n))
            })
            .expect("a pull of two sections");
        let options = PullOptions {
            sag_temperature: 10.0,
            clip_temperature: 25.0,
        };
        let both = pull(
            &line,
            &library,
            &[first.clone(), next.clone()],
            &options,
            None,
        )
        .unwrap();
        let a = pull(
            &line,
            &library,
            std::slice::from_ref(&first),
            &options,
            None,
        )
        .unwrap();
        let b = pull(&line, &library, std::slice::from_ref(&next), &options, None).unwrap();
        assert_eq!(both.rows.len(), a.rows.len() + b.rows.len() - 1);
        let joint = &both.rows[a.rows.len() - 1];
        assert_eq!(joint.point, PullPoint::Joint);
        assert_eq!(joint.section, format!("{first} | {next}"));
        assert_eq!(joint.offset, 0.0);
        for (x, y) in both.rows.iter().zip(&a.rows) {
            if y.point == PullPoint::Suspension {
                assert_eq!(x.offset, y.offset);
            }
        }
        assert!((both.total - a.total - b.total).abs() < 1e-12);
    }
}
