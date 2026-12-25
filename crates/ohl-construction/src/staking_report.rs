// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The stakes ([`crate::stakes`]) and the legs and guys ([`crate::legs`])
//! as CSV, as text (the command line) and as **a sheet per structure**:
//! one printable page each ([`ohl_document`]) with the structure's
//! staking row, a plan sketch of what is set out (inline SVG), the points,
//! the legs with the extension to choose and the guys. What is not on the
//! safe side is said on every sheet's first page.

use std::collections::HashMap;
use std::fmt::Write as _;

use ohl_core::text::csv_field;
use ohl_document::{Column, Document, Flag, Table, esc};
use ohl_line::Line;
use ohl_line::staking::{Staking, StakingRow, angle_text};

use crate::legs::{Choice, Fit, GuyRow, LegRow, Legs, Verdict, foot_name};
use crate::stakes::{Axes, Stake, StakeKind, Stakes};

/// `v` with `d` decimals, no minus before a zero.
fn num(v: f64, d: usize) -> String {
    let t = format!("{v:.d$}");
    match t.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_owned(),
        _ => t,
    }
}

/// An optional number, empty when none.
fn opt(v: Option<f64>, d: usize) -> String {
    v.map_or(String::new(), |v| num(v, d))
}

/// How the stakes are defined (said in every report).
pub fn stake_definitions(s: &Stakes) -> Vec<String> {
    let o = &s.options;
    let dist = |v: f64| {
        if v > 0.0 {
            format!("{} m", num(v, 2))
        } else {
            "none".into()
        }
    };
    vec![
        format!(
            "Reference stakes from the {}: left {}, right {}, ahead {}, back {}. Left and right \
             along the line's bisector at an angle structure (square to the line elsewhere; \
             the structure's own axes off the alignment's run), ahead and back square to them.",
            o.reference.name(),
            dist(o.left),
            dist(o.right),
            dist(o.ahead),
            dist(o.back)
        ),
        "Structure hub: the structure's centre at the ground as placed. Centreline hub: the \
         alignment's point at the structure's station (the same point unless the structure \
         stands beside the alignment)."
            .into(),
        "Station and offset along and from the alignment, horizontally (offset positive to the \
         right looking ahead). Distance (lead of a guy anchor): horizontal, from the structure \
         hub. Bearing: from the structure hub, degrees clockwise from grid north. From ahead: \
         degrees clockwise from the line ahead at the structure."
            .into(),
        "Ground: the terrain surface at the point; elevations in the line's height datum.".into(),
    ]
}

/// How the legs and guys are defined (said in every report).
pub fn leg_definitions(l: &Legs) -> Vec<String> {
    vec![
        format!(
            "Reveal: the foot's height above the ground straight below it (negative: in the \
             ground), asked between {} and {} m.",
            num(l.options.reveal_min, 2),
            num(l.options.reveal_max, 2)
        ),
        "To ground: along the leg's line (its leg member produced below the foot) from the \
         foot to the ground — positive: the leg is short of the ground by that much; \
         negative: the foot is in the ground. Total: the leg member's length plus it."
            .into(),
        "Extension to choose: of the type's extensions of the structure's own height, the one \
         as placed if every foot fits, else the one fitting nearest the middle of the range, \
         else the least deep one reaching the ground with every leg (said), else none (said \
         with by how much the least short one falls short). Never one leaving a leg short."
            .into(),
        "Guy: the line from its attachment through the type's anchor, produced or shortened \
         to the ground: the anchor on the ground, the straight length from the attachment, \
         the lead (horizontal, from the structure hub), the slope of the ground there along \
         the guy (positive rising away from the structure, over 1 m each way)."
            .into(),
    ]
}

