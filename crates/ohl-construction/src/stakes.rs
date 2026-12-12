// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Staking, further** (roadmap O30.3): every point a survey crew sets
//! out at a structure, from the staking table ([`ohl_line::staking`]) and
//! the legs and guys on the ground ([`crate::legs`]).
//!
//! Per structure and alignment ([`Stake`], in station order along each
//! alignment, the alignment's points among them):
//! - the **structure hub** (its centre at the ground) and the
//!   **centreline hub** (the point of the alignment at its station: the
//!   same point unless the structure stands beside the alignment);
//! - **reference stakes** left and right of the hub (or the centreline
//!   hub), and ahead and back of it, at the distances asked
//!   ([`StakeOptions`]): left and right along the line's **bisector** at an
//!   angle structure (square to the line elsewhere), ahead and back
//!   square to them — so a crew finds the hub again from the four stakes,
//!   and the structure's direction from the left and right ones;
//! - each **foot** (as the staking table places it) and each **guy
//!   anchor on the ground** ([`crate::legs::GuyRow::anchor`]) with its
//!   **lead** (horizontal distance from the structure hub) and bearing;
//! - the **alignment's points** (hubs at the angle points), with their
//!   line angle.
//!
//! Every point with its station and offset along the alignment, its
//! coordinates, the ground there, its distance and bearing from the
//! structure hub and its angle from the line ahead. Structures on no
//! alignment take their own axes and have no station.

use std::collections::HashMap;

use ohl_line::route::{point_at, positions, project};
use ohl_line::staking::Staking;
use ohl_line::{Line, Point};

use crate::legs::{Ground, Legs};

/// Which point the reference stakes are set from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
pub enum Reference {
    /// The structure's centre (default).
    #[default]
    StructureHub,
    /// The alignment's point at the structure's station.
    CentrelineHub,
}

impl Reference {
    /// In words.
    pub fn name(self) -> &'static str {
        match self {
            Reference::StructureHub => "structure hub",
            Reference::CentrelineHub => "centreline hub",
        }
    }
}

/// What is set out at each structure.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct StakeOptions {
    /// Left reference stake's distance, m (0: none).
    pub left: f64,
    /// Right reference stake's distance, m (0: none).
    pub right: f64,
    /// Ahead reference stake's distance, m (0: none).
    pub ahead: f64,
    /// Back reference stake's distance, m (0: none).
    pub back: f64,
    /// The point they are set from.
    pub reference: Reference,
    /// The feet listed.
    pub feet: bool,
    /// The guy anchors listed.
    pub anchors: bool,
    /// The alignments' points listed.
    pub alignment_points: bool,
}

impl Default for StakeOptions {
    fn default() -> Self {
        Self {
            left: 10.0,
            right: 10.0,
            ahead: 0.0,
            back: 0.0,
            reference: Reference::StructureHub,
            feet: true,
            anchors: true,
            alignment_points: true,
        }
    }
}

impl StakeOptions {
    /// Refused when a distance is negative or not finite.
    pub fn check(&self) -> Result<(), String> {
        for (name, v) in [
            ("left", self.left),
            ("right", self.right),
            ("ahead", self.ahead),
            ("back", self.back),
        ] {
            if !v.is_finite() || v < 0.0 {
                return Err(format!(
                    "the {name} reference stake's distance must be 0 or more"
                ));
            }
        }
        Ok(())
    }
}

/// What a stake marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum StakeKind {
    /// A point of the alignment (an angle point, an end).
    AlignmentPoint,
    /// The structure's centre at the ground.
    StructureHub,
    /// The alignment's point at the structure's station.
    CentrelineHub,
    /// Left reference stake.
    Left,
    /// Right reference stake.
    Right,
    /// Ahead reference stake.
    Ahead,
    /// Back reference stake.
    Back,
    /// A foot of the structure.
    Foot,
    /// A guy's anchor on the ground.
    Anchor,
}

impl StakeKind {
    /// In words, for the tables.
    pub fn name(self) -> &'static str {
        match self {
            StakeKind::AlignmentPoint => "alignment point",
            StakeKind::StructureHub => "structure hub",
            StakeKind::CentrelineHub => "centreline hub",
            StakeKind::Left => "left reference",
            StakeKind::Right => "right reference",
            StakeKind::Ahead => "ahead reference",
            StakeKind::Back => "back reference",
            StakeKind::Foot => "foot",
            StakeKind::Anchor => "guy anchor",
        }
    }
}

