// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Structure bodies as drawn in the line's views and drawings (display
//! only: nothing here is used by a calculation).
//!
//! A structure type at level 2 or 3 (members, or `[[body]]` polylines
//! making a 3D object, or a separate `.ohlfe` model) has a
//! [`DrawnBody`] per extension: its members as lines in the structure's
//! axes as placed — exactly [`StructureType::stick_parts`], the lines the
//! line itself is resolved with (feet on the ground, raised by the
//! extension) — and, where the member's section comes from the section
//! library with a profile, the member as a solid: the profile's outline
//! (fillets left out, round shapes as 16-sided polygons, tubes drawn
//! closed) about the member's axis through its centroid, turned as the
//! finite-element model turns it ([`Member::reference`], [`Member::roll`],
//! the angle's `orientation`). A type at level 1 has none: it is drawn
//! with its symbol.
//!
//! A pole at level 2 or 3 (a `[pole]` outline with diameters at two
//! heights, or a `.ohlp` file, [`StructureType::pole_detail`]) is drawn
//! with its outline ([`DrawnPole`]): its diameters by height (round as a
//! 16-sided polygon, a polygon with its sides and a flat facing the
//! structure's −y), tapered linearly between them, from the ground line
//! to its top (the part in the ground left out), solid or hollow as its
//! wall says (a `[pole]` at level 2 without a wall: drawn solid).
//!
//! The geometry is made once per type and extension ([`Bodies::load`]) and
//! only moved to each placed structure ([`DrawnBody::placed_lines`],
//! [`DrawnBody::placed_triangles`]): structures of one type share it. A
//! placed structure choosing its legs one by one from its type's set of
//! leg extensions (decided 2026-12-13) has its body made with them
//! ([`Bodies::with_legs`], [`Bodies::get_placed`]): the stick
//! ([`StructureType::stick_parts_legs`]) and the members' solids from the
//! type's model with those legs ([`Model::load_placed`]); a type whose
//! model is a separate `.ohlfe` file has no legs in it: its members drawn
//! as that model has them (its analysis says the legs are not modelled).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::sync::{Arc, OnceLock};

use ohl_sections::{SectionLibrary, Shape};
use ohl_structures::structures::to_global;
use ohl_structures::{LegChoice, PoleRef, PoleWall, StructureLibrary, StructureType};

use crate::model::{Member, Model, cross, norm, sub};

/// Sides of a round profile as drawn.
const ROUND_SIDES: usize = 16;

/// A line of a drawn body.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnMember {
    /// The member's id (none: a `[[body]]` polyline).
    pub id: Option<String>,
    /// Its points, structure axes as placed (feet at z = 0), m.
    pub points: Vec<[f64; 3]>,
    /// Its solid (triangles, structure axes as placed), when its section
    /// has a profile in the section library; empty otherwise.
    pub solid: Vec<[[f64; 3]; 3]>,
}

/// A placed structure's deflection, for drawing it deflected (plan of
/// 2026-11-15, phase 5b: the structures as deflected in the line's
/// reference case; display only).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BodyDeflection {
    /// Each joint of its model: its position (the model's axes, m) and
    /// its translation (structure axes, m).
    pub joints: Vec<([f64; 3], [f64; 3])>,
    /// Its pole's axis: each node's height above the ground line and its
    /// translation (structure axes, m), bottom to top.
    pub pole: Vec<(f64, [f64; 3])>,
}

impl BodyDeflection {
    /// The largest translation of a joint or of the pole's axis, m.
    pub fn largest(&self) -> f64 {
        self.joints
            .iter()
            .map(|j| j.1)
            .chain(self.pole.iter().map(|p| p.1))
            .map(norm)
            .fold(0.0, f64::max)
    }

    /// The pole axis' translation at height `z` (linear between its
    /// nodes, held beyond them); none without a pole.
    fn pole_at(&self, z: f64) -> Option<[f64; 3]> {
        let p = &self.pole;
        let (first, last) = (p.first()?, p.last()?);
        if z <= first.0 {
            return Some(first.1);
        }
        if z >= last.0 {
            return Some(last.1);
        }
        let k = p.windows(2).position(|w| z <= w[1].0)?;
        let (a, b) = (p[k], p[k + 1]);
        let t = if b.0 > a.0 {
            (z - a.0) / (b.0 - a.0)
        } else {
            0.0
        };
        Some(std::array::from_fn(|c| a.1[c] + t * (b.1[c] - a.1[c])))
    }

    /// The translation of the joint nearest `p` (a drawn point, `lift`
    /// above the model's axes).
    fn nearest(&self, p: [f64; 3], lift: f64) -> [f64; 3] {
        let mut best = (f64::INFINITY, [0.0; 3]);
        for (q, u) in &self.joints {
            let r = [p[0] - q[0], p[1] - q[1], p[2] - q[2] - lift];
            let d = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
            if d < best.0 {
                best = (d, *u);
            }
        }
        best.1
    }
}

/// A structure type's body as drawn, on one extension.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrawnBody {
    /// Its members and polylines.
    pub members: Vec<DrawnMember>,
    /// Its pole's outline (levels 2 and 3 of the pole).
    pub pole: Option<DrawnPole>,
}

impl DrawnBody {
    /// The body of `t` on `extension` (none: as written), its members'
    /// solids from `model` (the type's finite-element model on that
    /// extension, when it has one); none when `t` is at level 1 (no
    /// member, no 3D body, no model with members).
    pub fn of(t: &StructureType, extension: Option<&str>, model: Option<&Model>) -> Option<Self> {
        Self::of_legs(t, extension, &LegChoice::new(), model)
    }

    /// [`DrawnBody::of`] with each leg's own leg extension `legs` (a
    /// placed structure's; [`StructureType::stick_parts_legs`]), `model`
    /// made with them; empty: the same as [`DrawnBody::of`].
    pub fn of_legs(
        t: &StructureType,
        extension: Option<&str>,
        legs: &LegChoice,
        model: Option<&Model>,
    ) -> Option<Self> {
        let mut members: Vec<DrawnMember> = Vec::new();
        if !t.members.is_empty() || !t.body.is_empty() {
            for (id, points) in t.stick_parts_legs(extension, legs).ok()? {
                let solid = match (&id, model) {
                    (Some(id), Some(m)) => solid(m, id, &points),
                    _ => Vec::new(),
                };
                members.push(DrawnMember { id, points, solid });
            }
        }
        // Members of a separate model (the type has none of its own),
        // raised as the type's points are.
        if t.members.is_empty()
            && t.model.is_some()
            && let Some(m) = model
        {
            let lift = t.lift(extension).ok()?;
            for x in &m.members {
                let up = |k: usize| {
                    let p = m.nodes[k].point;
                    [p[0], p[1], p[2] + lift]
                };
                let points = vec![up(x.i), up(x.j)];
                let solid = solid(m, &x.id, &points);
                members.push(DrawnMember {
                    id: Some(x.id.clone()),
                    points,
                    solid,
                });
            }
        }
        let has_members = members.iter().any(|m| m.id.is_some());
        (has_members || t.body_is_3d()).then_some(Self {
            members,
            pole: None,
        })
    }

    /// Whether it has members or polylines (a pole alone has none).
    pub fn has_members(&self) -> bool {
        !self.members.is_empty()
    }

    /// This body deflected by `d` (display only): each point of a member
    /// moved by the translation of the model's joint at it (the drawn
    /// body and the model aligned at their lowest points — the feet; a
    /// point at no joint, a body polyline's, by the nearest joint's), a
    /// member's solid by its ends' translations, linear along it; the
    /// pole's outline ring by ring by its axis' translation at the ring's
    /// height. Without joints or a pole axis: unchanged.
    ///
    /// Expected cost: per drawn point a pass over the joints (a lattice
    /// tower of some hundred joints: well under a millisecond).
    pub fn deflected(&self, d: &BodyDeflection) -> DrawnBody {
        let mut out = self.clone();
        if !d.joints.is_empty() && !self.members.is_empty() {
            let drawn_low = self
                .members
                .iter()
                .flat_map(|m| m.points.iter().map(|p| p[2]))
                .fold(f64::INFINITY, f64::min);
            let model_low = d
                .joints
                .iter()
                .map(|j| j.0[2])
                .fold(f64::INFINITY, f64::min);
            let lift = if drawn_low.is_finite() && model_low.is_finite() {
                drawn_low - model_low
            } else {
                0.0
            };
            let add = |p: [f64; 3], u: [f64; 3]| [p[0] + u[0], p[1] + u[1], p[2] + u[2]];
            for m in &mut out.members {
                let moves: Vec<[f64; 3]> = m.points.iter().map(|p| d.nearest(*p, lift)).collect();
                if let (Some(&a), Some(&b), Some(&ua), Some(&ub)) = (
                    m.points.first(),
                    m.points.last(),
                    moves.first(),
                    moves.last(),
                ) {
                    let axis = sub(b, a);
                    let len2 = axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2];
                    for tri in &mut m.solid {
                        for q in tri.iter_mut() {
                            let r = sub(*q, a);
                            let t = if len2 > 0.0 {
                                ((r[0] * axis[0] + r[1] * axis[1] + r[2] * axis[2]) / len2)
                                    .clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let u: [f64; 3] = std::array::from_fn(|c| ua[c] + t * (ub[c] - ua[c]));
                            *q = add(*q, u);
                        }
                    }
                }
                for (p, u) in m.points.iter_mut().zip(moves) {
                    *p = add(*p, u);
                }
            }
        }
        if let Some(pole) = out.pole.as_mut()
            && !d.pole.is_empty()
        {
            pole.shift = pole
                .rings
                .iter()
                .map(|(z, _)| d.pole_at(*z).unwrap_or([0.0; 3]))
                .collect();
            pole.solid = pole.make_solid();
        }
        out
    }