/// What is not on the safe side in the legs and guys: what is left out,
/// why it can be unsafe, what makes it safe.
pub fn not_safe() -> Vec<String> {
    vec![
        "NOT ON THE SAFE SIDE — the ground under a foot. Left out: the ground's shape around \
         the foot (the foundation's width) and the surface's accuracy between its points; the \
         reveal is taken straight below the foot's centre. Why it can be unsafe: on a slope \
         the ground at the foundation's downhill edge is lower than below its centre, so the \
         foundation is shallower there than the reveal says. What makes it safe: keep the \
         least reveal above the foundation's half-width times the slope, and survey each \
         leg's spot before the foundations are set."
            .into(),
        "NOT ON THE SAFE SIDE — the structure as analysed. Left out: the line's checks and \
         the structure's analysis take the extension as placed; another extension chosen \
         here changes the legs' lengths, their buckling and the forces in them. Why it can \
         be unsafe: a longer leg buckles at a lower force than the one checked. What makes \
         it safe: set the extension chosen on the structure in the line and run the \
         structure checks again."
            .into(),
        "NOT ON THE SAFE SIDE — a guy longer than modelled. Left out: the guy's length found \
         here is not taken back into the structure's analysis, which has the type's anchor. \
         Why it can be unsafe: a longer guy of the same direction is softer (its stretch for \
         one force grows with its length), so the structure deflects more than analysed. \
         What makes it safe: where the length here is much longer than modelled (both are \
         listed), analyse the structure with the guy's length here. The length is the \
         straight line: the fittings' take-up sets the guy's sag and pretension on site."
            .into(),
    ]
}

/// The stakes as CSV: `alignment,structure,kind,label,station,offset,
/// easting,northing,ground,distance,bearing_deg,from_ahead_deg,
/// line_angle_deg` (m and degrees; empty: not there).
pub fn stakes_csv(s: &Stakes) -> String {
    let mut out = String::from(
        "alignment,structure,kind,label,station,offset,easting,northing,ground,distance,\
         bearing_deg,from_ahead_deg,line_angle_deg\n",
    );
    for x in &s.stakes {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{:.3},{:.3},{},{},{},{},{}",
            csv_field(&x.alignment),
            csv_field(&x.structure),
            csv_field(x.kind.name()),
            csv_field(&x.label),
            opt(x.station, 3),
            opt(x.offset, 3),
            x.position[0],
            x.position[1],
            opt(x.ground, 3),
            num(x.distance, 3),
            opt(x.bearing_deg, 4),
            opt(x.from_ahead_deg, 4),
            num(x.line_angle_deg, 4),
        );
    }
    out
}

/// The legs as CSV: `structure,joint,leg,easting,northing,elevation,
/// ground,reveal,fit,member,member_length,batter_deg,to_ground,total,
/// meets_easting,meets_northing,meets_elevation,note`.
pub fn legs_csv(l: &Legs) -> String {
    let mut out = String::from(
        "structure,joint,leg,easting,northing,elevation,ground,reveal,fit,member,member_length,\
         batter_deg,to_ground,total,meets_easting,meets_northing,meets_elevation,note\n",
    );
    for r in &l.legs {
        let m = |k: usize| opt(r.meets.map(|p| p[k]), 3);
        let _ = writeln!(
            out,
            "{},{},{},{:.3},{:.3},{:.3},{},{},{},{},{},{},{},{},{},{},{},{}",
            csv_field(&r.structure),
            csv_field(&r.joint),
            csv_field(&r.leg),
            r.foot[0],
            r.foot[1],
            r.foot[2],
            opt(r.ground, 3),
            opt(r.reveal, 3),
            csv_field(r.fit.name()),
            csv_field(r.member.as_deref().unwrap_or("")),
            opt(r.member_length, 3),
            num(r.batter_deg, 3),
            opt(r.to_ground, 3),
            opt(r.total(), 3),
            m(0),
            m(1),
            m(2),
            csv_field(&r.note),
        );
    }
    out
}

/// The extension choices as CSV: `structure,type,as_placed,verdict,
/// chosen,words`.
pub fn choices_csv(l: &Legs) -> String {
    let mut out = String::from("structure,type,as_placed,verdict,chosen,words\n");
    for c in &l.choices {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{}",
            csv_field(&c.structure),
            csv_field(&c.structure_type),
            csv_field(&c.current_name()),
            csv_field(verdict_name(c.verdict)),
            csv_field(&c.chosen.as_ref().map(|x| x.name()).unwrap_or_default()),
            csv_field(&c.words),
        );
    }
    out
}

/// A verdict in words.
pub fn verdict_name(v: Verdict) -> &'static str {
    match v {
        Verdict::Keep => "keep",
        Verdict::Change => "change",
        Verdict::Deeper => "deeper than asked",
        Verdict::NoneReaches => "none reaches",
        Verdict::NoGround => "no ground",
    }
}