/// One point set out.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Stake {
    /// The alignment's name (empty: on none).
    pub alignment: String,
    /// The structure (empty: an alignment point without one).
    pub structure: String,
    /// What it marks.
    pub kind: StakeKind,
    /// Its name: the joint of a foot, the guy of an anchor, the point of
    /// the alignment; empty for the others.
    pub label: String,
    /// Station along the alignment, m, as shown (none: on no alignment).
    pub station: Option<f64>,
    /// Horizontal distance from the alignment, m, positive to the right
    /// looking ahead.
    pub offset: Option<f64>,
    /// Easting, northing, m.
    pub position: [f64; 2],
    /// The ground there, m (none: outside the surface); the structure
    /// hub's is its elevation as placed when there is no ground.
    pub ground: Option<f64>,
    /// Horizontal distance from the structure hub, m (the lead of a guy
    /// anchor).
    pub distance: f64,
    /// Bearing from the structure hub, degrees clockwise from grid north
    /// (none: at the hub).
    pub bearing_deg: Option<f64>,
    /// Angle from the line ahead at the structure, degrees clockwise
    /// (none: at the hub, or an alignment point).
    pub from_ahead_deg: Option<f64>,
    /// The line angle at an alignment point, degrees, positive turning
    /// right (0 for the others).
    pub line_angle_deg: f64,
}

/// The directions set out at one structure on one alignment.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Axes {
    /// The alignment's name (empty: on none).
    pub alignment: String,
    /// The structure.
    pub structure: String,
    /// The line's direction ahead there (unit, plan): along the bisector's
    /// square at an angle.
    pub ahead: [f64; 2],
    /// To the right of it (unit, plan): the bisector at an angle.
    pub right: [f64; 2],
    /// Whether they are the line's (on the alignment's run) or the
    /// structure's own (off the run, on no alignment).
    pub from_line: bool,
    /// The structure's own ahead direction turned from the line's,
    /// degrees, clockwise positive (0 when it stands on the bisector).
    pub turned_deg: f64,
    /// The centreline hub (none: on no alignment).
    pub centreline_hub: Option<[f64; 2]>,
}

impl Axes {
    /// The bearing of the line ahead, degrees clockwise from grid north.
    pub fn ahead_bearing_deg(&self) -> f64 {
        bearing(self.ahead)
    }
}

/// The stakes of a line.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Stakes {
    /// Every point, alignment by alignment in station order (a structure's
    /// points together), then the structures on no alignment.
    pub stakes: Vec<Stake>,
    /// The directions at each structure and alignment, in the order of
    /// [`Self::stakes`].
    pub axes: Vec<Axes>,
    /// What was assumed or left out, in words.
    pub notes: Vec<String>,
    /// What was asked.
    pub options: StakeOptions,
}

impl Stakes {
    /// The directions at structure `id` (on its first alignment).
    pub fn axes_of(&self, id: &str) -> Option<&Axes> {
        self.axes.iter().find(|a| a.structure == id)
    }
}

/// The bearing of plan direction `d`, degrees clockwise from grid north
/// (0–360).
pub fn bearing(d: [f64; 2]) -> f64 {
    let b = d[0].atan2(d[1]).to_degrees().rem_euclid(360.0) + 0.0;
    if b >= 360.0 - 1e-9 { 0.0 } else { b }
}

fn unit(v: [f64; 2]) -> Option<[f64; 2]> {
    let n = v[0].hypot(v[1]);
    (n > 1e-9).then(|| [v[0] / n, v[1] / n])
}

/// The line's direction at a structure from its back and ahead
/// neighbours' positions: the sum of the two spans' directions (square to
/// the bisector), or the one there is.
fn line_ahead(back: Option<Point>, at: Point, ahead: Option<Point>) -> Option<[f64; 2]> {
    let d = |a: Point, b: Point| unit([b[0] - a[0], b[1] - a[1]]);
    let u1 = back.and_then(|b| d(b, at));
    let u2 = ahead.and_then(|a| d(at, a));
    match (u1, u2) {
        (Some(a), Some(b)) => unit([a[0] + b[0], a[1] + b[1]]).or(Some(b)),
        (a, b) => a.or(b),
    }
}

/// An alignment as the stakes need it.
struct View {
    name: String,
    polyline: Vec<Point>,
    stationing: ohl_line::Stationing,
    /// Each structure of its run: the structures before and after it.
    neighbours: HashMap<String, (Option<String>, Option<String>)>,
    points: Vec<ohl_line::AlignmentPoint>,
}

/// A structure's points at its raw station along an alignment, and its
/// directions there.
type Placed = (f64, Vec<Stake>, Option<Axes>);