    /// The lines placed at `at` (the structure's position raised by its
    /// height adjustment) turned by `rotation_deg`, as the line places
    /// them.
    pub fn placed_lines(&self, at: [f64; 3], rotation_deg: f64) -> Vec<Vec<[f64; 3]>> {
        self.members
            .iter()
            .map(|m| {
                m.points
                    .iter()
                    .map(|p| to_global(at, rotation_deg, *p))
                    .collect()
            })
            .collect()
    }

    /// The solids' triangles (the members', then the pole's) placed the
    /// same way, three points each.
    pub fn placed_triangles(&self, at: [f64; 3], rotation_deg: f64) -> Vec<[f64; 3]> {
        self.members
            .iter()
            .flat_map(|m| m.solid.iter().flatten())
            .chain(self.pole.iter().flat_map(|p| p.solid.iter().flatten()))
            .map(|p| to_global(at, rotation_deg, *p))
            .collect()
    }

    /// Triangles of all the solids (the pole's too).
    pub fn triangles(&self) -> usize {
        self.members.iter().map(|m| m.solid.len()).sum::<usize>()
            + self.pole.as_ref().map_or(0, |p| p.solid.len())
    }

    /// Its steel placed the same way, for the electric field (decided
    /// 2026-10-31): each member's axis with its radius (the farthest its
    /// solid reaches from the axis; without a solid, `default_radius`),
    /// and the pole's centreline with its mean outer radius.
    pub fn placed_steel(
        &self,
        at: [f64; 3],
        rotation_deg: f64,
        default_radius: f64,
    ) -> Vec<(Vec<[f64; 3]>, f64)> {
        let mut out: Vec<(Vec<[f64; 3]>, f64)> = self
            .members
            .iter()
            .filter(|m| m.points.len() >= 2)
            .map(|m| {
                let radius = member_radius(&m.points, &m.solid).unwrap_or(default_radius);
                let line = m
                    .points
                    .iter()
                    .map(|p| to_global(at, rotation_deg, *p))
                    .collect();
                (line, radius)
            })
            .collect();
        if let Some(p) = &self.pole
            && p.rings.len() >= 2
        {
            let line = p
                .rings
                .iter()
                .enumerate()
                .map(|(k, (z, _))| {
                    let m = p.moved(k);
                    to_global(at, rotation_deg, [m[0], m[1], *z + m[2]])
                })
                .collect();
            let radius = p.rings.iter().map(|(_, d)| 0.5 * d).sum::<f64>() / p.rings.len() as f64;
            out.push((line, radius));
        }
        out
    }

    /// The pole's outer outline at each of its heights placed the same way
    /// (closed: the first point again at the end), bottom to top; empty
    /// without a pole.
    pub fn placed_pole_rings(&self, at: [f64; 3], rotation_deg: f64) -> Vec<Vec<[f64; 3]>> {
        self.pole.as_ref().map_or_else(Vec::new, |p| {
            p.outer_rings()
                .into_iter()
                .map(|r| r.iter().map(|q| to_global(at, rotation_deg, *q)).collect())
                .collect()
        })
    }
}

/// The farthest a member's solid reaches from its axis (`points`, its
/// two ends), m; none without a solid.
fn member_radius(points: &[[f64; 3]], solid: &[[[f64; 3]; 3]]) -> Option<f64> {
    let (a, b) = (points.first()?, points.last()?);
    let d: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    let len = norm(d);
    if solid.is_empty() || len < 1e-9 {
        return None;
    }
    let u = d.map(|x| x / len);
    let far = solid
        .iter()
        .flatten()
        .map(|q| {
            let r = sub(*q, *a);
            let t = r[0] * u[0] + r[1] * u[1] + r[2] * u[2];
            norm([r[0] - t * u[0], r[1] - t * u[1], r[2] - t * u[2]])
        })
        .fold(0.0, f64::max);
    (far > 0.0).then_some(far)
}

/// The member `id` of `model` drawn between `points` (its two ends) as a
/// solid of its profile; empty without a profile.
fn solid(model: &Model, id: &str, points: &[[f64; 3]]) -> Vec<[[f64; 3]; 3]> {
    let Some(m) = model.members.iter().find(|m| m.id == id) else {
        return Vec::new();
    };
    let Some(profile) = model
        .sections
        .get(m.section)
        .and_then(|s| s.profile.as_ref())
    else {
        return Vec::new();
    };
    let [a, b] = match points {
        [a, b] => [*a, *b],
        _ => return Vec::new(),
    };
    if norm(sub(b, a)) < 1e-9 {
        return Vec::new();
    }
    let outline = outline(&profile.shape);
    if outline.len() < 3 {
        return Vec::new();
    }
    extrude(&outline, a, b, axes(a, b, m))
}

/// A member's local axes (rows x, y, z) between `a` and `b`: x along it,
/// y in the plane of x and its reference (global z, or global x for a
/// vertical member), z = x × y, then turned by its roll about x — the
/// finite-element model's element axes.
fn axes(a: [f64; 3], b: [f64; 3], m: &Member) -> [[f64; 3]; 3] {
    let d = sub(b, a);
    let l = norm(d);
    let x = [d[0] / l, d[1] / l, d[2] / l];
    let r = m.reference.unwrap_or(if x[2].abs() > 0.999 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    });
    let z = cross(x, r);
    let nz = norm(z);
    let z = [z[0] / nz, z[1] / nz, z[2] / nz];
    let y = cross(z, x);
    let (s, c) = m.roll.sin_cos();
    let y2 = [0, 1, 2].map(|k| c * y[k] + s * z[k]);
    let z2 = [0, 1, 2].map(|k| -s * y[k] + c * z[k]);
    [x, y2, z2]
}

/// The profile's outline in its plane (y along its width, z along its
/// height), about its centroid, counter-clockwise: the outer edge only
/// (fillets left out, round shapes as polygons, tubes closed).
pub fn outline(shape: &Shape) -> Vec<[f64; 2]> {
    let circle = |d: f64| -> Vec<[f64; 2]> {
        (0..ROUND_SIDES)
            .map(|k| {
                let a = 2.0 * PI * k as f64 / ROUND_SIDES as f64;
                [d / 2.0 * a.cos(), d / 2.0 * a.sin()]
            })
            .collect()
    };
    let rect = |b: f64, h: f64| vec![[0.0, 0.0], [b, 0.0], [b, h], [0.0, h]];
    let poly = match *shape {
        Shape::EqualAngle { h, t, .. } => angle(h, h, t),
        Shape::UnequalAngle { h, b, t, .. } => angle(h, b, t),
        Shape::Channel { h, b, tw, tf, .. } => vec![
            [0.0, 0.0],
            [b, 0.0],
            [b, tf],
            [tw, tf],
            [tw, h - tf],
            [b, h - tf],
            [b, h],
            [0.0, h],
        ],
        Shape::ISection { h, b, tw, tf, .. } => {
            let (w0, w1) = ((b - tw) / 2.0, (b + tw) / 2.0);
            vec![
                [0.0, 0.0],
                [b, 0.0],
                [b, tf],
                [w1, tf],
                [w1, h - tf],
                [b, h - tf],
                [b, h],
                [0.0, h],
                [0.0, h - tf],
                [w0, h - tf],
                [w0, tf],
                [0.0, tf],
            ]
        }
        Shape::RectangularHollow { h, b, .. } | Shape::General { h, b } => rect(b, h),
        Shape::CircularHollow { d, .. } | Shape::RoundBar { d } => circle(d),
        Shape::PolygonalHollow { sides, d, .. } => {
            let n = sides.max(3) as usize;
            // Across flats d, a side at the bottom.
            let r = d / 2.0 / (PI / n as f64).cos();
            (0..n)
                .map(|k| {
                    let a = -PI / 2.0 + PI / n as f64 + 2.0 * PI * k as f64 / n as f64;
                    [r * a.cos(), r * a.sin()]
                })
                .collect()
        }
        // Built-up: the outer edge, the space between the angles filled.
        Shape::DoubleAngle { .. }
        | Shape::StarAngle { .. }
        | Shape::CrossAngle { .. }
        | Shape::DoubleChannel { .. } => shape.built_up_outline().unwrap_or_default(),
    };
    let c = centroid(&poly);
    poly.iter().map(|p| [p[0] - c[0], p[1] - c[1]]).collect()
}

/// An angle: the heel at the origin, leg `b` along y, leg `h` along z.
fn angle(h: f64, b: f64, t: f64) -> Vec<[f64; 2]> {
    vec![[0.0, 0.0], [b, 0.0], [b, t], [t, t], [t, h], [0.0, h]]
}