/// The guys as CSV: `structure,member,attachment_joint,anchor_joint,
/// attachment_elevation,modelled_length,anchor_easting,anchor_northing,
/// anchor_elevation,length,lead,bearing_deg,angle_deg,slope_deg,note`.
pub fn guys_csv(l: &Legs) -> String {
    let mut out = String::from(
        "structure,member,attachment_joint,anchor_joint,attachment_elevation,modelled_length,\
         anchor_easting,anchor_northing,anchor_elevation,length,lead,bearing_deg,angle_deg,\
         slope_deg,note\n",
    );
    for g in &l.guys {
        let a = |k: usize| opt(g.anchor.map(|p| p[k]), 3);
        let _ = writeln!(
            out,
            "{},{},{},{},{:.3},{:.3},{},{},{},{},{},{},{},{},{}",
            csv_field(&g.structure),
            csv_field(&g.member),
            csv_field(&g.attachment_joint),
            csv_field(&g.anchor_joint),
            g.attachment[2],
            g.modelled_length,
            a(0),
            a(1),
            a(2),
            opt(g.length, 3),
            opt(g.lead, 3),
            opt(g.bearing_deg, 4),
            num(g.angle_deg, 3),
            opt(g.slope_deg, 3),
            csv_field(&g.note),
        );
    }
    out
}

/// The stakes as text, for the command line.
pub fn stakes_text(s: &Stakes) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<14} {:<10} {:<16} {:<14} {:>10} {:>8} {:>13} {:>13} {:>9} {:>8} {:>8}",
        "alignment",
        "structure",
        "stake",
        "label",
        "station",
        "offset",
        "easting",
        "northing",
        "ground",
        "dist.",
        "bearing"
    );
    for x in &s.stakes {
        let _ = writeln!(
            out,
            "{:<14} {:<10} {:<16} {:<14} {:>10} {:>8} {:>13.3} {:>13.3} {:>9} {:>8} {:>8}",
            x.alignment,
            x.structure,
            x.kind.name(),
            x.label,
            opt(x.station, 2),
            opt(x.offset, 2),
            x.position[0],
            x.position[1],
            opt(x.ground, 3),
            num(x.distance, 2),
            opt(x.bearing_deg, 2)
        );
    }
    for n in &s.notes {
        let _ = writeln!(out, "note: {n}");
    }
    out
}

/// The legs, choices and guys as text, for the command line.
pub fn legs_text(l: &Legs) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<10} {:<12} {:<4} {:>9} {:>9} {:>8} {:<20} {:>9} {:>9}",
        "structure", "joint", "leg", "foot z", "ground", "reveal", "fit", "to ground", "total"
    );
    for r in &l.legs {
        let _ = writeln!(
            out,
            "{:<10} {:<12} {:<4} {:>9.3} {:>9} {:>8} {:<20} {:>9} {:>9}",
            r.structure,
            r.joint,
            r.leg,
            r.foot[2],
            opt(r.ground, 3),
            opt(r.reveal, 3),
            r.fit.name(),
            opt(r.to_ground, 3),
            opt(r.total(), 3)
        );
    }
    if !l.choices.is_empty() {
        let _ = writeln!(out);
        for c in &l.choices {
            let _ = writeln!(out, "{} ({}): {}", c.structure, c.structure_type, c.words);
        }
    }
    if !l.guys.is_empty() {
        let _ = writeln!(
            out,
            "\n{:<10} {:<10} {:>9} {:>9} {:>9} {:>9} {:>7} {:>7}",
            "structure", "guy", "modelled", "length", "lead", "bearing", "angle", "slope"
        );
        for g in &l.guys {
            let _ = writeln!(
                out,
                "{:<10} {:<10} {:>9.3} {:>9} {:>9} {:>9} {:>7.2} {:>7}",
                g.structure,
                g.member,
                g.modelled_length,
                opt(g.length, 3),
                opt(g.lead, 3),
                opt(g.bearing_deg, 2),
                g.angle_deg,
                opt(g.slope_deg, 2)
            );
        }
    }
    for n in &l.notes {
        let _ = writeln!(out, "note: {n}");
    }
    out
}

/// The structures a sheet can be made of: every structure of the staking
/// table, once, in its order.
pub fn sheet_structures(staking: &Staking) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for r in &staking.rows {
        if seen.insert(r.structure.as_str()) {
            out.push(r.structure.clone());
        }
    }
    out
}

