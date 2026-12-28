// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where the joints, members, points, wire points and strings of a
//! structure are, in its own axes, and what is picked at a place on the
//! screen.

use ohl_structures::{InsulatorLibrary, StructureType};

/// Something picked: in the 3D view, a table row, an item of the header.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Handle {
    /// A joint (`[[node]]`), by id.
    Joint(String),
    /// A member, by id.
    Member(String),
    /// A point where strings hang, by label.
    Point(String),
    /// A wire point, by label.
    Wire(String),
}

impl Handle {
    /// In words: "joint N1".
    pub fn describe(&self) -> String {
        match self {
            Handle::Joint(id) => format!("joint {id}"),
            Handle::Member(id) => format!("member {id}"),
            Handle::Point(l) => format!("point {l}"),
            Handle::Wire(l) => format!("wire point {l}"),
        }
    }
}

/// The positions (local axes) of the joints, points and wire points of a
/// structure, and its strings (top, wire point).
#[derive(Debug, Clone, Default)]
pub struct Geometry {
    /// Joints: id, position, supported.
    pub joints: Vec<(String, [f64; 3], bool)>,
    /// Members: id, ends, with a section.
    pub members: Vec<(String, [f64; 3], [f64; 3], bool)>,
    /// Points: label, position.
    pub points: Vec<(String, [f64; 3])>,
    /// Wire points: label, position, set.
    pub wires: Vec<(String, [f64; 3], Option<u32>)>,
    /// Strings: label, top, wire point.
    pub strings: Vec<(String, [f64; 3], [f64; 3])>,
    /// The stick figure or the `[[body]]` polylines.
    pub sticks: Vec<Vec<[f64; 3]>>,
    /// The pole's outline as a wireframe: a ring at each height and the
    /// lines along it.
    pub pole: Vec<Vec<[f64; 3]>>,
    /// The joints and members of the extension shown (their ids).
    pub extension: std::collections::BTreeSet<String>,
    /// The attach joints among [`Geometry::joints`] (their ids): strings
    /// hang there ([`ohl_structures::JointKind::Attach`], given or worked
    /// out).
    pub attach: std::collections::BTreeSet<String>,
    /// The rigid links: from a joint to an attachment point at an offset
    /// (none drawn at zero offset), [`RigidLink`].
    pub links: Vec<RigidLink>,
    /// The strings that are post insulators, as drawn ([`PostDrawn`];
    /// 2026-11-15).
    pub posts: Vec<PostDrawn>,
    /// The equipment fixed to it ([`EquipmentDrawn`]; 2026-12-27).
    pub equipment: Vec<EquipmentDrawn>,
}

/// A piece of equipment drawn (`[[equipment]]`): a box about its middle, in
/// the structure's axes.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipmentDrawn {
    /// Its name.
    pub name: String,
    /// Its middle, m.
    pub at: [f64; 3],
    /// Its box, m: right of the line, ahead, up (none: not given, drawn as
    /// a small cube without its size meaning anything).
    pub size: Option<[f64; 3]>,
    /// What it is fixed to where its middle is not there: its joint, or the
    /// pole's axis beside it.
    pub held_at: Option<[f64; 3]>,
}

impl EquipmentDrawn {
    /// The colour both programs draw it in.
    pub const COLOUR: [u8; 4] = [95, 175, 165, 255];

    /// The box drawn: its opposite corners.
    pub fn corners(&self) -> [[f64; 3]; 2] {
        let size = self.size.unwrap_or([0.4; 3]);
        [-0.5, 0.5].map(|s| [0, 1, 2].map(|k| self.at[k] + s * size[k]))
    }

    /// Corner `n` of its box: bit k says which end along axis k.
    fn corner(&self, n: usize) -> [f64; 3] {
        let c = self.corners();
        [0, 1, 2].map(|k| c[(n >> k) & 1][k])
    }