/// The area centroid of a simple polygon.
fn centroid(p: &[[f64; 2]]) -> [f64; 2] {
    let (mut a, mut cy, mut cz) = (0.0, 0.0, 0.0);
    for k in 0..p.len() {
        let (u, v) = (p[k], p[(k + 1) % p.len()]);
        let w = u[0] * v[1] - v[0] * u[1];
        a += w;
        cy += (u[0] + v[0]) * w;
        cz += (u[1] + v[1]) * w;
    }
    if a.abs() < 1e-18 {
        return [0.0, 0.0];
    }
    [cy / (3.0 * a), cz / (3.0 * a)]
}

/// The outline swept from `a` to `b` in the member's axes: its sides and
/// both ends.
fn extrude(outline: &[[f64; 2]], a: [f64; 3], b: [f64; 3], e: [[f64; 3]; 3]) -> Vec<[[f64; 3]; 3]> {
    let at = |o: [f64; 3], q: [f64; 2]| [0, 1, 2].map(|k| o[k] + q[0] * e[1][k] + q[1] * e[2][k]);
    let ra: Vec<[f64; 3]> = outline.iter().map(|q| at(a, *q)).collect();
    let rb: Vec<[f64; 3]> = outline.iter().map(|q| at(b, *q)).collect();
    let n = outline.len();
    let mut out = Vec::with_capacity(2 * n + 2 * (n - 2));
    for k in 0..n {
        let j = (k + 1) % n;
        out.push([ra[k], ra[j], rb[j]]);
        out.push([ra[k], rb[j], rb[k]]);
    }
    for [i, j, k] in ears(outline) {
        out.push([ra[k], ra[j], ra[i]]);
        out.push([rb[i], rb[j], rb[k]]);
    }
    out
}

/// A simple counter-clockwise polygon in triangles (ear clipping; a few
/// vertices).
fn ears(p: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::new();
    // Exit clause: one ear per pass at least, else a fan of what is left.
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&k| {
            let (i, j, l) = (left[(k + n - 1) % n], left[k], left[(k + 1) % n]);
            turn(p[i], p[j], p[l]) > 1e-15
                && left.iter().all(|&m| {
                    m == i
                        || m == j
                        || m == l
                        || !(turn(p[i], p[j], p[m]) >= 0.0
                            && turn(p[j], p[l], p[m]) >= 0.0
                            && turn(p[l], p[i], p[m]) >= 0.0)
                })
        });
        let Some(k) = ear else {
            break;
        };
        out.push([left[(k + n - 1) % n], left[k], left[(k + 1) % n]]);
        left.remove(k);
    }
    for k in 1..left.len().saturating_sub(1) {
        out.push([left[0], left[k], left[k + 1]]);
    }
    out
}

/// A pole's outline as described (before it is placed): diameters by
/// local z of the structure, its shape and wall.
#[derive(Debug, Clone, PartialEq)]
pub struct PoleOutline {
    /// (local z, outer diameter), rising heights, m (a polygon: across
    /// flats).
    pub rings: Vec<(f64, f64)>,
    /// A regular polygon's number of sides (none: round).
    pub sides: Option<u32>,
    /// Wall thickness of a hollow pole, m (none: solid).
    pub wall: Option<f64>,
}

impl PoleOutline {
    /// The pole of `t` at level 2 or 3 (none: no pole, a pole at level 1,
    /// or a `.ohlp` file that does not read): a `[pole]` outline, its wall
    /// typed or from its `section` in `sections`; a `.ohlp` file next to
    /// the type (in `dir`), its taper (or profile) from the ground line
    /// (the feet) up.
    pub fn of(
        t: &StructureType,
        dir: Option<&std::path::Path>,
        sections: &SectionLibrary,
    ) -> Option<Self> {
        if t.pole_detail()? < ohl_structures::Detail::Outline {
            return None;
        }
        match t.pole.as_ref()? {
            PoleRef::Inline(p) => {
                let wall = match p.wall {
                    Some(PoleWall::Thickness(w)) => Some(w.si()),
                    Some(PoleWall::Solid) => None,
                    None => {
                        p.section
                            .as_deref()
                            .and_then(|id| sections.section(id))
                            .and_then(|s| match s.shape {
                                Shape::PolygonalHollow { t, .. }
                                | Shape::CircularHollow { t, .. } => Some(t),
                                _ => None,
                            })
                    }
                };
                Some(Self {
                    rings: p.rings(),
                    sides: p.polygon_sides(),
                    wall,
                })
            }
            PoleRef::File(_) => {
                // Drawn only: its drag is not read.
                let pole =
                    crate::pole::structure_pole(t, dir?, sections, Err("the pole is only drawn"))?
                        .ok()?;
                let foot = t.foot_level();
                let rings = if pole.profile.is_empty() {
                    vec![
                        (foot, pole.ground_diameter),
                        (foot + pole.height(), pole.top_diameter),
                    ]
                } else {
                    pole.profile.iter().map(|(h, d)| (foot + h, *d)).collect()
                };
                Some(Self {
                    rings,
                    sides: pole.sides,
                    wall: pole.wall,
                })
            }
        }
    }
}

/// A pole as drawn on one extension: its outline by height, structure
/// axes as placed (the ground line at z = 0), and its solid.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnPole {
    /// (z, outer diameter) from the ground line (z = 0) to the top, m.
    pub rings: Vec<(f64, f64)>,
    /// A regular polygon's number of sides (none: round).
    pub sides: Option<u32>,
    /// Wall thickness of a hollow pole, m (none: solid).
    pub wall: Option<f64>,
    /// Its solid (triangles): the outer faces, and the inner faces and the
    /// rings at both ends of a hollow pole, or the end faces of a solid
    /// one.
    pub solid: Vec<[[f64; 3]; 3]>,
    /// Each ring moved by (as `rings`; structure axes, m): the pole drawn
    /// deflected ([`DrawnBody::deflected`]); empty: straight.
    pub shift: Vec<[f64; 3]>,
}

impl DrawnPole {
    /// `p` raised by `lift` (the type's [`StructureType::lift`]): the part
    /// below the ground line cut off, the lowest diameter held down to the
    /// ground line when the pole stands raised (an extension, as the mast
    /// of the stick drawing). None with fewer than two heights above the
    /// ground.
    pub fn new(p: &PoleOutline, lift: f64) -> Option<Self> {
        let raised: Vec<(f64, f64)> = p.rings.iter().map(|(z, d)| (z + lift, *d)).collect();
        let mut rings: Vec<(f64, f64)> = Vec::new();
        for (k, r) in raised.iter().enumerate() {
            if r.0 < 0.0 {
                // Cut at the ground line where the next height is above.
                if let Some(n) = raised.get(k + 1).filter(|n| n.0 > 0.0) {
                    let t = -r.0 / (n.0 - r.0);
                    rings.push((0.0, r.1 + (n.1 - r.1) * t));
                }
                continue;
            }
            rings.push(*r);
        }
        if let Some(first) = rings.first().copied()
            && first.0 > 1e-3
        {
            rings.insert(0, (0.0, first.1));
        }
        let rising = rings.windows(2).all(|w| w[1].0 > w[0].0);
        if rings.len() < 2 || !rising || rings.iter().any(|r| r.1.is_nan() || r.1 <= 0.0) {
            return None;
        }
        // A wall of half the diameter or more somewhere: drawn solid.
        let wall = p
            .wall
            .filter(|w| *w > 0.0 && rings.iter().all(|r| r.1 - 2.0 * w > 1e-6));
        let mut out = Self {
            rings,
            sides: p.sides,
            wall,
            solid: Vec::new(),
            shift: Vec::new(),
        };
        out.solid = out.make_solid();
        Some(out)
    }

    /// The outer outline at each height, closed (the first point again at
    /// the end), bottom to top, structure axes as placed.
    pub fn outer_rings(&self) -> Vec<Vec<[f64; 3]>> {
        self.rings
            .iter()
            .enumerate()
            .map(|(k, &(z, d))| {
                let m = self.moved(k);
                let s = ring(d, self.sides);
                s.iter()
                    .chain(s.first())
                    .map(|q| [q[0] + m[0], q[1] + m[1], z + m[2]])
                    .collect()
            })
            .collect()
    }

    /// Ring `k`'s move ([`DrawnPole::shift`]; none: zero).
    fn moved(&self, k: usize) -> [f64; 3] {
        self.shift.get(k).copied().unwrap_or([0.0; 3])
    }