/// The structures of `staking` from `from` to `to` (both included, in
/// the table's order; either empty: from the first, to the last).
pub fn sheet_range(staking: &Staking, from: &str, to: &str) -> Result<Vec<String>, String> {
    let all = sheet_structures(staking);
    let find = |id: &str| {
        all.iter()
            .position(|s| s == id)
            .ok_or_else(|| format!("no structure \"{id}\" in the staking table"))
    };
    let a = if from.is_empty() { 0 } else { find(from)? };
    let b = if to.is_empty() {
        all.len().saturating_sub(1)
    } else {
        find(to)?
    };
    let (a, b) = (a.min(b), a.max(b));
    Ok(all.get(a..=b).map(<[String]>::to_vec).unwrap_or_default())
}

/// Each alignment's name (as the staking table gives it) and its points
/// in plan: what the sheets draw the centreline from.
pub type Paths = Vec<(String, Vec<ohl_line::Point>)>;

/// The alignments of `line` as the sheets draw them ([`Paths`]).
pub fn alignment_paths(line: &Line) -> Paths {
    line.alignment_views()
        .into_iter()
        .map(|v| {
            let name = if v.name.is_empty() {
                v.id.clone()
            } else {
                v.name.clone()
            };
            (name, ohl_line::route::positions(&v.alignment))
        })
        .collect()
}

/// A sheet per structure of `ids` (each on its own printed page), from
/// the staking table, the stakes and (when made) the legs and guys, the
/// centrelines from `paths` ([`alignment_paths`]). Expected cost: linear
/// in the structures (a few kB each).
pub fn sheets(
    paths: &Paths,
    staking: &Staking,
    stakes: &Stakes,
    legs: Option<&Legs>,
    ids: &[String],
    title: &str,
    date: &str,
) -> Document {
    let mut d = Document::new("Staking sheets", title, date);
    d.h2("What they hold");
    let mut what = stake_definitions(stakes);
    if let Some(l) = legs {
        what.extend(leg_definitions(l));
    }
    what.push(format!("{} structure(s), one page each.", ids.len()));
    d.list(what);
    if legs.is_some() {
        d.h2("Not on the safe side");
        d.list(not_safe());
    }
    let mut notes: Vec<String> = staking.notes.clone();
    notes.extend(stakes.notes.iter().cloned());
    if let Some(l) = legs {
        notes.extend(l.notes.iter().cloned());
    }
    d.h2("Notes");
    d.list(notes);
    let index = Index::of(paths, staking, stakes, legs);
    for id in ids {
        d.page_break();
        sheet(&mut d, &index, legs.is_some(), id);
    }
    d
}

/// Each structure's rows of the staking table, the stakes and the legs,
/// found once for all the sheets (each a lookup, not a search).
struct Index<'a> {
    /// Its first staking row (its first alignment).
    rows: HashMap<&'a str, &'a StakingRow>,
    /// Its directions, by structure and alignment.
    axes: HashMap<(&'a str, &'a str), &'a Axes>,
    /// Its points set out (the alignments' points left out).
    points: HashMap<&'a str, Vec<&'a Stake>>,
    legs: HashMap<&'a str, Vec<&'a LegRow>>,
    guys: HashMap<&'a str, Vec<&'a GuyRow>>,
    choices: HashMap<&'a str, &'a Choice>,
    /// The alignments by name.
    paths: HashMap<&'a str, &'a [ohl_line::Point]>,
}

impl<'a> Index<'a> {
    fn of(
        paths: &'a Paths,
        staking: &'a Staking,
        stakes: &'a Stakes,
        legs: Option<&'a Legs>,
    ) -> Self {
        let mut rows = HashMap::new();
        for r in &staking.rows {
            rows.entry(r.structure.as_str()).or_insert(r);
        }
        let mut axes = HashMap::new();
        for a in &stakes.axes {
            axes.entry((a.structure.as_str(), a.alignment.as_str()))
                .or_insert(a);
        }
        let mut points: HashMap<&str, Vec<&Stake>> = HashMap::new();
        for x in stakes
            .stakes
            .iter()
            .filter(|x| x.kind != StakeKind::AlignmentPoint)
        {
            points.entry(x.structure.as_str()).or_default().push(x);
        }
        let mut leg_rows: HashMap<&str, Vec<&LegRow>> = HashMap::new();
        let mut guys: HashMap<&str, Vec<&GuyRow>> = HashMap::new();
        let mut choices = HashMap::new();
        if let Some(l) = legs {
            for r in &l.legs {
                leg_rows.entry(r.structure.as_str()).or_default().push(r);
            }
            for g in &l.guys {
                guys.entry(g.structure.as_str()).or_default().push(g);
            }
            for c in &l.choices {
                choices.entry(c.structure.as_str()).or_insert(c);
            }
        }
        let mut by_name = HashMap::new();
        for (name, p) in paths {
            by_name.entry(name.as_str()).or_insert(p.as_slice());
        }
        Self {
            rows,
            axes,
            points,
            legs: leg_rows,
            guys,
            choices,
            paths: by_name,
        }
    }
}