    /// The twelve edges of its box as one line (four of them twice).
    pub fn edges(&self) -> [[f64; 3]; 16] {
        [0, 1, 3, 2, 0, 4, 5, 1, 5, 7, 3, 7, 6, 2, 6, 4].map(|n| self.corner(n))
    }

    /// The faces of its box: the axis across each, its corners
    /// counter-clockwise seen from outside.
    pub fn faces(&self) -> [(usize, [[f64; 3]; 4]); 6] {
        [0, 1, 2, 3, 4, 5].map(|f| {
            let k = f % 3;
            let (u, v) = (1 << ((k + 1) % 3), 1 << ((k + 2) % 3));
            let round = match f / 3 {
                0 => [0, v, u | v, u],
                _ => [0, u, u | v, v].map(|n| n | 1 << k),
            };
            (k, round.map(|n| self.corner(n)))
        })
    }
}

/// A post insulator drawn (a string with `post`, structure file version
/// 13): from its base (its top point) to its wire point, in the
/// structure's axes.
#[derive(Debug, Clone, PartialEq)]
pub struct PostDrawn {
    /// The string's label.
    pub label: String,
    /// Its base, m.
    pub base: [f64; 3],
    /// Its top (its wire point), m.
    pub top: [f64; 3],
    /// On a hinged base (braced: its brace is another string to its wire
    /// point).
    pub hinged: bool,
    /// The direction its clamp holds a jumper in, a unit vector (its exit
    /// angle from the horizontal, level when not given, and its direction
    /// in plan); none when no direction in plan is given (it then points
    /// towards the jumper's other end, not known here).
    pub exit: Option<[f64; 3]>,
}

impl PostDrawn {
    /// Its length, m.
    pub fn length(&self) -> f64 {
        (0..3)
            .map(|k| (self.top[k] - self.base[k]).powi(2))
            .sum::<f64>()
            .sqrt()
    }
}

/// The unit vector of a post's clamp at `angle` from the horizontal and
/// `direction` in plan (0 ahead, 90 right), degrees, structure axes — as
/// the line holds a jumper there (`ohl_line` `post_direction`).
pub fn exit_vector(angle: f64, direction: f64) -> [f64; 3] {
    let (e, d) = (angle.to_radians(), direction.to_radians());
    [e.cos() * d.sin(), e.cos() * d.cos(), e.sin()]
}

/// A rigid link drawn: from a joint to an attachment point at an offset
/// (2026-10-21), in the structure's axes.
#[derive(Debug, Clone, PartialEq)]
pub struct RigidLink {
    /// The attachment point's label.
    pub label: String,
    /// The joint's id.
    pub joint: String,
    /// The joint, m.
    pub from: [f64; 3],
    /// The attachment point, m.
    pub to: [f64; 3],
}

impl RigidLink {
    /// The offset, from the joint to the point, m.
    pub fn offset(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| self.to[k] - self.from[k])
    }

    /// Its length, m.
    pub fn length(&self) -> f64 {
        let o = self.offset();
        (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt()
    }
}

/// The feet of `t` standing as `geometry` has it, m: where its
/// foundations meet it.
pub fn feet_of(t: &StructureType, geometry: &Geometry) -> Vec<[f64; 3]> {
    if t.pole.is_some() || t.kind == ohl_structures::structures::StructureKind::Pole {
        return vec![[0.0, 0.0, t.foot_level()]];
    }
    (geometry.joints.iter())
        .filter(|j| j.2)
        .map(|j| j.1)
        .collect()
}

/// The geometry of `t` in its axes; strings placed with `insulators`.
pub fn geometry(t: &StructureType, insulators: &InsulatorLibrary) -> Geometry {
    geometry_with(t, insulators, None)
}

/// The same, standing on extension `extension` (its piece below the
/// feet, legs lowered, as the finite-element model has them: the body is
/// not raised); one that does not resolve shows the body as written.
pub fn geometry_with(
    t: &StructureType,
    insulators: &InsulatorLibrary,
    extension: Option<&str>,
) -> Geometry {
    geometry_placed(t, insulators, extension, &ohl_structures::LegChoice::new())
}