    fn make_solid(&self) -> Vec<[[f64; 3]; 3]> {
        type Rings = [(f64, Vec<[f64; 2]>)];
        // A ring's points carry its move (straight: none).
        let shifts: Vec<(f64, [f64; 3])> = self
            .rings
            .iter()
            .enumerate()
            .map(|(k, r)| (r.0, self.moved(k)))
            .collect();
        let at = |q: [f64; 2], z: f64| {
            let m = shifts
                .iter()
                .find(|(h, _)| h.to_bits() == z.to_bits())
                .map_or([0.0; 3], |(_, m)| *m);
            [q[0] + m[0], q[1] + m[1], z + m[2]]
        };
        let outer: Vec<(f64, Vec<[f64; 2]>)> = self
            .rings
            .iter()
            .map(|&(z, d)| (z, ring(d, self.sides)))
            .collect();
        // The faces between two outlines of the same corners.
        let band = |out: &mut Vec<[[f64; 3]; 3]>,
                    (za, a): (f64, &[[f64; 2]]),
                    (zb, b): (f64, &[[f64; 2]])| {
            let n = a.len();
            for k in 0..n {
                let j = (k + 1) % n;
                out.push([at(a[k], za), at(a[j], za), at(b[j], zb)]);
                out.push([at(a[k], za), at(b[j], zb), at(b[k], zb)]);
            }
        };
        let sides = |out: &mut Vec<[[f64; 3]; 3]>, rings: &Rings| {
            for w in rings.windows(2) {
                band(out, (w[0].0, &w[0].1), (w[1].0, &w[1].1));
            }
        };
        let mut out = Vec::new();
        sides(&mut out, &outer);
        let ends = [0, outer.len() - 1];
        match self.wall {
            None => {
                // The end faces: convex polygons, a fan each.
                for e in ends {
                    let (z, s) = &outer[e];
                    for k in 1..s.len() - 1 {
                        out.push([at(s[0], *z), at(s[k], *z), at(s[k + 1], *z)]);
                    }
                }
            }
            Some(t) => {
                let inner: Vec<(f64, Vec<[f64; 2]>)> = self
                    .rings
                    .iter()
                    .map(|&(z, d)| (z, ring(d - 2.0 * t, self.sides)))
                    .collect();
                sides(&mut out, &inner);
                // The ring at each end, from the outer to the inner edge.
                for e in ends {
                    band(
                        &mut out,
                        (outer[e].0, &outer[e].1),
                        (inner[e].0, &inner[e].1),
                    );
                }
            }
        }
        out
    }
}

/// A pole's cross-section at outer diameter `d` about its axis,
/// counter-clockwise: round as a 16-sided polygon, a regular polygon of
/// `sides` across flats `d` with a flat at the bottom (−y).
pub fn ring(d: f64, sides: Option<u32>) -> Vec<[f64; 2]> {
    match sides {
        None => (0..ROUND_SIDES)
            .map(|k| {
                let a = 2.0 * PI * k as f64 / ROUND_SIDES as f64;
                [d / 2.0 * a.cos(), d / 2.0 * a.sin()]
            })
            .collect(),
        Some(n) => {
            let n = n.max(3) as usize;
            let r = d / 2.0 / (PI / n as f64).cos();
            (0..n)
                .map(|k| {
                    let a = -PI / 2.0 + PI / n as f64 + 2.0 * PI * k as f64 / n as f64;
                    [r * a.cos(), r * a.sin()]
                })
                .collect()
        }
    }
}

/// The drawn bodies of a structure library, by type and extension.
///
/// Made whole ([`Bodies::load`]: every body with its members and their
/// solids, as kept since they were first drawn), or lean ([`Bodies::lean`],
/// decided 2026-12-20: a country's 1 417 types and 7 977 structures
/// choosing their legs held 1.2 GB of drawn members, most of them only
/// ever seen from afar): each body made once to know what is asked of
/// every structure ([`BodyRef`]: its members' count and box, its reach,
/// its solids' reach, its pole), then let go and made again, whole, when
/// first asked for ([`Bodies::get`], [`BodyRef::made`]), by the same code
/// from the same library, the same to the last bit. The bodies are shared
/// by the copies ([`Bodies::with_legs`], [`Bodies::with_placed`]): a body
/// made for one is made for all.
#[derive(Debug, Clone, Default)]
pub struct Bodies {
    bodies: Arc<BTreeMap<(String, Option<String>), Body>>,
    /// Bodies with legs chosen one by one, by type, extension and legs
    /// ([`Bodies::with_legs`]).
    legged: BTreeMap<LegKey, Arc<Body>>,
    /// Placed structures drawn with a body of their own (deflected: the
    /// line's reference state, [`Bodies::with_placed`]), by structure id.
    placed: Arc<BTreeMap<String, Body>>,
    /// Lean: what its bodies are made again from.
    lean: Option<Arc<Source>>,
}

/// The same bodies, made (lean or whole alike).
impl PartialEq for Bodies {
    fn eq(&self, other: &Self) -> bool {
        self.bodies == other.bodies && self.legged == other.legged && self.placed == other.placed
    }
}

/// A type, an extension and legs chosen one by one: what a placed
/// structure's body is made with.
pub type LegKey = (String, Option<String>, LegChoice);

/// How far a body reaches, as placed at the origin unturned: every point
/// of its members' lines, of its pole's outline at each height and of its
/// solids.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// The farthest point from the structure's axis in plan
    /// (`x.hypot(y)`), m.
    pub radius: f64,
    /// The lowest and the highest point, m.
    pub z: [f64; 2],
}

/// What is known of a body without it.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    members: usize,
    members_box: Option<([f64; 3], [f64; 3])>,
    reach: Option<Reach>,
    triangles: usize,
    /// The plan's outline of the members' points ([`BodyRef::members_outline`]),
    members_plan: Vec<[f64; 2]>,
    /// of the solids' corners, and their heights ([`BodyRef::solids_outline`]).
    solids_plan: Vec<[f64; 2]>,
    solids_z: Option<[f64; 2]>,
}