/// The stakes of `line` from its staking table `staking` and (for the
/// guy anchors) its legs and guys `legs`, the ground from `ground`.
pub fn stakes(
    line: &Line,
    staking: &Staking,
    legs: Option<&Legs>,
    options: StakeOptions,
    ground: Ground<'_>,
) -> Stakes {
    let mut out = Stakes {
        options,
        ..Stakes::default()
    };
    let views: Vec<View> = line
        .alignment_views()
        .into_iter()
        .map(|v| {
            let run: Vec<String> = v.run().cloned().collect();
            let mut neighbours = HashMap::with_capacity(run.len());
            for (k, s) in run.iter().enumerate() {
                let back = k.checked_sub(1).map(|i| run[i].clone());
                let ahead = run.get(k + 1).cloned();
                neighbours.insert(s.clone(), (back, ahead));
            }
            View {
                name: if v.name.is_empty() {
                    v.id.clone()
                } else {
                    v.name.clone()
                },
                polyline: positions(&v.alignment),
                stationing: v.stationing.clone(),
                neighbours,
                points: v.alignment,
            }
        })
        .collect();
    let feet_of: HashMap<&str, Vec<&ohl_line::staking::StakingFoot>> =
        staking.feet.iter().fold(HashMap::new(), |mut m, f| {
            m.entry(f.structure.as_str()).or_default().push(f);
            m
        });
    let guys_of: HashMap<&str, Vec<&crate::legs::GuyRow>> = legs
        .map(|l| {
            l.guys
                .iter()
                .fold(HashMap::new(), |mut m: HashMap<&str, Vec<_>>, g| {
                    m.entry(g.structure.as_str()).or_default().push(g);
                    m
                })
        })
        .unwrap_or_default();
    // Per alignment: (raw station, its points) to put in order.
    let mut groups: Vec<Vec<Placed>> = (0..=views.len()).map(|_| Vec::new()).collect();
    let mut not_on_line = 0;
    // The structures and alignments by name (the first of a name).
    let mut by_id: HashMap<&str, &ohl_line::Structure> = HashMap::new();
    for s in &line.structures {
        by_id.entry(s.id.as_str()).or_insert(s);
    }
    let mut view_of: HashMap<&str, usize> = HashMap::new();
    for (k, v) in views.iter().enumerate() {
        view_of.entry(v.name.as_str()).or_insert(k);
    }
    for row in &staking.rows {
        let Some(&s) = by_id.get(row.structure.as_str()) else {
            continue;
        };
        let k = if row.alignment.is_empty() {
            views.len()
        } else {
            view_of
                .get(row.alignment.as_str())
                .copied()
                .unwrap_or(views.len())
        };
        let view = views.get(k);
        let hub = [s.position[0], s.position[1]];
        let (own_right, own_ahead) = ohl_line::links::axes(s.orientation_deg);
        let line_dir = view.and_then(|v| {
            let (b, a) = v.neighbours.get(&s.id)?;
            let pos = |id: &Option<String>| {
                id.as_ref()
                    .and_then(|i| by_id.get(i.as_str()))
                    .map(|x| x.position)
            };
            line_ahead(pos(b), s.position, pos(a))
        });
        let (ahead, right, from_line) = match line_dir {
            Some(t) => (t, [t[1], -t[0]], true),
            None => {
                not_on_line += 1;
                (own_ahead, own_right, false)
            }
        };
        let turned = {
            let d = bearing(own_ahead) - bearing(ahead);
            let d = (d + 180.0).rem_euclid(360.0) - 180.0;
            if d.abs() < 1e-6 { 0.0 } else { d }
        };
        let raw = view.map(|v| project(&v.polyline, s.position).0);
        let centreline_hub = view.zip(raw).map(|(v, st)| point_at(&v.polyline, st, 0.0));
        let from = match (options.reference, centreline_hub) {
            (Reference::CentrelineHub, Some(c)) => c,
            _ => hub,
        };
        let ahead_bearing = bearing(ahead);
        let mk = |kind: StakeKind, label: &str, p: [f64; 2], z: Option<f64>| {
            let (dx, dy) = (p[0] - hub[0], p[1] - hub[1]);
            let distance = dx.hypot(dy);
            let at_hub = distance < 1e-6;
            let b = (!at_hub).then(|| bearing([dx, dy]));
            let (station, offset) = match view {
                Some(v) => {
                    let (st, off) = project(&v.polyline, [p[0], p[1], 0.0]);
                    (Some(v.stationing.shown(st)), Some(clean(off)))
                }
                None => (None, None),
            };
            Stake {
                alignment: row.alignment.clone(),
                structure: s.id.clone(),
                kind,
                label: label.to_owned(),
                station,
                offset,
                position: p,
                ground: z,
                distance: if at_hub { 0.0 } else { distance },
                bearing_deg: b,
                from_ahead_deg: b.map(|b| clean((b - ahead_bearing).rem_euclid(360.0))),
                line_angle_deg: 0.0,
            }
        };
        let mut list = vec![mk(
            StakeKind::StructureHub,
            "",
            hub,
            ground(hub[0], hub[1]).or(Some(s.position[2])),
        )];
        if let Some(c) = centreline_hub {
            list.push(mk(StakeKind::CentrelineHub, "", c, ground(c[0], c[1])));
        }
        for (kind, d, dir) in [
            (StakeKind::Left, options.left, [-right[0], -right[1]]),
            (StakeKind::Right, options.right, right),
            (StakeKind::Ahead, options.ahead, ahead),
            (StakeKind::Back, options.back, [-ahead[0], -ahead[1]]),
        ] {
            if d > 0.0 {
                let p = [from[0] + d * dir[0], from[1] + d * dir[1]];
                list.push(mk(kind, "", p, ground(p[0], p[1])));
            }
        }
        if options.feet {
            for f in feet_of.get(s.id.as_str()).into_iter().flatten() {
                let label = crate::legs::foot_name(&f.joint, &f.leg);
                list.push(mk(
                    StakeKind::Foot,
                    &label,
                    [f.position[0], f.position[1]],
                    f.ground,
                ));
            }
        }
        if options.anchors {
            for g in guys_of.get(s.id.as_str()).into_iter().flatten() {
                if let Some(a) = g.anchor {
                    list.push(mk(StakeKind::Anchor, &g.member, [a[0], a[1]], Some(a[2])));
                }
            }
        }
        let axes = Axes {
            alignment: row.alignment.clone(),
            structure: s.id.clone(),
            ahead,
            right,
            from_line,
            turned_deg: turned,
            centreline_hub,
        };
        groups[k].push((raw.unwrap_or(0.0), list, Some(axes)));
    }
    if options.alignment_points {
        for (k, v) in views.iter().enumerate() {
            let mut at = 0.0;
            for (i, p) in v.points.iter().enumerate() {
                if i > 0 {
                    let q = &v.points[i - 1].position;
                    at += (p.position[0] - q[0]).hypot(p.position[1] - q[1]);
                }
                let angle = match (i.checked_sub(1), v.points.get(i + 1)) {
                    (Some(b), Some(a)) => {
                        let b = v.points[b].position;
                        let (ax, ay) = (p.position[0] - b[0], p.position[1] - b[1]);
                        let (bx, by) =
                            (a.position[0] - p.position[0], a.position[1] - p.position[1]);
                        clean(-(ax * by - ay * bx).atan2(ax * bx + ay * by).to_degrees())
                    }
                    _ => 0.0,
                };
                let stake = Stake {
                    alignment: v.name.clone(),
                    structure: p.structure.clone().unwrap_or_default(),
                    kind: StakeKind::AlignmentPoint,
                    label: p.id.clone(),
                    station: Some(v.stationing.shown(at)),
                    offset: Some(0.0),
                    position: [p.position[0], p.position[1]],
                    ground: ground(p.position[0], p.position[1]),
                    distance: 0.0,
                    bearing_deg: None,
                    from_ahead_deg: None,
                    line_angle_deg: angle,
                };
                // Before a structure at the same station.
                groups[k].push((at - 1e-9, vec![stake], None));
            }
        }
    }
    for g in &mut groups {
        g.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, list, axes) in g.drain(..) {
            out.stakes.extend(list);
            out.axes.extend(axes);
        }
    }
    if not_on_line > 0 {
        out.notes.push(format!(
            "{not_on_line} structure row(s) off an alignment's run or on none: their reference \
             stakes set along the structure's own axes"
        ));
    }
    let turned = out.axes.iter().filter(|a| a.turned_deg.abs() > 0.5).count();
    if turned > 0 {
        out.notes.push(format!(
            "{turned} structure row(s) turned more than 0.5° from the line's bisector: the \
             reference stakes follow the line, the feet the structure (see the turn)"
        ));
    }
    if options.anchors && legs.is_none() {
        out.notes
            .push("guy anchors not listed: no structure library (legs and guys not made)".into());
    }
    out.notes.push(format!(
        "reference stakes from the {}: left and right along the line's bisector at an angle \
         (square to the line elsewhere), ahead and back square to them",
        options.reference.name()
    ));
    out
}

/// Rounding noise below a micrometre or a microdegree: 0.
fn clean(v: f64) -> f64 {
    if v.abs() < 1e-6 { 0.0 } else { v }
}

#[cfg(test)]
mod tests;
