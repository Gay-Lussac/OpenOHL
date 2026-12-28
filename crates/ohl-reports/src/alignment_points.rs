// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Alignment points (roadmap O34): every point of each alignment with its
//! station, its coordinates, the angle the line turns there, the bearing
//! and the length to the next point, and the structure standing on it.

use std::collections::BTreeSet;

use ohl_document::{Column, Document, Judgement, Table};
use ohl_line::route::{AT_VERTEX, AlignmentView, Plane};
use ohl_line::staking::angle_text;
use ohl_line::{Line, Point};

use crate::{Report, fmt, gis, opt};

/// One point of an alignment.
#[derive(Debug, Clone, PartialEq)]
pub struct PointRow {
    /// The point's id, and what it is in words.
    pub id: String,
    /// See `id`.
    pub description: String,
    /// The distance from the alignment's first point, m.
    pub distance: f64,
    /// The station shown (the start station and the equations in it).
    pub station: f64,
    /// Its position, line coordinates.
    pub position: Point,
    /// The angle the alignment turns there, degrees (to the right
    /// positive; none: an end).
    pub angle: Option<f64>,
    /// The bearing to the next point, degrees clockwise from grid north
    /// (none: the last).
    pub bearing: Option<f64>,
    /// The horizontal length to the next point, m (none: the last).
    pub length: Option<f64>,
    /// The structure it is tied to, else one standing on it (within
    /// [`AT_VERTEX`]).
    pub structure: Option<String>,
    /// Whether it is tied to that structure (and follows it).
    pub tied: bool,
}

/// One alignment.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentRows {
    /// Its id, name and route.
    pub id: String,
    /// See `id`.
    pub name: String,
    /// See `id`.
    pub route: String,
    /// Its horizontal length, m.
    pub length: f64,
    /// Its station equations in words (empty: none).
    pub equations: String,
    /// Its points, in order.
    pub points: Vec<PointRow>,
}

/// The alignments' points.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AlignmentPoints {
    /// The line's coordinate system.
    pub crs: String,
    /// The alignments.
    pub alignments: Vec<AlignmentRows>,
}

/// The points of the alignments of `line` whose ids are in `ids` (none:
/// every alignment).
///
/// Expected cost: per alignment, its points times its structures.
pub fn alignment_points(line: &Line, ids: Option<&BTreeSet<String>>) -> AlignmentPoints {
    AlignmentPoints {
        crs: line.crs.clone(),
        alignments: line
            .alignment_views()
            .iter()
            .filter(|v| ids.is_none_or(|i| i.contains(&v.id)))
            .map(|v| of_view(line, v))
            .collect(),
    }
}

fn of_view(line: &Line, view: &AlignmentView) -> AlignmentRows {
    let pts = &view.alignment;
    // The leg from point `k` to the next that is not on it: its unit
    // direction.
    let leg = |a: Point, b: Point| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = d[0].hypot(d[1]);
        (l > 0.0).then(|| ([d[0] / l, d[1] / l], l))
    };
    let before = |k: usize| {
        (0..k)
            .rev()
            .find_map(|j| leg(pts[j].position, pts[k].position))
    };
    let after = |k: usize| (k + 1..pts.len()).find_map(|j| leg(pts[k].position, pts[j].position));
    let standing = |p: Point| {
        view.structures.iter().find(|id| {
            line.structure(id)
                .is_some_and(|s| (s.position[0] - p[0]).hypot(s.position[1] - p[1]) <= AT_VERTEX)
        })
    };
    let mut distance = 0.0;
    let mut points = Vec::with_capacity(pts.len());
    for (k, p) in pts.iter().enumerate() {
        let next = pts
            .get(k + 1)
            .map(|q| (q.position[0] - p.position[0]).hypot(q.position[1] - p.position[1]));
        points.push(PointRow {
            id: p.id.clone(),
            description: p.description.clone(),
            distance,
            station: view.stationing.shown(distance),
            position: p.position,
            angle: before(k).zip(after(k)).map(|((a, _), (b, _))| {
                -(a[0] * b[1] - a[1] * b[0])
                    .atan2(a[0] * b[0] + a[1] * b[1])
                    .to_degrees()
            }),
            bearing: next.and(after(k)).map(|(ahead, _)| {
                Plane {
                    origin: [p.position[0], p.position[1]],
                    ahead,
                }
                .bearing_deg()
            }),
            length: next,
            structure: p
                .structure
                .clone()
                .or_else(|| standing(p.position).cloned()),
            tied: p.structure.is_some(),
        });
        distance += next.unwrap_or(0.0);
    }
    AlignmentRows {
        id: view.id.clone(),
        name: view.name.clone(),
        route: view.route.clone(),
        length: distance,
        equations: view.stationing.equations_text(),
        points,
    }
}

/// How the values are defined.
pub fn definitions(a: &AlignmentPoints) -> Vec<String> {
    let mut out = vec![
        format!(
            "Coordinates: the line's ({}); lengths and bearings are the horizontal ones on its \
             grid, not corrected to the ground.",
            if a.crs.is_empty() {
                "none named"
            } else {
                &a.crs
            }
        ),
        "Station: as shown along the alignment, with its start station and its station \
         equations; distance: from its first point, without them."
            .into(),
        "Angle: how much the alignment turns at the point, R to the right and L to the left \
         looking ahead. The line angle of a structure is the one between its spans, the same \
         where the structures stand on the points."
            .into(),
        "Structure: the one the point is tied to (it follows the structure), or one standing \
         within 1 cm of the point. Empty: no structure there."
            .into(),
    ];
    out.extend(
        a.alignments
            .iter()
            .filter(|x| !x.equations.is_empty())
            .map(|x| format!("Station equations of {}: {}.", x.name, x.equations)),
    );
    out
}