/// The corners of the convex hull of `points` in plan, every point on its
/// edges kept (Andrew's monotone chain); those not finite left out.
fn plan_outline<'a>(points: impl Iterator<Item = &'a [f64; 3]>) -> Vec<[f64; 2]> {
    let mut p: Vec<[f64; 2]> = points
        .map(|q| [q[0], q[1]])
        .filter(|q| q[0].is_finite() && q[1].is_finite())
        .collect();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let turn = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let half = |from: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut out: Vec<[f64; 2]> = Vec::new();
        for q in from {
            while out.len() >= 2 && turn(out[out.len() - 2], out[out.len() - 1], q) < 0.0 {
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        out
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

impl Known {
    fn of(b: &DrawnBody) -> Self {
        let mut members_box: Option<([f64; 3], [f64; 3])> = None;
        for p in b.members.iter().flat_map(|m| m.points.iter()) {
            match &mut members_box {
                None => members_box = Some((*p, *p)),
                Some((lo, hi)) => {
                    // (A coordinate that is not a number widens it without
                    // end.)
                    for i in 0..3 {
                        if p[i].is_finite() {
                            lo[i] = lo[i].min(p[i]);
                            hi[i] = hi[i].max(p[i]);
                        } else {
                            (lo[i], hi[i]) = (f64::NEG_INFINITY, f64::INFINITY);
                        }
                    }
                }
            }
        }
        let mut reach: Option<Reach> = None;
        // (Placed as `placed_lines`, `placed_pole_rings` and
        // `placed_triangles` place them at the origin, unturned, without
        // their lists.)
        let at = |p: &[f64; 3]| to_global([0.0; 3], 0.0, *p);
        let points = b
            .members
            .iter()
            .flat_map(|m| m.points.iter().map(at))
            .chain(b.placed_pole_rings([0.0; 3], 0.0).into_iter().flatten())
            .chain(
                b.members
                    .iter()
                    .flat_map(|m| m.solid.iter().flatten())
                    .chain(b.pole.iter().flat_map(|p| p.solid.iter().flatten()))
                    .map(at),
            );
        for p in points {
            let r = p[0].hypot(p[1]);
            match &mut reach {
                None => {
                    reach = Some(Reach {
                        radius: r,
                        z: [p[2], p[2]],
                    });
                }
                Some(x) => {
                    x.radius = x.radius.max(r);
                    x.z = [x.z[0].min(p[2]), x.z[1].max(p[2])];
                }
            }
        }
        let solids = || {
            b.members
                .iter()
                .flat_map(|m| m.solid.iter().flatten())
                .chain(b.pole.iter().flat_map(|p| p.solid.iter().flatten()))
        };
        let solids_z = solids().fold(None, |z: Option<[f64; 2]>, p| {
            Some(z.map_or([p[2], p[2]], |z| [z[0].min(p[2]), z[1].max(p[2])]))
        });
        Self {
            members: b.members.len(),
            members_box,
            reach,
            triangles: b.triangles(),
            members_plan: plan_outline(b.members.iter().flat_map(|m| m.points.iter())),
            solids_plan: plan_outline(solids()),
            solids_z,
        }
    }
}

/// What `f` gives for each of `items`, in their order, worked out on every
/// core (each body is made on its own: the same bodies as one after
/// another).
fn on_every_core<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let threads = ohl_core::parallel::count();
    if items.len() < 2 || threads < 2 {
        return items.iter().map(f).collect();
    }
    // (Small parts taken in turn: the bodies differ much in cost.)
    let per = items.len().div_ceil(threads * 8).max(1);
    ohl_core::parallel::map_by_parts(items, per, f)
}

/// A body as kept: whole, or what is known of it until it is made.
#[derive(Debug)]
struct Body {
    /// Its pole alone (no member).
    outline: DrawnBody,
    known: Known,
    /// The body whole: at once, or (lean) when first asked for.
    made: OnceLock<DrawnBody>,
    /// Lean: what it is made again from.
    again: Option<Again>,
}

/// The library a lean body is made again from.
#[derive(Debug)]
struct Source {
    types: StructureLibrary,
    sections: SectionLibrary,
}

/// How a lean body is made again: as [`Bodies::load`] or
/// [`Bodies::with_legs`] made it.
#[derive(Debug)]
struct Again {
    source: Arc<Source>,
    /// The type, the extension drawn and the one its model is read with,
    /// the legs chosen one by one (none: the type's body).
    id: String,
    extension: Option<String>,
    model_extension: Option<String>,
    legs: Option<LegChoice>,
}

impl Again {
    /// The body made again.
    fn make(&self, outline: &DrawnBody, known: &Known) -> DrawnBody {
        let src = &self.source;
        let Some(t) = src.types.get(&self.id) else {
            return outline.clone();
        };
        // (Without solids and a separate model: no model to read, the
        // members' lines alone.)
        let model = if t.model.is_none() && known.triangles == 0 {
            None
        } else {
            read_model(
                &src.types,
                t,
                &src.sections,
                self.model_extension.as_deref(),
                self.legs.as_ref(),
            )
        };
        let ext = self.extension.as_deref();
        let body = match &self.legs {
            Some(legs) => DrawnBody::of_legs(t, ext, legs, model.as_ref()),
            None => DrawnBody::of(t, ext, model.as_ref()),
        };
        match body {
            Some(mut b) => {
                b.pole = outline.pole.clone();
                b
            }
            None => outline.clone(),
        }
    }
}

impl Body {
    /// `b` kept whole.
    fn whole(b: DrawnBody) -> Self {
        Self {
            outline: DrawnBody {
                members: Vec::new(),
                pole: b.pole.clone(),
            },
            known: Known::of(&b),
            made: OnceLock::from(b),
            again: None,
        }
    }

    /// `b` kept whole, or (`again`) what is known of it, to be made again.
    fn kept(b: DrawnBody, again: Option<Again>) -> Self {
        match again {
            None => Self::whole(b),
            Some(again) => Self {
                known: Known::of(&b),
                outline: DrawnBody {
                    members: Vec::new(),
                    pole: b.pole,
                },
                made: OnceLock::new(),
                again: Some(again),
            },
        }
    }

    fn made(&self) -> &DrawnBody {
        self.made.get_or_init(|| {
            let b = match &self.again {
                Some(a) => a.make(&self.outline, &self.known),
                None => self.outline.clone(),
            };
            // A body made late is what was known of it when it was let
            // go (code review 2026-12-20, M1): checked in debug builds
            // (the tests).
            debug_assert_eq!(
                Known::of(&b),
                self.known,
                "a lean body made again differs from what was known of it"
            );
            b
        })
    }
}

/// Two bodies are the same when made (a lean one made for it).
impl PartialEq for Body {
    fn eq(&self, other: &Self) -> bool {
        self.made() == other.made()
    }
}

/// A body of [`Bodies`]: what is known of it at once, the body whole made
/// when first asked for ([`BodyRef::made`]).
#[derive(Debug, Clone, Copy)]
pub struct BodyRef<'a>(&'a Body);

impl<'a> BodyRef<'a> {
    /// The body whole: its members' lines and solids and its pole; a lean
    /// body made when first asked for (the same to the last bit as made at
    /// once, [`Bodies::load`]).
    ///
    /// Expected cost: the first time for a lean body, its type's lines
    /// placed and, with solids, its model read (a few milliseconds for a
    /// lattice tower of some hundred members); nothing after.
    pub fn made(self) -> &'a DrawnBody {
        self.0.made()
    }

    /// Its pole alone ([`DrawnBody::pole`]; no member): at once.
    pub fn outline(self) -> &'a DrawnBody {
        &self.0.outline
    }

    /// How many members and polylines it has ([`DrawnBody::members`]).
    pub fn members(self) -> usize {
        self.0.known.members
    }

    /// The box of its members' points (structure axes as placed; a
    /// coordinate that is not a number widens it without end); none
    /// without members.
    pub fn members_box(self) -> Option<([f64; 3], [f64; 3])> {
        self.0.known.members_box
    }

    /// How far it reaches ([`Reach`], every point of its members' lines,
    /// its pole's outline and its solids as placed at the origin unturned:
    /// [`DrawnBody::placed_lines`], [`DrawnBody::placed_pole_rings`],
    /// [`DrawnBody::placed_triangles`]); none without a point.
    pub fn reach(self) -> Option<Reach> {
        self.0.known.reach
    }

    /// Triangles of all its solids ([`DrawnBody::triangles`]).
    pub fn triangles(self) -> usize {
        self.0.known.triangles
    }

    /// Whether it is made ([`BodyRef::made`]: whole at once, or a lean
    /// one asked for already).
    pub fn is_made(self) -> bool {
        self.0.made.get().is_some()
    }

    /// The corners of the plan's outline of its members' points (their
    /// convex hull, every point on its edges kept; structure axes as
    /// placed) and their lowest and highest z: a body turned and moved
    /// reaches as far as its outline's corners at these heights do (up to
    /// the rounding of the turn), without being made. Empty without
    /// members.
    pub fn members_outline(self) -> (&'a [[f64; 2]], Option<[f64; 2]>) {
        let k = &self.0.known;
        (
            &k.members_plan,
            k.members_box.map(|(lo, hi)| [lo[2], hi[2]]),
        )
    }

    /// The same of its solids' corners (the members', the pole's:
    /// [`DrawnBody::placed_triangles`]).
    pub fn solids_outline(self) -> (&'a [[f64; 2]], Option<[f64; 2]>) {
        let k = &self.0.known;
        (&k.solids_plan, k.solids_z)
    }

    /// The same body (of these bodies or a copy) is the same number.
    pub fn id(self) -> usize {
        std::ptr::from_ref(self.0) as usize
    }
}

impl Bodies {
    /// The bodies of every type of `types` at level 2 or 3, as written and
    /// on each extension, the members' profiles from `sections` first (as
    /// the finite-element check reads them; a model that does not read
    /// leaves its members as lines).
    ///
    /// Expected cost: reading each designed type's model once per
    /// extension that changes it (a few milliseconds for a lattice tower
    /// of some hundred members).
    pub fn load(types: &StructureLibrary, sections: &SectionLibrary) -> Self {
        Self::load_kept(types, sections, None)
    }

    /// [`Bodies::load`] kept lean: each body made as there, what is known
    /// of it kept ([`BodyRef`]), then let go, and made again from `types`
    /// and `sections` (held: a light copy of the library,
    /// [`ohl_structures::Library::light`], which keeps none of its types in
    /// memory and reads each again, whole, from the text it was read from)
    /// when first asked for ([`Bodies::get`], [`BodyRef::made`]; a type's
    /// model file changed on the disk meanwhile is read as it is then). The
    /// bodies with legs chosen one by one ([`Bodies::with_legs`]) are kept
    /// lean too.
    ///
    /// Expected cost: as [`Bodies::load`]; the memory of what is known.
    pub fn lean(types: &StructureLibrary, sections: &SectionLibrary) -> Self {
        let source = Arc::new(Source {
            types: types.light(),
            sections: sections.clone(),
        });
        Self::load_kept(types, sections, Some(source))
    }

    fn load_kept(
        types: &StructureLibrary,
        sections: &SectionLibrary,
        lean: Option<Arc<Source>>,
    ) -> Self {
        let all: Vec<&StructureType> = types.iter().collect();
        let made = on_every_core(&all, |t| {
            let mut bodies = Vec::new();
            let path = types.path(&t.id);
            let pole = PoleOutline::of(t, path.and_then(|p| p.parent()), sections);
            let read = |extension: Option<&str>| read_model(types, t, sections, extension, None);
            let again = |extension: Option<&str>, read_as: Option<&str>| {
                Some(Again {
                    source: lean.clone()?,
                    id: t.id.clone(),
                    extension: extension.map(str::to_owned),
                    model_extension: read_as.map(str::to_owned),
                    legs: None,
                })
            };
            let base = read(None);
            let mut add =
                |extension: Option<&str>, model: Option<&Model>, read_as: Option<&str>| {
                    if let Some(b) = Self::body(t, extension, model, pole.as_ref()) {
                        bodies.push((
                            (t.id.clone(), extension.map(str::to_owned)),
                            Body::kept(b, again(extension, read_as)),
                        ));
                    }
                };
            add(None, base.as_ref(), None);
            for e in &t.extensions {
                if e.changes_model() && t.model.is_none() {
                    let own = read(Some(&e.name));
                    add(Some(&e.name), own.as_ref(), Some(&e.name));
                } else {
                    add(Some(&e.name), base.as_ref(), None);
                }
            }
            bodies
        });
        // (In the library's order, as one after another: a later type of
        // the same id and extension replaces an earlier one.)
        let bodies: BTreeMap<_, _> = made.into_iter().flatten().collect();
        Self {
            bodies: Arc::new(bodies),
            lean,
            ..Self::default()
        }
    }

    /// The body of `t` on `extension` with its members' solids from
    /// `model` and its pole drawn from `pole`; none at level 1.
    fn body(
        t: &StructureType,
        extension: Option<&str>,
        model: Option<&Model>,
        pole: Option<&PoleOutline>,
    ) -> Option<DrawnBody> {
        let pole = pole.and_then(|p| DrawnPole::new(p, t.lift(extension).ok()?));
        match DrawnBody::of(t, extension, model) {
            Some(mut b) => {
                b.pole = pole;
                Some(b)
            }
            None => pole.map(|p| DrawnBody {
                members: Vec::new(),
                pole: Some(p),
            }),
        }
    }