/// One structure's sheet into `d`.
fn sheet(d: &mut Document, index: &Index<'_>, with_legs: bool, id: &str) {
    d.h2(format!("Structure {id}"));
    let Some(&row) = index.rows.get(id) else {
        d.note("Not in the staking table.");
        return;
    };
    let axes = index.axes.get(&(id, row.alignment.as_str())).copied();
    let choice = index.choices.get(id).copied();
    d.table(summary(row, axes, choice.map(|c| c.words.as_str())));
    let points: Vec<&Stake> = index
        .points
        .get(id)
        .map(|v| {
            v.iter()
                .filter(|x| x.alignment == row.alignment)
                .copied()
                .collect()
        })
        .unwrap_or_default();
    let guys: &[&GuyRow] = index.guys.get(id).map_or(&[], Vec::as_slice);
    if let Some(a) = axes {
        let path: &[ohl_line::Point] = index
            .paths
            .get(row.alignment.as_str())
            .copied()
            .unwrap_or(&[]);
        d.figure(
            plan_svg(row, a, &points, guys, path),
            "Plan, the line ahead upwards: the structure hub (+), the centreline (grey), \
             reference stakes (triangles), feet (squares), guy anchors (circles, their guys \
             dashed); the north arrow at the top right, the scale at the bottom left.",
        );
    }
    let mut t = Table::new(vec![
        Column::text("Point"),
        Column::text("Name"),
        Column::num("Station (m)"),
        Column::num("Offset (m)"),
        Column::num("Easting (m)"),
        Column::num("Northing (m)"),
        Column::num("Ground (m)"),
        Column::num("Distance (m)"),
        Column::num("Bearing (°)"),
        Column::num("From ahead (°)"),
    ]);
    t.caption = "Points set out".into();
    for x in &points {
        t.row(vec![
            x.kind.name().into(),
            x.label.clone(),
            opt(x.station, 2),
            opt(x.offset, 2),
            num(x.position[0], 3),
            num(x.position[1], 3),
            opt(x.ground, 3),
            num(x.distance, 2),
            opt(x.bearing_deg, 2),
            opt(x.from_ahead_deg, 2),
        ]);
    }
    d.table(t);
    if !with_legs {
        return;
    }
    let rows: &[&LegRow] = index.legs.get(id).map_or(&[], Vec::as_slice);
    if !rows.is_empty() {
        let mut t = Table::new(vec![
            Column::text("Leg"),
            Column::num("Foot (m)"),
            Column::num("Ground (m)"),
            Column::num("Reveal (m)"),
            Column::text("Fit"),
            Column::num("To ground (m)"),
            Column::num("Member (m)"),
            Column::num("Total (m)"),
            Column::num("Batter (°)"),
        ])
        .saying();
        t.caption = "Legs, with the extension as placed".into();
        for r in rows.iter().copied() {
            t.row_flagged(
                vec![
                    foot_name(&r.joint, &r.leg),
                    num(r.foot[2], 3),
                    opt(r.ground, 3),
                    opt(r.reveal, 3),
                    if r.note.is_empty() {
                        r.fit.name().into()
                    } else {
                        format!("{} — {}", r.fit.name(), r.note)
                    },
                    opt(r.to_ground, 3),
                    opt(r.member_length, 3),
                    opt(r.total(), 3),
                    num(r.batter_deg, 2),
                ],
                Flag::of(matches!(r.fit, Fit::Short | Fit::Deep), r.fit != Fit::Fits),
            );
        }
        d.table(t);
    }
    if let Some(c) = choice
        && c.tried.len() > 1
    {
        let mut t = Table::new(vec![Column::text("Extension"), Column::text("Reveals (m)")]);
        t.caption = "Extensions of this height tried".into();
        for x in &c.tried {
            let r: Vec<String> = x
                .reveals
                .iter()
                .map(|(j, l, r)| format!("{} {}", foot_name(j, l), opt(*r, 2)))
                .collect();
            let chosen = c
                .chosen
                .as_ref()
                .is_some_and(|y| y.extension == x.extension && y.legs == x.legs);
            t.row_flagged(
                vec![
                    if chosen {
                        format!("{} (chosen)", x.name())
                    } else {
                        x.name()
                    },
                    r.join(", "),
                ],
                false,
            );
        }
        d.table(t);
    }
    if !guys.is_empty() {
        let mut t = Table::new(vec![
            Column::text("Guy"),
            Column::num("Modelled (m)"),
            Column::num("Length (m)"),
            Column::num("Lead (m)"),
            Column::num("Bearing (°)"),
            Column::num("Angle (°)"),
            Column::num("Slope (°)"),
            Column::text("Note"),
        ]);
        t.caption = "Guys to the ground".into();
        for g in guys.iter().copied() {
            t.row_flagged(
                vec![
                    g.member.clone(),
                    num(g.modelled_length, 3),
                    opt(g.length, 3),
                    opt(g.lead, 3),
                    opt(g.bearing_deg, 2),
                    num(g.angle_deg, 2),
                    opt(g.slope_deg, 2),
                    g.note.clone(),
                ],
                Flag::of(false, g.anchor.is_none()),
            );
        }
        d.table(t);
    }
}