/// What it holds, in one line.
pub fn verdict(a: &AlignmentPoints) -> String {
    let points = || a.alignments.iter().flat_map(|x| &x.points);
    let without = points()
        .filter(|p| p.angle.is_some_and(|d| d.abs() >= 0.005) && p.structure.is_none())
        .count();
    format!(
        "{} alignment(s), {} points, {:.1} m together{}.",
        a.alignments.len(),
        points().count(),
        a.alignments.iter().map(|x| x.length).sum::<f64>(),
        match without {
            0 => String::new(),
            n => format!("; {n} angle point(s) without a structure"),
        }
    )
}

/// The table's columns; `named`: with the alignment's name (one table of
/// all).
fn columns(named: bool) -> Vec<Column> {
    let mut c = if named {
        vec![Column::text("Alignment"), Column::text("Route")]
    } else {
        Vec::new()
    };
    c.extend([
        Column::text("Point"),
        Column::num("Station (m)"),
        Column::num("Distance (m)"),
        Column::num("X (m)"),
        Column::num("Y (m)"),
        Column::num("Z (m)"),
        Column::text("Angle"),
        Column::num("Bearing to the next (°)"),
        Column::num("Length to the next (m)"),
        Column::text("Structure"),
        Column::text("Description"),
    ]);
    c
}

fn cells(p: &PointRow) -> Vec<String> {
    vec![
        p.id.clone(),
        fmt(p.station, 2),
        fmt(p.distance, 2),
        fmt(p.position[0], 3),
        fmt(p.position[1], 3),
        fmt(p.position[2], 2),
        p.angle.map_or(String::new(), angle_text),
        opt(p.bearing, 4),
        opt(p.length, 2),
        match &p.structure {
            Some(s) if p.tied => format!("{s} (tied)"),
            Some(s) => s.clone(),
            None => String::new(),
        },
        p.description.clone(),
    ]
}

/// Every alignment's points in one table.
pub fn table(a: &AlignmentPoints) -> Table {
    let mut t = Table::new(columns(true));
    for x in &a.alignments {
        for p in &x.points {
            let mut row = vec![x.name.clone(), x.route.clone()];
            row.extend(cells(p));
            t.row(row);
        }
    }
    t
}

/// The report of `a`.
pub fn report(a: &AlignmentPoints, title: &str, date: &str) -> Report {
    let mut d = Document::new("Alignment points", title, date);
    let notes = definitions(a);
    d.h2("What it holds");
    d.list(notes.clone());
    d.verdict(Judgement::ValuesOnly, verdict(a));
    for x in &a.alignments {
        d.h2(format!("{} (route {})", x.name, x.route));
        let mut t = Table::new(columns(false));
        for p in &x.points {
            t.row(cells(p));
        }
        d.table(t);
        d.para(format!(
            "{} points, {:.2} m from the first to the last.",
            x.points.len(),
            x.length
        ));
    }
    Report {
        document: d,
        table: table(a),
        others: Vec::new(),
        layers: Some(gis::alignment_layers(a).into()),
        verdict: verdict(a),
        not_safe: Vec::new(),
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::example;

    /// The example's two alignments: the lengths and angles by hand, the
    /// structures tied and standing there, a start station shown.
    #[test]
    fn the_example_by_hand() {
        let (mut line, ..) = example();
        line.alignments[0].start_station = 1000.0;
        let a = alignment_points(&line, None);
        assert_eq!(a.alignments.len(), 2);
        let main = &a.alignments[0];
        let s = |p: &PointRow| (p.structure.clone(), p.tied);
        assert_eq!(s(&main.points[0]), (Some("T1".into()), false));
        assert_eq!(s(&main.points[1]), (Some("T3".into()), true));
        assert_eq!(main.points[1].distance, 640.0);
        assert_eq!(main.points[1].station, 1640.0);
        assert_eq!(
            main.points[1].length,
            Some(610.580806867569_f64.hypot(107.6618701534968))
        );
        assert_eq!(main.points[2].length, None);
        // Turning left (north) by atan(107.66 / 610.58) = 10.0°.
        let angle = main.points[1].angle.unwrap();
        assert!((angle + 10.0).abs() < 1e-3, "{angle}");
        assert!((main.points[0].bearing.unwrap() - 90.0).abs() < 1e-9);
        assert!((main.points[1].bearing.unwrap() - 80.0).abs() < 1e-3);
        // The line angle at the structure there, as the alignment's own
        // stationing gives it.
        let at = line.alignment_views()[0].stations(&line).unwrap();
        let t3 = at.iter().find(|s| s.structure == "T3").unwrap();
        assert!((t3.line_angle_deg - angle).abs() < 1e-3);
        assert!((main.length - at.last().unwrap().station).abs() < 0.01);
        // Its scope, its page.
        let one = alignment_points(&line, Some(&["branch".to_owned()].into()));
        assert_eq!(one.alignments.len(), 1);
        let r = report(&a, "Example", "2026-12-25");
        assert_eq!(r.table.rows.len(), 6);
        assert!(r.document.html().contains("10.00° L"));
        assert_eq!(r.layers.unwrap().get().len(), 2);
    }
}
