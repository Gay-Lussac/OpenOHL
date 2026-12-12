// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Structure heights (roadmap O34): each structure's highest point and
//! its height above the ground, flagged above a limit (aviation marking).
//! The limit is optional data: given by the user (or a plugin), never
//! assumed; none given, nothing is checked, and the report says so.

use ohl_document::{Column, Document, Table};
use ohl_line::{Line, Point, Structure};

use crate::{Ground, fmt, opt};

/// A structure's height.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightRow {
    /// Its id, type, extension.
    pub id: String,
    /// See `id`.
    pub structure_type: String,
    /// See `id`.
    pub extension: String,
    /// Its position (the base), line coordinates.
    pub position: Point,
    /// The ground under its centre (none: no ground there).
    pub ground: Option<f64>,
    /// Its highest point modelled: its points, members and wire points
    /// (none modelled: its base).
    pub top: f64,
    /// Its height: the top above the lower of its base and the ground
    /// under its centre.
    pub height: f64,
    /// Above the limit (none: no limit given).
    pub above: Option<bool>,
}

/// The structure heights.
#[derive(Debug, Clone, PartialEq)]
pub struct Heights {
    /// The line's coordinate system.
    pub crs: String,
    /// Where the ground comes from (none: no ground).
    pub ground: Option<String>,
    /// The limit, m (none: not checked).
    pub limit: Option<f64>,
    /// Where the limit comes from, in words (`given in the window`).
    pub limit_source: String,
    /// The structures, in the line's order.
    pub rows: Vec<HeightRow>,
}

impl Heights {
    /// The structures above the limit.
    pub fn above(&self) -> usize {
        self.rows.iter().filter(|r| r.above == Some(true)).count()
    }
}

/// The highest point modelled of `s`: its points, members and wire
/// points; none: its base.
pub fn top_of(s: &Structure) -> f64 {
    s.points
        .iter()
        .map(|p| p.position[2])
        .chain(s.members.iter().flatten().map(|p| p[2]))
        .chain(s.wires.iter().map(|w| w.position[2]))
        .fold(s.position[2], f64::max)
}

/// The heights of the structures of `line` whose ids are in `ids` (none:
/// every structure), flagged above `limit` (m; none: not checked).
///
/// Expected cost: linear in the structures' points and members, and one
/// ground lookup per structure.
pub fn heights(
    line: &Line,
    ids: Option<&[String]>,
    ground: Option<Ground<'_>>,
    limit: Option<f64>,
    limit_source: &str,
) -> Heights {
    let wanted: Option<std::collections::HashSet<&str>> =
        ids.map(|v| v.iter().map(String::as_str).collect());
    let rows = line
        .structures
        .iter()
        .filter(|s| wanted.as_ref().is_none_or(|w| w.contains(s.id.as_str())))
        .map(|s| {
            let g = ground.and_then(|g| g.at(s.position));
            let top = top_of(s);
            let foot = g.map_or(s.position[2], |g| g.min(s.position[2]));
            let height = top - foot;
            HeightRow {
                id: s.id.clone(),
                structure_type: s.structure_type.clone().unwrap_or_default(),
                extension: s.extension.clone().unwrap_or_default(),
                position: s.position,
                ground: g,
                top,
                height,
                above: limit.map(|l| height > l),
            }
        })
        .collect();
    Heights {
        crs: line.crs.clone(),
        ground: ground.map(|g| g.words.to_owned()),
        limit,
        limit_source: limit_source.to_owned(),
        rows,
    }
}

/// How the heights are defined (said in every report).
pub fn definitions(h: &Heights) -> Vec<String> {
    vec![
        "Top: the highest point modelled of the structure — its points, the points of its \
         members and its wire points, as drawn (no deflection)."
            .into(),
        match &h.ground {
            Some(g) => format!(
                "Height: the top above the lower of the structure's base and the ground under \
                 its centre ({g}; empty: no ground there, the base taken)."
            ),
            None => "Height: the top above the structure's base (no ground loaded).".into(),
        },
        match h.limit {
            Some(l) => format!(
                "Limit: {} m above the ground ({}); a structure higher is flagged.",
                fmt(l, 2),
                h.limit_source
            ),
            None => "Limit: none given — the heights are not checked against any limit (an \
                     aviation height limit is given by the user or a design-code plugin, never \
                     assumed)."
                .into(),
        },
    ]
}