/// The structure's staking row as a table of two columns.
fn summary(row: &StakingRow, axes: Option<&Axes>, choice: Option<&str>) -> Table {
    let mut t = Table::new(vec![Column::text("Item"), Column::text("Value")]);
    let ty = match (&row.structure_type, &row.extension) {
        (Some(t), Some(e)) => format!("{t}, extension {e}"),
        (Some(t), None) => t.clone(),
        _ => "untyped".into(),
    };
    let mut add = |k: &str, v: String| t.row(vec![k.into(), v]);
    add("Type", ty);
    if let Some(c) = choice {
        add("Extension to choose", c.into());
    }
    if !row.alignment.is_empty() {
        add("Alignment", row.alignment.clone());
        add("Station (m)", opt(row.station, 2));
        add("Offset (m)", opt(row.offset, 2));
        add("Line angle", angle_text(row.line_angle_deg));
        add("Back span, ahead span (m)", {
            format!("{}, {}", opt(row.back_span, 2), opt(row.ahead_span, 2))
        });
    }
    add(
        "Easting, northing, elevation (m)",
        format!(
            "{}, {}, {}",
            num(row.position[0], 3),
            num(row.position[1], 3),
            num(row.position[2], 3)
        ),
    );
    add("Ground (m)", opt(row.ground, 3));
    add("Height adjustment (m)", num(row.height_adjust, 3));
    add(
        "Bearing of the structure ahead (°)",
        num(row.bearing_deg, 2),
    );
    if let Some(a) = axes {
        add(
            "Bearing of the line ahead (°)",
            format!(
                "{}{}",
                num(a.ahead_bearing_deg(), 2),
                if a.from_line {
                    ""
                } else {
                    " (the structure's own)"
                }
            ),
        );
        add("Structure turned from the line (°)", num(a.turned_deg, 2));
    }
    t
}