/// The same for a placed structure choosing its legs one by one (`legs`,
/// from the line; decided 2026-12-13): each chosen leg lowered along its
/// leg member as the finite-element model of the placed structure has it
/// ([`StructureType::extended_legs`]); legs that do not resolve show the
/// structure on its extension without them.
pub fn geometry_placed(
    t: &StructureType,
    insulators: &InsulatorLibrary,
    extension: Option<&str>,
    legs: &ohl_structures::LegChoice,
) -> Geometry {
    let si = |p: &[ohl_core::units::Length; 3]| p.map(|v| v.si());
    let body = t
        .extended_legs(extension, legs)
        .or_else(|_| t.extended(extension))
        .or_else(|_| t.extended(None))
        .expect("the body as written");
    let mut g = Geometry {
        joints: body
            .nodes
            .iter()
            .map(|n| (n.id.clone(), si(&n.point), n.support.is_some()))
            .collect(),
        extension: body.added.clone(),
        pole: pole_wireframe(t),
        attach: t
            .joints()
            .into_iter()
            .filter(|j| j.kind == Some(ohl_structures::JointKind::Attach))
            .map(|j| j.id)
            .collect(),
        ..Default::default()
    };
    let joint = |id: &str| g.joints.iter().find(|j| j.0 == id).map(|j| j.1);
    g.members = body
        .members
        .iter()
        .filter_map(|m| {
            Some((
                m.id.clone(),
                joint(&m.nodes[0])?,
                joint(&m.nodes[1])?,
                m.section.is_some(),
            ))
        })
        .collect();
    // Placed with the feet on the ground at the feet's level: local axes.
    let foot = t.foot_level();
    if let Ok(placed) = t.place_strings([0.0, 0.0, foot], 0.0, None, insulators) {
        g.points = placed
            .points
            .iter()
            .map(|p| (p.label.clone(), p.position))
            .collect();
        g.wires = placed
            .wires
            .iter()
            .map(|w| (w.label.clone(), w.position, w.set))
            .collect();
        let at = |label: &str| {
            g.points
                .iter()
                .map(|p| (&p.0, p.1))
                .chain(g.wires.iter().map(|w| (&w.0, w.1)))
                .find(|(l, _)| *l == label)
                .map(|(_, p)| p)
        };
        g.strings = placed
            .strings
            .iter()
            .filter_map(|s| Some((s.label.clone(), at(&s.top)?, at(&s.wire)?)))
            .collect();
        // Posts: a string with `post`, or one naming a library post.
        g.posts = placed
            .strings
            .iter()
            .filter(|s| {
                s.post
                    || s.insulator
                        .as_deref()
                        .and_then(|i| insulators.get(i))
                        .is_some_and(|a| a.kind == ohl_structures::AssemblyKind::Post)
            })
            .filter_map(|s| {
                Some(PostDrawn {
                    label: s.label.clone(),
                    base: at(&s.top)?,
                    top: at(&s.wire)?,
                    hinged: s.hinged,
                    exit: s
                        .exit_direction_deg
                        .map(|d| exit_vector(s.exit_angle_deg.unwrap_or(0.0), d)),
                })
            })
            .collect();
    } else {
        g.points = t
            .points
            .iter()
            .map(|p| (p.label.clone(), si(&p.position())))
            .collect();
    }
    // The rigid links of the points at an offset from their joints: the
    // joint where it is drawn (a node of the body, else as the type
    // places it), the point where it is drawn.
    let joints = t.joints();
    for p in &t.points {
        if t.point_offset(p) == [0.0; 3] {
            continue;
        }
        let Some(to) = g.points.iter().find(|q| q.0 == p.label).map(|q| q.1) else {
            continue;
        };
        let from = g
            .joints
            .iter()
            .find(|j| j.0 == p.joint)
            .map(|j| j.1)
            .or_else(|| joints.iter().find(|j| j.id == p.joint).map(|j| j.position));
        if let Some(from) = from {
            g.links.push(RigidLink {
                label: p.label.clone(),
                joint: p.joint.clone(),
                from,
                to,
            });
        }
    }
    g.equipment = (t.equipment.iter().enumerate())
        .filter_map(|(k, e)| {
            let joint = (e.joint.as_deref())
                .and_then(|j| g.joints.iter().find(|q| q.0 == j))
                .map(|q| q.1);
            let at = (e.at.as_ref()).map(si).or(joint)?;
            let axis = t.pole.is_some().then_some([0.0, 0.0, at[2]]);
            Some(EquipmentDrawn {
                name: e.name(k),
                at,
                size: e.box_size(),
                held_at: joint.or(axis).filter(|p| *p != at),
            })
        })
        .collect();
    if t.members.is_empty() {
        // The stick figure (or the body lines), back in local axes.
        if let Ok(lines) = t.stick(None) {
            g.sticks = lines
                .into_iter()
                .map(|l| l.into_iter().map(|p| [p[0], p[1], p[2] + foot]).collect())
                .collect();
        }
    } else {
        for b in &t.body {
            g.sticks.push(b.points.iter().map(si).collect());
        }
    }
    g
}