    /// These bodies with those of `wanted` too (type, extension, legs
    /// chosen one by one: the line's structures choosing legs), the members'
    /// profiles from `sections`: those already made kept, the others made
    /// (the type's model read with the legs; lean when these are, made
    /// again from `types` and `sections`), those not wanted any more left
    /// out. A combination the type refuses has none (the structure is
    /// drawn as its type).
    ///
    /// Expected cost: reading the type's model once per new combination (a
    /// few milliseconds for a lattice tower); nothing for a line without
    /// legs chosen.
    pub fn with_legs<'a>(
        &self,
        types: &StructureLibrary,
        sections: &SectionLibrary,
        wanted: impl IntoIterator<Item = &'a LegKey>,
    ) -> Self {
        let mut legged = BTreeMap::new();
        let mut new = BTreeSet::new();
        for key in wanted {
            if key.2.is_empty() || legged.contains_key(key) {
                continue;
            }
            match self.legged.get(key) {
                Some(b) => {
                    legged.insert(key.clone(), b.clone());
                }
                None => {
                    new.insert(key);
                }
            }
        }
        let source = (self.lean.is_some() && !new.is_empty()).then(|| {
            Arc::new(Source {
                types: types.light(),
                sections: sections.clone(),
            })
        });
        let new: Vec<&LegKey> = new.into_iter().collect();
        let made = on_every_core(&new, |key| {
            let t = types.get(&key.0)?;
            let ext = key.1.as_deref();
            let model = read_model(types, t, sections, ext, Some(&key.2));
            let pole = self
                .get_ref(&key.0, ext)
                .and_then(|b| b.outline().pole.clone());
            let mut b = DrawnBody::of_legs(t, ext, &key.2, model.as_ref())?;
            b.pole = pole;
            let again = source.as_ref().map(|source| Again {
                source: source.clone(),
                id: key.0.clone(),
                extension: key.1.clone(),
                model_extension: key.1.clone(),
                legs: Some(key.2.clone()),
            });
            Some(Arc::new(Body::kept(b, again)))
        });
        for (key, b) in new.into_iter().zip(made) {
            if let Some(b) = b {
                legged.insert((*key).clone(), b);
            }
        }
        Self {
            bodies: self.bodies.clone(),
            legged,
            placed: self.placed.clone(),
            lean: self.lean.clone(),
        }
    }

    /// Whether the bodies with legs chosen are those of `wanted` exactly
    /// (nothing to make again, [`Bodies::with_legs`]).
    pub fn has_legs_of<'a>(&self, wanted: impl IntoIterator<Item = &'a LegKey>) -> bool {
        let mut n = 0;
        for k in wanted {
            if !self.legged.contains_key(k) {
                return false;
            }
            n += 1;
        }
        n == self.legged.len()
    }

    /// The body a placed structure of type `id` on `extension` with legs
    /// `legs` chosen one by one is drawn with ([`Bodies::with_legs`]);
    /// without legs, or without its body made, [`Bodies::get`]. A lean
    /// body made when first asked for.
    pub fn get_placed(
        &self,
        id: &str,
        extension: Option<&str>,
        legs: &LegChoice,
    ) -> Option<&DrawnBody> {
        self.get_placed_ref(id, extension, legs).map(BodyRef::made)
    }

    /// [`Bodies::get_placed`] as a [`BodyRef`]: what is known of it at
    /// once, the body made when asked for.
    pub fn get_placed_ref(
        &self,
        id: &str,
        extension: Option<&str>,
        legs: &LegChoice,
    ) -> Option<BodyRef<'_>> {
        if !legs.is_empty()
            && let Some(b) =
                self.legged
                    .get(&(id.to_owned(), extension.map(str::to_owned), legs.clone()))
        {
            return Some(BodyRef(b));
        }
        self.get_ref(id, extension)
    }

    /// The body of type `id` on `extension` (none: as written); none at
    /// level 1. A lean body made when first asked for.
    pub fn get(&self, id: &str, extension: Option<&str>) -> Option<&DrawnBody> {
        self.get_ref(id, extension).map(BodyRef::made)
    }

    /// [`Bodies::get`] as a [`BodyRef`]: what is known of it at once, the
    /// body made when asked for.
    pub fn get_ref(&self, id: &str, extension: Option<&str>) -> Option<BodyRef<'_>> {
        self.bodies
            .get(&(id.to_owned(), extension.map(str::to_owned)))
            .map(BodyRef)
    }

    /// Whether no type has a body drawn.
    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    /// Whether its bodies are made when first asked for
    /// ([`Bodies::lean`]).
    pub fn is_lean(&self) -> bool {
        self.lean.is_some()
    }

    /// Of the lean bodies (the types' and those with legs chosen), how many
    /// have been made, of how many.
    pub fn made_count(&self) -> (usize, usize) {
        let mut out = (0, 0);
        let all = self
            .bodies
            .values()
            .chain(self.legged.values().map(|b| &**b));
        for b in all.filter(|b| b.again.is_some()) {
            out.1 += 1;
            if b.made.get().is_some() {
                out.0 += 1;
            }
        }
        out
    }

    /// These bodies with placed structures drawn with their own
    /// (`placed`, by structure id: deflected; replacing those given
    /// before).
    pub fn with_placed(&self, placed: BTreeMap<String, DrawnBody>) -> Self {
        Self {
            bodies: self.bodies.clone(),
            legged: self.legged.clone(),
            placed: Arc::new(
                placed
                    .into_iter()
                    .map(|(k, b)| (k, Body::whole(b)))
                    .collect(),
            ),
            lean: self.lean.clone(),
        }
    }

    /// The body placed structure `structure` is drawn with when it has
    /// its own ([`Bodies::with_placed`]).
    pub fn placed(&self, structure: &str) -> Option<&DrawnBody> {
        self.placed.get(structure).map(Body::made)
    }

    /// [`Bodies::placed`] as a [`BodyRef`].
    pub fn placed_ref(&self, structure: &str) -> Option<BodyRef<'_>> {
        self.placed.get(structure).map(BodyRef)
    }

    /// The placed structures drawn with their own body.
    pub fn placed_count(&self) -> usize {
        self.placed.len()
    }
}