/// The sheet's plan sketch: the line ahead upwards, to scale.
fn plan_svg(
    row: &StakingRow,
    a: &Axes,
    points: &[&Stake],
    guys: &[&GuyRow],
    path: &[ohl_line::Point],
) -> String {
    let hub = [row.position[0], row.position[1]];
    // Plan → (across, along): right and ahead of the hub.
    let local = |p: [f64; 2]| {
        let (dx, dy) = (p[0] - hub[0], p[1] - hub[1]);
        [
            dx * a.right[0] + dy * a.right[1],
            dx * a.ahead[0] + dy * a.ahead[1],
        ]
    };
    let mut reach: f64 = 12.0;
    for x in points {
        let q = local(x.position);
        reach = reach.max(q[0].abs()).max(q[1].abs());
    }
    for g in guys {
        let q = local([g.attachment[0], g.attachment[1]]);
        reach = reach.max(q[0].abs()).max(q[1].abs());
    }
    let reach = reach * 1.2;
    let size = 420.0;
    let half = size / 2.0;
    let k = half / reach;
    let xy = |q: [f64; 2]| (half + q[0] * k, half - q[1] * k);
    let mut o = String::new();
    let _ = write!(
        o,
        "<svg viewBox=\"0 0 {size} {size}\" width=\"{size}\" height=\"{size}\" \
         font-family=\"sans-serif\" font-size=\"10\">\
         <rect x=\"0.5\" y=\"0.5\" width=\"{w}\" height=\"{w}\" fill=\"#fff\" stroke=\"#999\"/>",
        w = size - 1.0
    );
    // The alignment near the structure.
    if path.len() >= 2 {
        let pts: Vec<String> = path
            .iter()
            .map(|p| {
                let (x, y) = xy(local([p[0], p[1]]));
                format!("{x:.1},{y:.1}")
            })
            .collect();
        let _ = write!(
            o,
            "<polyline points=\"{}\" fill=\"none\" stroke=\"#888\" stroke-width=\"1.5\"/>",
            pts.join(" ")
        );
    }
    // The structure's own axes (its cross-arm direction), thin.
    let turn = a.turned_deg.to_radians();
    let arm = [turn.cos(), -turn.sin()];
    let (x0, y0) = xy([-arm[0] * reach * 0.3, -arm[1] * reach * 0.3]);
    let (x1, y1) = xy([arm[0] * reach * 0.3, arm[1] * reach * 0.3]);
    let _ = write!(
        o,
        "<line x1=\"{x0:.1}\" y1=\"{y0:.1}\" x2=\"{x1:.1}\" y2=\"{y1:.1}\" stroke=\"#36c\" \
         stroke-width=\"1\" stroke-dasharray=\"2 2\"/>"
    );
    for g in guys {
        let Some(an) = g.anchor else { continue };
        let (xa, ya) = xy(local([g.attachment[0], g.attachment[1]]));
        let (xb, yb) = xy(local([an[0], an[1]]));
        let _ = write!(
            o,
            "<line x1=\"{xa:.1}\" y1=\"{ya:.1}\" x2=\"{xb:.1}\" y2=\"{yb:.1}\" stroke=\"#555\" \
             stroke-dasharray=\"4 3\"/>"
        );
    }
    for x in points {
        let (px, py) = xy(local(x.position));
        let (mark, label) = match x.kind {
            StakeKind::StructureHub => (
                format!(
                    "<path d=\"M{:.1} {py:.1}H{:.1}M{px:.1} {:.1}V{:.1}\" stroke=\"#000\" \
                     stroke-width=\"1.5\"/>",
                    px - 6.0,
                    px + 6.0,
                    py - 6.0,
                    py + 6.0
                ),
                String::new(),
            ),
            StakeKind::CentrelineHub if x.distance < 0.01 => continue,
            StakeKind::CentrelineHub => (
                format!("<circle cx=\"{px:.1}\" cy=\"{py:.1}\" r=\"3\" fill=\"#888\"/>"),
                "CL".into(),
            ),
            StakeKind::Left | StakeKind::Right | StakeKind::Ahead | StakeKind::Back => (
                format!(
                    "<path d=\"M{px:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}Z\" fill=\"#c60\"/>",
                    py - 5.0,
                    px - 4.5,
                    py + 3.5,
                    px + 4.5,
                    py + 3.5
                ),
                match x.kind {
                    StakeKind::Left => "L",
                    StakeKind::Right => "R",
                    StakeKind::Ahead => "AH",
                    _ => "BK",
                }
                .into(),
            ),
            StakeKind::Foot => (
                format!(
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"6\" height=\"6\" fill=\"#36c\"/>",
                    px - 3.0,
                    py - 3.0
                ),
                x.label
                    .strip_prefix("leg ")
                    .and_then(|r| r.split(' ').next())
                    .unwrap_or(&x.label)
                    .to_owned(),
            ),
            StakeKind::Anchor => (
                format!(
                    "<circle cx=\"{px:.1}\" cy=\"{py:.1}\" r=\"4\" fill=\"none\" \
                     stroke=\"#070\" stroke-width=\"1.5\"/>"
                ),
                x.label.clone(),
            ),
            StakeKind::AlignmentPoint => continue,
        };
        o.push_str(&mark);
        if !label.is_empty() {
            let _ = write!(
                o,
                "<text x=\"{:.1}\" y=\"{:.1}\">{}</text>",
                px + 6.0,
                py - 5.0,
                esc(&label)
            );
        }
    }
    // North arrow: grid north in the sketch's axes, a head at its tip.
    let n = [a.right[1], a.ahead[1]];
    let (cx, cy) = (size - 36.0, 36.0);
    // On the page: along north (u) and square to it (v), y downwards.
    let (u, v) = ([n[0], -n[1]], [n[1], n[0]]);
    let at = |s: f64, t: f64| (cx + u[0] * s + v[0] * t, cy + u[1] * s + v[1] * t);
    let (tx, ty) = at(18.0, 0.0);
    let (bx, by) = at(-14.0, 0.0);
    let (lx, ly) = at(6.0, -5.0);
    let (rx, ry) = at(6.0, 5.0);
    let (nx, ny) = at(28.0, 0.0);
    let _ = write!(
        o,
        "<line x1=\"{bx:.1}\" y1=\"{by:.1}\" x2=\"{tx:.1}\" y2=\"{ty:.1}\" stroke=\"#000\" \
         stroke-width=\"1.5\"/><path d=\"M{tx:.1} {ty:.1}L{lx:.1} {ly:.1}L{rx:.1} {ry:.1}Z\"/>\
         <text x=\"{nx:.1}\" y=\"{:.1}\" text-anchor=\"middle\">N</text>",
        ny + 4.0
    );
    // Scale: a round length about a fifth of the width.
    let bar = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0]
        .into_iter()
        .rfind(|&b| b * k <= size / 5.0)
        .unwrap_or(1.0);
    let _ = write!(
        o,
        "<path d=\"M12 {y}h{w:.1}M12 {y0}v8M{x1:.1} {y0}v8\" stroke=\"#000\" \
         stroke-width=\"1.5\"/><text x=\"12\" y=\"{t}\">{bar} m</text>",
        y = size - 14.0,
        y0 = size - 18.0,
        w = bar * k,
        x1 = 12.0 + bar * k,
        t = size - 22.0
    );
    o.push_str("</svg>");
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::legs::tests::{library, line_with};
    use crate::legs::{LegOptions, legs};
    use crate::stakes::{StakeOptions, stakes};

    /// A guyed pole's sheet: one page after the first, its points, legs
    /// and guys, the plan with its anchors; the CSVs a header and a row per
    /// row; a range of structures.
    #[test]
    fn a_sheet_per_structure() {
        let lib = library();
        let line = line_with("G2", 0.0, 0.0);
        let flat = |_: f64, _: f64| Some(50.0);
        let table = ohl_line::staking::staking(&line, Some(&lib), &flat);
        let l = legs(&line, &lib, &flat, LegOptions::default(), 1, &|_| {});
        let s = stakes(&line, &table, Some(&l), StakeOptions::default(), &flat);
        let ids = sheet_range(&table, "", "").unwrap();
        assert_eq!(ids, ["S1"]);
        assert!(sheet_range(&table, "nowhere", "").is_err());
        let paths = alignment_paths(&line);
        let d = sheets(&paths, &table, &s, Some(&l), &ids, "legs", "2026-12-12");
        let h = d.html();
        assert_eq!(h.matches("<hr class=\"page\">").count(), 1);
        assert!(h.contains("Structure S1"));
        assert!(h.contains("Guys to the ground"));
        assert!(h.contains("NOT ON THE SAFE SIDE — a guy longer than modelled"));
        assert_eq!(h.matches("<circle cx=").count(), 2, "two anchors");
        assert!(!h.contains("00000"), "coordinates rounded");
        assert!(!h.contains("NaN"));
        assert_eq!(stakes_csv(&s).lines().count(), 1 + s.stakes.len());
        assert_eq!(legs_csv(&l).lines().count(), 1 + l.legs.len());
        assert_eq!(guys_csv(&l).lines().count(), 1 + l.guys.len());
        assert_eq!(choices_csv(&l).lines().count(), 1 + l.choices.len());
        assert!(stakes_text(&s).contains("guy anchor"));
        assert!(legs_text(&l).contains("Y1"));
    }
}