impl Geometry {
    /// Every position drawn.
    pub fn all(&self) -> impl Iterator<Item = [f64; 3]> + '_ {
        self.joints
            .iter()
            .map(|j| j.1)
            .chain(self.points.iter().map(|p| p.1))
            .chain(self.wires.iter().map(|w| w.1))
            .chain(self.sticks.iter().flatten().copied())
            .chain(self.pole.iter().flatten().copied())
            .chain(self.equipment.iter().flat_map(|e| e.corners()))
    }

    /// Where the point or wire point `label` is.
    pub fn at(&self, label: &str) -> Option<[f64; 3]> {
        self.points
            .iter()
            .map(|p| (&p.0, p.1))
            .chain(self.wires.iter().map(|w| (&w.0, w.1)))
            .find(|(l, _)| *l == label)
            .map(|(_, p)| p)
    }
}

/// Where `h` is drawn (local axes; a member at its middle).
pub fn position(g: &Geometry, h: &Handle) -> Option<[f64; 3]> {
    match h {
        Handle::Joint(id) => g.joints.iter().find(|j| &j.0 == id).map(|j| j.1),
        Handle::Point(l) => g.points.iter().find(|p| &p.0 == l).map(|p| p.1),
        Handle::Wire(l) => g.wires.iter().find(|w| &w.0 == l).map(|w| w.1),
        Handle::Member(id) => g
            .members
            .iter()
            .find(|m| &m.0 == id)
            .map(|m| [0, 1, 2].map(|k| 0.5 * (m.1[k] + m.2[k]))),
    }
}

/// The handle nearest to `at` (screen pixels, `project` from local axes)
/// within `radius`: joints, points and wire points first, then members.
pub fn pick(
    g: &Geometry,
    project: &impl Fn([f64; 3]) -> Option<[f64; 2]>,
    at: [f64; 2],
    radius: f64,
) -> Option<Handle> {
    pick_at(g, project, at, radius).map(|(h, _)| h)
}