/// The model type `t` of `types` is drawn with on `extension` with legs
/// `legs` (none: the type's own): its separate `.ohlfe` file as written
/// (it has neither), else its own file when its members are designed;
/// none when it does not read.
fn read_model(
    types: &StructureLibrary,
    t: &StructureType,
    sections: &SectionLibrary,
    extension: Option<&str>,
    legs: Option<&LegChoice>,
) -> Option<Model> {
    let path = types.path(&t.id)?;
    if let Some(file) = &t.model {
        let dir = path.parent()?;
        let file = ohl_structures::file_beside(dir, file).ok()?;
        return Model::load_with(&file, sections).ok();
    }
    if !t.members_designed() {
        return None;
    }
    match legs {
        Some(l) => Model::load_placed(path, sections, None, extension, l).ok(),
        None => Model::load_extended(path, sections, extension).ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_structures::LibraryItem;
    use std::path::Path;

    fn example() -> (StructureLibrary, SectionLibrary) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let types =
            StructureLibrary::load_dir(&root.join("examples/synthetic-line/Structures")).unwrap();
        let sections = SectionLibrary::load(&root.join("libraries/sections")).unwrap();
        (types, sections)
    }

    /// The example's types in a folder of their own, type-02 given a set
    /// of leg extensions (+0.5 and +1.0 m, invented); the folder, to be
    /// removed by the test.
    fn example_with_a_set() -> (StructureLibrary, SectionLibrary, std::path::PathBuf) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ex = root.join("examples/synthetic-line/Structures");
        // (A folder per call: the tests may run side by side.)
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ohl-fe-legs-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(&ex).unwrap() {
            let p = e.unwrap().path();
            std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
        }
        let text = std::fs::read_to_string(ex.join("type-02.ohls")).unwrap();
        let set = "[[leg_extension]]\nname = \"+0.5\"\ndz = \"0.5 m\"\n\n\
                   [[leg_extension]]\nname = \"+1.0\"\ndz = \"1 m\"\n\n[[node]]";
        let text = text
            .replacen("version = 8\n", "version = 40\n", 1)
            .replacen("[[node]]", set, 1);
        std::fs::write(dir.join("type-02.ohls"), text).unwrap();
        let types = StructureLibrary::load_dir(&dir).unwrap();
        let sections = SectionLibrary::load(&root.join("libraries/sections")).unwrap();
        (types, sections, dir)
    }

    /// A type's model and its pole are files beside the type's: the same
    /// files named by a way out of the folder are not read (2026-12-24).
    #[test]
    fn a_model_or_pole_outside_the_folder_is_not_read() {
        let root = std::env::temp_dir().join(format!("ohl-fe-beside-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let dir = root.join("Structures");
        std::fs::create_dir_all(&dir).unwrap();
        let ex =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line/Structures");
        for (file, to) in [
            ("type-02-model.ohlfe", "m.ohlfe"),
            ("steel-pole-30m.ohlp", "p.ohlp"),
        ] {
            std::fs::copy(ex.join(file), dir.join(to)).unwrap();
            std::fs::copy(ex.join(file), root.join(to)).unwrap();
        }
        let text = std::fs::read_to_string(ex.join("type-05.ohls")).unwrap();
        let with = |field: &str, name: &str| {
            let line = format!("{field} = {}", toml::Value::from(name));
            std::fs::write(
                dir.join("type-05.ohls"),
                text.replace("pole = \"steel-pole-30m\"", &line),
            )
            .unwrap();
            StructureLibrary::load_dir(&dir).unwrap()
        };
        let sections = SectionLibrary::load(&ex.join("../../../libraries/sections")).unwrap();
        let model = |name: &str| {
            let types = with("model", name);
            read_model(&types, types.get("type-05").unwrap(), &sections, None, None)
        };
        let pole = |name: &str| {
            let types = with("pole", name);
            let t = types.get("type-05").unwrap();
            crate::pole::structure_pole(t, &dir, &sections, Err("only drawn")).unwrap()
        };
        assert!(model("m.ohlfe").is_some());
        assert!(pole("p.ohlp").is_ok());
        let full = |file: &str| root.join(file).to_str().unwrap().to_owned();
        for name in ["../m.ohlfe".to_owned(), full("m.ohlfe")] {
            assert!(model(&name).is_none(), "{name}");
        }
        for name in ["../p.ohlp".to_owned(), full("p.ohlp")] {
            let e = pole(&name).unwrap_err();
            assert!(e.contains("beside") && e.contains("type-05"), "{e}");
        }
        std::fs::remove_dir_all(&root).ok();
    }

    /// A placed structure choosing its legs one by one (decided
    /// 2026-12-13): type-02 with leg A 1 m longer is drawn with the stick
    /// the line is resolved with for it — that leg's foot 1 m lower, every
    /// other line as the type's; without legs, the type's body; made once
    /// per combination, and none kept when no structure wants it any more.
    #[test]
    fn a_placed_structure_is_drawn_with_its_legs() {
        let (types, sections, dir) = example_with_a_set();
        let bodies = Bodies::load(&types, &sections);
        let t = types.get("type-02").unwrap();
        let legs: LegChoice = [("A".to_owned(), "+1.0".to_owned())].into();
        let key: LegKey = ("type-02".into(), None, legs.clone());
        assert!(bodies.has_legs_of([]));
        assert!(!bodies.has_legs_of([&key]));
        let with = bodies.with_legs(&types, &sections, [&key]);
        assert!(with.has_legs_of([&key]));
        let plain = with.get("type-02", None).unwrap();
        assert_eq!(
            with.get_placed("type-02", None, &LegChoice::new()),
            Some(plain)
        );
        let b = with.get_placed("type-02", None, &legs).unwrap();
        let stick = t.stick_parts_legs(None, &legs).unwrap();
        let lines: Vec<_> = b.members.iter().map(|m| m.points.clone()).collect();
        assert_eq!(lines, stick.into_iter().map(|p| p.1).collect::<Vec<_>>());
        let lowest = |b: &DrawnBody| {
            b.members
                .iter()
                .flat_map(|m| m.points.iter().map(|p| p[2]))
                .fold(f64::INFINITY, f64::min)
        };
        assert!((lowest(plain) - lowest(b) - 1.0).abs() < 1e-9);
        let moved = plain
            .members
            .iter()
            .zip(&b.members)
            .filter(|(a, b)| a.points != b.points)
            .count();
        assert!((1..=4).contains(&moved), "{moved}");
        // No structure wants them any more: none kept.
        let none = with.with_legs(&types, &sections, []);
        assert!(none.has_legs_of([]));
        assert_eq!(none.get_placed("type-02", None, &legs), Some(plain));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The example's legs, braces and arms as invented library angles (the
    /// members then have solids).
    fn angles() -> SectionLibrary {
        SectionLibrary::parse(
            "format = \"ohl-sections\"\nversion = 1\nname = \"b\"\ndefault_material = \"s\"\n\
             [[material]]\nid = \"s\"\nelasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n\
             [[section]]\nid = \"leg\"\nshape = \"equal_angle\"\nh = \"100 mm\"\nt = \"10 mm\"\nr = \"0 mm\"\n\
             [[section]]\nid = \"brace\"\nshape = \"equal_angle\"\nh = \"60 mm\"\nt = \"6 mm\"\nr = \"0 mm\"\n\
             [[section]]\nid = \"arm\"\nshape = \"equal_angle\"\nh = \"80 mm\"\nt = \"8 mm\"\nr = \"0 mm\"\n",
        )
        .unwrap()
    }

    /// Lean bodies (decided 2026-12-20): what is known of each at once is
    /// what the body made at once gives; each made when first asked for,
    /// the same to the last bit as made at once (every type and extension,
    /// and a type with legs chosen one by one, with solids and without);
    /// once made, kept, and shared by the copies.
    #[test]
    fn a_body_made_late_is_the_one_made_at_once() {
        let (types, _, dir) = example_with_a_set();
        made_late_as_at_once(&types);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The texts of the type files held in memory, as a project's session
    /// holds them.
    struct Held(String);

    impl ohl_structures::ItemText for Held {
        fn text(&self) -> std::borrow::Cow<'_, str> {
            (&self.0).into()
        }
    }

    /// The same with the types let go (2026-12-21): the bodies keep none of
    /// them, each made from its type read again, the same to the last bit;
    /// so when many threads ask for the bodies at once.
    #[test]
    fn a_body_is_the_same_from_a_type_let_go() {
        let (_, _, dir) = example_with_a_set();
        let held = |p: &Path| -> Option<Arc<dyn ohl_structures::ItemText>> {
            Some(Arc::new(Held(std::fs::read_to_string(p).unwrap())))
        };
        let types = StructureLibrary::load_dir_held(&dir, &held).unwrap();
        let n = types.len();
        assert_eq!(types.there(), (n, n));
        let lean = made_late_as_at_once(&types);
        let source = lean.lean.as_ref().unwrap();
        assert!(source.types.there().0 > 0, "those of the bodies asked for");
        // Every type of the library let go too: nothing but the texts.
        let light = types.light();
        let sections = angles();
        let lean = Bodies::lean(&light, &sections);
        let source = lean.lean.as_ref().unwrap();
        assert_eq!(source.types.there(), (0, n), "none kept by the bodies");
        let whole = Bodies::load(&types, &sections);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for t in types.ids() {
                        assert_eq!(lean.get(t, None), whole.get(t, None));
                    }
                });
            }
        });
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The bodies of `types` lean and made at once compared, with solids
    /// and without; the last lean ones.
    fn made_late_as_at_once(types: &StructureLibrary) -> Bodies {
        let mut last = None;
        let legs: LegChoice = [("A".to_owned(), "+1.0".to_owned())].into();
        let key: LegKey = ("type-02".into(), None, legs.clone());
        for sections in [angles(), SectionLibrary::default()] {
            let whole = Bodies::load(types, &sections).with_legs(types, &sections, [&key]);
            let lean = Bodies::lean(types, &sections).with_legs(types, &sections, [&key]);
            assert!(lean.is_lean() && !whole.is_lean());
            let (made, of) = lean.made_count();
            assert_eq!(made, 0);
            assert!(of >= 3, "{of}");
            let mut keys: Vec<(String, Option<String>, LegChoice)> = Vec::new();
            for t in types.iter() {
                keys.push((t.id.clone(), None, LegChoice::new()));
                for e in &t.extensions {
                    keys.push((t.id.clone(), Some(e.name.clone()), LegChoice::new()));
                }
            }
            keys.push(key.clone());
            for (id, ext, legs) in &keys {
                let (w, l) = (
                    whole.get_placed_ref(id, ext.as_deref(), legs),
                    lean.get_placed_ref(id, ext.as_deref(), legs),
                );
                assert_eq!(w.is_some(), l.is_some(), "{id} {ext:?}");
                let (Some(w), Some(l)) = (w, l) else {
                    continue;
                };
                // At once: what is known of it.
                let b = w.made();
                let known = Known::of(b);
                assert_eq!(l.members(), b.members.len());
                assert_eq!(l.members_box(), known.members_box);
                assert_eq!(l.reach(), known.reach);
                assert_eq!(l.triangles(), b.triangles());
                assert_eq!(l.outline().pole, b.pole);
                assert!(l.outline().members.is_empty());
            }
            assert_eq!(lean.made_count().0, 0);
            // A copy made before the bodies are: shares those made later.
            let copy = lean.with_placed(BTreeMap::new());
            for (id, ext, legs) in &keys {
                let (w, l) = (
                    whole.get_placed(id, ext.as_deref(), legs),
                    lean.get_placed(id, ext.as_deref(), legs),
                );
                assert_eq!(l, w, "{id} {ext:?}");
                // (To the last bit.)
                assert_eq!(format!("{l:?}"), format!("{w:?}"));
            }
            let b = lean.get_placed("type-02", None, &legs).unwrap();
            assert_eq!(b.triangles() > 0, sections != SectionLibrary::default());
            let (made, of) = lean.made_count();
            assert!(made > 0);
            assert_eq!(copy.made_count(), (made, of));
            assert!(std::ptr::eq(
                copy.get_placed("type-02", None, &legs).unwrap(),
                b
            ));
            last = Some(lean);
        }
        last.unwrap()
    }

    #[test]
    fn a_lattice_type_is_drawn_with_its_members_and_level_1_with_none() {
        let (types, sections) = example();
        let bodies = Bodies::load(&types, &sections);
        // type-02: 178 members, each a line between its joints, as the line
        // is resolved with (the stick drawing).
        let t = types.get("type-02").unwrap();
        let b = bodies.get("type-02", None).unwrap();
        assert_eq!(b.members.len(), 178);
        let stick = t.stick(None).unwrap();
        let lines: Vec<_> = b.members.iter().map(|m| m.points.clone()).collect();
        assert_eq!(lines, stick);
        assert_eq!(b.members[0].id.as_deref(), Some("m1"));
        // Its sections are `[[section]]` tables (no profile): lines only.
        assert_eq!(b.triangles(), 0);
        // type-01 is a stick figure: its symbol.
        assert!(bodies.get("type-01", None).is_none());
    }

    /// type-05 names the example's `.ohlp` pole (30 m long, 3 m in the
    /// ground, 700 mm at the ground line, 300 mm at the top, wall 8 mm):
    /// drawn as a hollow tube from the ground line to 27 m, no members.
    #[test]
    fn a_named_pole_is_drawn_with_its_outline() {
        let (types, sections) = example();
        let bodies = Bodies::load(&types, &sections);
        let b = bodies.get("type-05", None).unwrap();
        assert!(!b.has_members());
        let p = b.pole.as_ref().unwrap();
        assert_eq!(p.rings.len(), 2);
        for (r, want) in p.rings.iter().zip([(0.0, 0.7), (27.0, 0.3)]) {
            assert!((r.0 - want.0).abs() < 1e-9 && (r.1 - want.1).abs() < 1e-9);
        }
        assert!((p.wall.unwrap() - 0.008).abs() < 1e-12);
        assert_eq!(p.sides, None);
        // 16 sides: outer and inner faces 2 × 16 triangles each, the two
        // end rings 2 × 16 each.
        assert_eq!(b.triangles(), 4 * 32);
        // Every corner within the outline's radius at its height.
        for q in p.solid.iter().flatten() {
            let r = 0.35 + (0.15 - 0.35) * q[2] / 27.0;
            assert!(q[0].hypot(q[1]) <= r + 1e-9, "{q:?}");
            assert!(q[2] >= 0.0 && q[2] <= 27.0);
        }
        // Placed: at the structure's position, turned.
        let rings = b.placed_pole_rings([100.0, 200.0, 50.0], 90.0);
        assert_eq!(rings.len(), 2);
        assert_eq!(rings[0].len(), 17);
        assert_eq!(rings[0][0], rings[0][16]);
        assert!((rings[1][0][2] - 77.0).abs() < 1e-9);
        // Its extensions (none here) and the level 1 types: no pole.
        assert!(bodies.get("type-01", None).is_none());
    }

    /// A `[pole]` at level 2 (an outline, no wall): a 12-sided solid,
    /// across flats as given; on an extension raised, held down to the
    /// ground; an outline below the feet cut at the ground line.
    #[test]
    fn an_inline_pole_outline_is_raised_and_cut() {
        let text = "version = 3\nid = \"P\"\nname = \"p\"\nkind = \"pole\"\nfoot = \"1 m\"\n\
             [pole]\nshape = \"polygon\"\nsides = 12\n\
             [[pole.outline]]\nz = \"0 m\"\ndiameter = \"600 mm\"\n\
             [[pole.outline]]\nz = \"2 m\"\ndiameter = \"500 mm\"\n\
             [[pole.outline]]\nz = \"21 m\"\ndiameter = \"250 mm\"\n\
             [[extension]]\nname = \"+3\"\ndz = \"3 m\"\n";
        let t = StructureType::parse(Path::new("p.ohls"), text).unwrap();
        assert_eq!(t.pole_detail(), Some(ohl_structures::Detail::Outline));
        let o = PoleOutline::of(&t, None, &SectionLibrary::default()).unwrap();
        assert_eq!(o.wall, None);
        // As written: the feet at 1 m, the ring at 0 m below the ground
        // cut at the ground line (half-way to 2 m: 550 mm).
        let p = DrawnPole::new(&o, t.lift(None).unwrap()).unwrap();
        assert_eq!(p.rings.len(), 3);
        assert!((p.rings[0].0).abs() < 1e-12 && (p.rings[0].1 - 0.55).abs() < 1e-12);
        assert!((p.rings[2].0 - 20.0).abs() < 1e-12);
        // Solid: 2 bands of 12 × 2, two end faces of 10 each.
        assert_eq!(p.solid.len(), 2 * 24 + 2 * 10);
        // Across flats: the flat at −y lies at half the diameter.
        let s = ring(0.6, Some(12));
        let low = s.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min);
        assert!((low + 0.3).abs() < 1e-12);
        // On the extension: raised 3 m, the lowest diameter held down.
        let up = DrawnPole::new(&o, t.lift(Some("+3")).unwrap()).unwrap();
        assert_eq!(up.rings[0], (0.0, 0.6));
        assert!((up.rings[1].0 - 2.0).abs() < 1e-12);
        assert!((up.rings.last().unwrap().0 - 23.0).abs() < 1e-12);
    }

    #[test]
    fn placed_lines_are_the_engine_placement() {
        let (types, sections) = example();
        let bodies = Bodies::load(&types, &sections);
        let t = types.get("type-02").unwrap();
        let at = [1000.0, 2000.0, 400.0];
        assert_eq!(
            bodies.get("type-02", None).unwrap().placed_lines(at, 30.0),
            t.place_stick(at, 30.0, None).unwrap().to_vecs()
        );
    }

    /// A one-member frame of a library angle: the solid is the angle's
    /// outline swept along the member.
    #[test]
    fn a_profile_is_swept_along_its_member() {
        let (_, sections) = example();
        let text = r#"
format = "ohl-structure"
version = 2
id = "post"
name = "post"
kind = "other"
[[node]]
id = "a"
point = ["0 m", "0 m", "0 m"]
support = "fixed"
[[node]]
id = "b"
point = ["0 m", "0 m", "10 m"]
[[member]]
id = "m"
nodes = ["a", "b"]
section = "EA-61x7"
kind = "frame"
"#;
        let t = StructureType::parse(Path::new("post.ohls"), text).unwrap();
        let model = Model::from_structure_type_with(text, &sections).unwrap();
        let b = DrawnBody::of(&t, None, Some(&model)).unwrap();
        let s = &b.members[0].solid;
        // 6 sides × 2 triangles, two ends of 4 triangles.
        assert_eq!(s.len(), 12 + 8);
        // Every corner lies on the member's ends, within the leg length
        // (61 mm) of the axis.
        for p in s.iter().flatten() {
            assert!(p[2].abs() < 1e-9 || (p[2] - 10.0).abs() < 1e-9);
            assert!(p[0].hypot(p[1]) < 0.061);
        }
        // The outline's area is the angle's without the root fillet:
        // 61 × 7 + 54 × 7 = 805 mm².
        let o = outline(&sections.section("EA-61x7").unwrap().shape);
        let area: f64 = (0..o.len())
            .map(|k| {
                let (u, v) = (o[k], o[(k + 1) % o.len()]);
                u[0] * v[1] - v[0] * u[1]
            })
            .sum::<f64>()
            / 2.0;
        assert!((area - 805e-6).abs() < 1e-9, "{area}");
        // About its centroid.
        let c = centroid(&o);
        assert!(c[0].abs() < 1e-12 && c[1].abs() < 1e-12);
    }

    #[test]
    fn members_turn_as_the_finite_element_model_turns_them() {
        let mut model = Model::default();
        for (id, p) in [("a", [0.0, 0.0, 0.0]), ("b", [3.0, 1.0, 4.0])] {
            model.nodes.push(crate::model::Node::free(id, p));
        }
        let mut m = Member::new("m", crate::MemberKind::Frame, 0, 1, 0);
        m.reference = Some([1.0, 0.0, 0.0]);
        m.roll = 0.4;
        let e = crate::element::axes(&model, &m);
        let ours = axes(model.nodes[0].point, model.nodes[1].point, &m);
        for (r, row) in ours.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                assert!((v - e[(r, c)]).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn concave_outlines_split_into_their_triangles() {
        // An I of 12 corners: 10 triangles, their areas the outline's.
        let o = outline(&Shape::ISection {
            h: 0.2,
            b: 0.1,
            tw: 0.01,
            tf: 0.02,
            r: 0.0,
        });
        let t = ears(&o);
        assert_eq!(t.len(), 10);
        let area: f64 = t
            .iter()
            .map(|[i, j, k]| {
                let (a, b, c) = (o[*i], o[*j], o[*k]);
                ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
            })
            .sum();
        // 2 × 0.1 × 0.02 + 0.16 × 0.01 = 0.0056 m².
        assert!((area - 0.0056).abs() < 1e-12, "{area}");
    }
}