/// What is not on the safe side in the heights.
pub fn not_safe(h: &Heights) -> Vec<String> {
    let mut out = vec![
        "NOT ON THE SAFE SIDE — the wires are not in it. Left out: the spans' wires. Why it \
         can be unsafe: a span over a valley can stand higher above the ground than the \
         structures at its ends, and a marking limit may concern the wires too. What makes \
         it safe: read the wires' height above the ground in the profile (Plans & sheets › \
         Profile sheets) where the ground falls away under a span."
            .into(),
        "NOT ON THE SAFE SIDE — what is not modelled. Left out: fittings, lightning rods, \
         antennas and lights not modelled as points or members. Why it can be unsafe: they \
         stand above the highest point modelled. What makes it safe: add the highest fitting's \
         height to a structure close to the limit, or model it."
            .into(),
    ];
    if h.ground.is_some() {
        out.push(
            "NOT ON THE SAFE SIDE — the ground under the centre only. Left out: the ground \
             under the structure's feet and around it. Why it can be unsafe: on a slope the \
             ground beside the structure lies lower than under its centre, and a height taken \
             from there is larger. What makes it safe: for a structure close to the limit on \
             sloping ground, take the height from the lowest ground at its feet."
                .into(),
        );
    }
    out
}

/// The heights as one printable document.
pub fn document(h: &Heights, title: &str, date: &str) -> Document {
    let mut d = Document::new("Structure heights", title, date);
    d.h2("What it holds");
    d.list(definitions(h));
    d.list(not_safe(h));
    d.para(match h.limit {
        Some(l) => format!(
            "{} of {} structures above {} m.",
            h.above(),
            h.rows.len(),
            fmt(l, 2)
        ),
        None => format!("{} structures; no limit given: not checked.", h.rows.len()),
    });
    d.h2("Structures");
    d.table(table(h));
    d
}

/// The heights' table (rows above the limit flagged).
pub fn table(h: &Heights) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Type"),
        Column::text("Extension"),
        Column::num("X (m)"),
        Column::num("Y (m)"),
        Column::num("Base z (m)"),
        Column::num("Ground (m)"),
        Column::num("Top z (m)"),
        Column::num("Height (m)"),
        Column::text("Above the limit"),
    ]);
    for r in &h.rows {
        t.row_flagged(
            vec![
                r.id.clone(),
                r.structure_type.clone(),
                r.extension.clone(),
                fmt(r.position[0], 3),
                fmt(r.position[1], 3),
                fmt(r.position[2], 2),
                opt(r.ground, 2),
                fmt(r.top, 2),
                fmt(r.height, 2),
                flag_words(r.above).into(),
            ],
            r.above == Some(true),
        );
    }
    t
}

/// A row's flag in words.
pub fn flag_words(above: Option<bool>) -> &'static str {
    match above {
        Some(true) => "above",
        Some(false) => "no",
        None => "unchecked",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{example, survey};

    #[test]
    fn the_heights_are_flagged_above_a_given_limit_only() {
        let (line, _, _) = example();
        let terrain = survey();
        let ground = Ground {
            terrain: &terrain,
            words: "survey",
        };
        let none = heights(&line, None, Some(ground), None, "");
        assert_eq!(none.rows.len(), line.structures.len());
        assert!(none.rows.iter().all(|r| r.above.is_none()));
        assert_eq!(table(&none).rows.iter().filter(|r| r.1).count(), 0);
        let words = definitions(&none).join(" ");
        assert!(words.contains("none given"), "{words}");
        // Each top the highest point modelled, the height above the lower
        // of base and ground.
        for (r, s) in none.rows.iter().zip(&line.structures) {
            let g = terrain.height(s.position[0], s.position[1]);
            let foot = g.map_or(s.position[2], |g| g.min(s.position[2]));
            assert_eq!(r.height, r.top - foot);
            assert!(r.top >= s.position[2]);
            assert!(s.points.iter().all(|p| p.position[2] <= r.top));
        }
        // A limit between the lowest and the highest: some flagged.
        let mut hs: Vec<f64> = none.rows.iter().map(|r| r.height).collect();
        hs.sort_by(f64::total_cmp);
        let limit = (hs[0] + hs[hs.len() - 1]) / 2.0;
        let some = heights(&line, None, Some(ground), Some(limit), "given");
        let above = some.above();
        assert!(above > 0 && above < some.rows.len());
        assert_eq!(table(&some).rows.iter().filter(|r| r.1).count(), above);
        let html = document(&some, "Example", "2026-12-12").html();
        assert!(html.contains("tr class=\"flag\""));
        assert!(html.contains("NOT ON THE SAFE SIDE — the wires are not in it"));
        // Only the structures asked.
        let one = heights(&line, Some(&["T1".to_owned()]), None, None, "");
        assert_eq!(one.rows.len(), 1);
    }
}