/// [`pick`], with the point on the screen it snapped to (the snap
/// marker's place, decided 2026-11-12): a joint's or point's own place, the
/// nearest point of a rigid link or a member as projected. The one search
/// of the click and the marker, so the two never disagree.
pub fn pick_at(
    g: &Geometry,
    project: &impl Fn([f64; 3]) -> Option<[f64; 2]>,
    at: [f64; 2],
    radius: f64,
) -> Option<(Handle, [f64; 2])> {
    let dist = |q: [f64; 2]| ((q[0] - at[0]).powi(2) + (q[1] - at[1]).powi(2)).sqrt();
    let nearest = |found: Vec<(Option<[f64; 2]>, Handle)>| {
        found
            .into_iter()
            .filter_map(|(q, h)| {
                let q = q?;
                let d = dist(q);
                (d <= radius).then_some((d, h, q))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|b| (b.1, b.2))
    };
    let handles = g
        .points
        .iter()
        .map(|(l, p)| (project(*p), Handle::Point(l.clone())))
        .chain(
            g.wires
                .iter()
                .map(|(l, p, _)| (project(*p), Handle::Wire(l.clone()))),
        )
        .chain(
            g.joints
                .iter()
                .map(|(id, p, _)| (project(*p), Handle::Joint(id.clone()))),
        )
        .collect();
    if let Some(h) = nearest(handles) {
        return Some(h);
    }
    // The point of a segment nearest to `at`, as projected.
    let segment = |a: [f64; 3], b: [f64; 3]| -> Option<[f64; 2]> {
        let (qa, qb) = (project(a)?, project(b)?);
        Some(ohl_core::geometry::closest_on_segment_2d(at, qa, qb).0)
    };
    // A rigid link picks its attachment point.
    let links = g
        .links
        .iter()
        .map(|l| (segment(l.from, l.to), Handle::Point(l.label.clone())))
        .collect();
    if let Some(h) = nearest(links) {
        return Some(h);
    }
    let members = g
        .members
        .iter()
        .map(|(id, a, b, _)| (segment(*a, *b), Handle::Member(id.clone())))
        .collect();
    nearest(members)
}

/// The compass's radius: beyond the structure's reach in plan, a third of
/// its height at least.
pub fn compass_radius(g: &Geometry) -> f64 {
    let reach = g.all().map(|p| p[0].hypot(p[1])).fold(3.0, f64::max);
    let (lo, hi) = g
        .all()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p[2]), b.max(p[2]))
        });
    (reach * 1.25).max(0.35 * (hi - lo).max(0.0))
}

/// From `top` to `at`: the angle from straight down (0 hanging, 90 level),
/// the direction in plan (clockwise from ahead, +y) in degrees, and the
/// distance.
pub fn polar(top: [f64; 3], at: [f64; 3]) -> (f64, f64, f64) {
    let d = [0, 1, 2].map(|k| at[k] - top[k]);
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len < 1e-9 {
        return (0.0, 0.0, 0.0);
    }
    let down = (-d[2] / len).clamp(-1.0, 1.0).acos().to_degrees();
    let dir = if d[0].hypot(d[1]) < 1e-9 {
        0.0
    } else {
        d[0].atan2(d[1]).to_degrees().rem_euclid(360.0)
    };
    (down, dir, len)
}

/// Lines around a round pole's rings (a 24-gon) and along it.
const ROUND_SIDES: u32 = 24;

/// The pole's outline (`[pole]`) as lines: a ring at each height (a
/// polygon with its corners, a 24-gon for a round pole) and a line along
/// the pole at every corner (every third for a round pole).
pub fn pole_wireframe(t: &StructureType) -> Vec<Vec<[f64; 3]>> {
    let Some(p) = t.pole.as_ref().and_then(ohl_structures::PoleRef::inline) else {
        return Vec::new();
    };
    let rings = p.rings();
    if rings.is_empty() {
        return Vec::new();
    }
    let (n, step, circum) = match p.polygon_sides() {
        Some(n) => (n, 1, 1.0 / (std::f64::consts::PI / f64::from(n)).cos()),
        None => (ROUND_SIDES, 3, 1.0),
    };
    // A side at the bottom of a polygon (as the section library has it).
    let corner = |k: u32, z: f64, d: f64| {
        let a = std::f64::consts::TAU * (f64::from(k) + 0.5) / f64::from(n)
            - std::f64::consts::FRAC_PI_2;
        let r = 0.5 * d * circum;
        [r * a.cos(), r * a.sin(), z]
    };
    let mut lines: Vec<Vec<[f64; 3]>> = rings
        .iter()
        .map(|&(z, d)| (0..=n).map(|k| corner(k % n, z, d)).collect())
        .collect();
    if rings.len() >= 2 {
        for k in (0..n).step_by(step) {
            lines.push(rings.iter().map(|&(z, d)| corner(k, z, d)).collect());
        }
    }
    lines
}
