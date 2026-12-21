// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A copied arm stretched at its root to the legs where it is pasted**
//! (2026-12-21). The root of an arm is where it was joined to more than was
//! copied: two joints side by side, or two over two. They go onto the two legs
//! of the face the arm points out of, at the height of the joint picked and at
//! the level above it. The tip goes where the copy's was: as far from the
//! body's axis, or as far from its face, and as far above or below its root.
//!
//! What is between follows so that every line that ran straight to the tip runs
//! straight to it again: a joint keeps its share `s` of the way out, and what
//! it lies beside the line from the root's middle to the tip is stretched as
//! the root is. The loads in the arm change with it: known after a run only.

use ohl_structure_edit::legs::{Legs, SAME};
use ohl_structures::StructureType;

use crate::joint_kinds::Map;
use crate::paste_fit::Fitted;
use crate::paste_part::Placed;
use ohl_core::geometry::vec3::{add, cross, dot, norm, scale, sub};

/// From where the tip is as far as the copy's was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Reach {
    /// The body's axis: the wire stays where it is across the line.
    #[default]
    Axis,
    /// The body's face: the arm stays as long as it is.
    Face,
}

/// How far the tip is from the axis and from the face, m, for each choice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reaches {
    /// Kept from the axis: axis, face.
    pub axis: [f64; 2],
    /// Kept from the face: axis, face.
    pub face: [f64; 2],
}

/// A point of the structure this near a tip is said, m.
const NEAR_TIP: f64 = 1.5;

/// The axis (0: x, 1: y) and the side (±1) of the face the copied arm `part`,
/// turned by `map`, points out of. None: it is no arm.
pub fn points_out(part: &StructureType, open: &[String], map: &Map) -> Option<(usize, f64)> {
    let turned: Vec<[f64; 3]> = part
        .nodes
        .iter()
        .map(|n| map.apply(n.point.map(|v| v.si())))
        .collect();
    let root: Vec<[f64; 3]> = part
        .nodes
        .iter()
        .zip(&turned)
        .filter(|(n, _)| open.contains(&n.id))
        .map(|x| *x.1)
        .collect();
    if !matches!(root.len(), 2 | 4) || turned.len() <= root.len() {
        return None;
    }
    let n = root.len() as f64;
    let middle = [0, 1].map(|k| root.iter().map(|p| p[k]).sum::<f64>() / n);
    let flat = |p: &[f64; 3]| (p[0] - middle[0]).hypot(p[1] - middle[1]);
    let tip = turned.iter().max_by(|a, b| flat(a).total_cmp(&flat(b)))?;
    let d = [tip[0] - middle[0], tip[1] - middle[1]];
    let k = usize::from(d[1].abs() > d[0].abs());
    Some((k, d[k].signum()))
}

/// Two joints of a root at one height, along the face.
type Pair = [[f64; 3]; 2];

/// The copied arm `part` turned by `map`, its root (among its joints `open`)
/// stretched to the legs of `t` at the height of joint `onto`. None: the copy
/// is no arm, or `t` has no four legs with a level there. Err: why not there.
pub fn fitted_arm(
    part: &StructureType,
    open: &[String],
    map: &Map,
    t: &StructureType,
    onto: &str,
    reach: Reach,
) -> Option<Result<Fitted, String>> {
    let turned: Vec<(String, [f64; 3])> = part
        .nodes
        .iter()
        .map(|n| (n.id.clone(), map.apply(n.point.map(|v| v.si()))))
        .collect();
    let root: Vec<[f64; 3]> = turned
        .iter()
        .filter(|(j, _)| open.contains(j))
        .map(|x| x.1)
        .collect();
    if !matches!(root.len(), 2 | 4) || turned.len() <= root.len() {
        return None;
    }
    // Out: from the root's middle to the joint farthest from it, along the
    // axis it lies closest to.
    let mean = |v: &[[f64; 3]]| {
        scale(
            v.iter().fold([0.0; 3], |a, b| add(a, *b)),
            1.0 / v.len() as f64,
        )
    };
    let middle = mean(&root);
    let flat = |p: [f64; 3]| (p[0] - middle[0]).hypot(p[1] - middle[1]);
    let tip = turned
        .iter()
        .map(|x| x.1)
        .reduce(|a, b| if flat(b) > flat(a) + 1e-6 { b } else { a })?;
    let d = sub(tip, middle);
    let k = usize::from(d[1].abs() > d[0].abs());
    let side = d[k].signum();
    let out = |p: [f64; 3]| side * p[k];
    // The root's joints, height by height, along the face.
    let low = root.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let (lower, upper): (Vec<_>, Vec<_>) = root.iter().partition(|p| p[2] - low <= SAME);
    let pair = |mut v: Vec<[f64; 3]>| -> Option<Pair> {
        v.sort_by(|a, b| a[1 - k].total_cmp(&b[1 - k]));
        let p: Pair = v.try_into().ok()?;
        // Side by side, at one height and in one face.
        (p[1][1 - k] - p[0][1 - k] > 5.0 * SAME
            && (p[1][2] - p[0][2]).abs() <= SAME
            && (p[1][k] - p[0][k]).abs() <= SAME)
            .then_some(p)
    };
    let own = [
        Some(pair(lower)?),
        match upper.is_empty() {
            true => None,
            false => Some(pair(upper)?),
        },
    ];
    // Shares: along the face, up the root, out to the tip.
    let of = Shares::new(&own, tip)?;
    let shares: Vec<[f64; 3]> = turned.iter().map(|x| of.of(x.1)).collect();
    let copied_tip = part
        .nodes
        .iter()
        .find(|n| map.apply(n.point.map(|v| v.si())) == tip)
        .map(|n| n.point.map(|v| v.si()));
    // All of it stands out of the face, the copied tip the farthest.
    if shares.iter().any(|s| !(-0.02..=1.02).contains(&s[2])) {
        return None;
    }
    if own[1].is_some()
        && shares
            .iter()
            .any(|s| s[2] > 0.99 && s[0].abs() > SAME && (s[1] * of.up[2]).abs() > SAME)
    {
        return Some(Err(
            "its tip is wide and high: stretched, its chords would not stay straight".to_owned(),
        ));
    }

    let g = ohl_structure_edit::geometry(t, &Default::default());
    let legs = Legs::of(&g, t);
    let z = legs.at.get(onto)?[2];
    if legs.legs.len() != 4 || !legs.levels.iter().any(|l| (l - z).abs() <= SAME) {
        return None;
    }
    let there = |z: f64| -> Option<Pair> {
        let mut c: Vec<[f64; 3]> = (0..4)
            .map(|k| {
                let [x, y] = legs.leg_at(k, z);
                [x, y, z]
            })
            .collect();
        c.sort_by(|a, b| out(*b).total_cmp(&out(*a)));
        c.truncate(2);
        pair(c)
    };
    let above = match own[1] {
        None => None,
        Some(_) => match legs.levels.iter().copied().find(|l| *l > z + SAME) {
            Some(up) => Some(there(up)?),
            None => {
                return Some(Err(
                    "the legs have no level above this one for its upper chords: click the joint \
                     one level down"
                        .to_owned(),
                ));
            }
        },
    };
    let to = [Some(there(z)?), above];
    // The tip: as far above or below the level of the root nearest to it.
    let level = usize::from(own[1].is_some_and(|u| {
        (tip[2] - u[0][2]).abs() < (tip[2] - own[0].expect("the lower")[0][2]).abs()
    }));
    let (a, b) = (own[level]?, to[level]?);
    let (from_axis, from_face) = (out(tip), out(tip) - out(a[0]));
    let face = out(b[0]);
    let reaches = Reaches {
        axis: [from_axis, from_axis - face],
        face: [from_face + face, from_face],
    };
    let at_out = match reach {
        Reach::Axis => reaches.axis[0],
        Reach::Face => reaches.face[0],
    };
    if at_out - face < 5.0 * SAME {
        return Some(Err(format!(
            "its tip, {from_axis:.2} m from the axis, would lie within the body here ({face:.2} m)"
        )));
    }
    let mut new_tip = [0.0; 3];
    new_tip[k] = side * at_out;
    new_tip[1 - k] = tip[1 - k] + mean(&b)[1 - k] - mean(&a)[1 - k];
    new_tip[2] = tip[2] + b[0][2] - a[0][2];
    let put = Put::new(&own, &to, new_tip, &of);
    // The points do not come along: one near either tip is said.
    let mut notes = Vec::new();
    for p in &t.points {
        let at = p.position().map(|v| v.si());
        let d = ohl_core::geometry::vec3::dist(at, new_tip);
        if d <= NEAR_TIP {
            notes.push(format!(
                "point {} is {d:.2} m from the new tip; move it with the arm?",
                p.label
            ));
        } else if copied_tip.is_some_and(|c| ohl_core::geometry::vec3::dist(at, c) <= NEAR_TIP) {
            notes.push(format!(
                "point {} is at the copied arm's tip and does not come along: the new tip has \
                 none",
                p.label
            ));
        }
    }
    let at = turned
        .iter()
        .zip(&shares)
        .map(|((j, _), s)| (j.clone(), put.point(*s)))
        .collect();
    let change = |name: &str, a: f64, b: f64| match (a - b).abs() < 5e-3 {
        true => format!("{name} {a:.2} m"),
        false => format!("{name} {b:.2} m instead of {a:.2} m"),
    };
    let width = |p: &Pair| p[1][1 - k] - p[0][1 - k];
    let mut words = change("width at the root", width(&own[0]?), width(&to[0]?));
    if let (Some(u), Some(v)) = (own[1], to[1]) {
        words.push_str(&format!(
            ", {}",
            change("height", u[0][2] - own[0]?[0][2], v[0][2] - to[0]?[0][2])
        ));
    }
    Some(Ok(Fitted {
        at: Placed { map: *map, at },
        words,
        z,
        there: Vec::new(),
        made_by: Vec::new(),
        reaches: Some(reaches),
        notes,
    }))
}

/// The directions a point is measured in: along the face `x` (m), up the root
/// `y` (1: its upper joints; m where it has none) and out `s` (1: the tip),
/// `p = o + x·along + y·up + s·(tip − o)`.
struct Shares {
    o: [f64; 3],
    along: [f64; 3],
    up: [f64; 3],
    out: [f64; 3],
}

impl Shares {
    fn new(root: &[Option<Pair>; 2], tip: [f64; 3]) -> Option<Self> {
        let low = root[0]?;
        let mid = |p: &Pair| scale(add(p[0], p[1]), 0.5);
        let o = mid(&low);
        let d = sub(low[1], low[0]);
        let up = root[1].map_or([0.0, 0.0, 1.0], |u| sub(mid(&u), o));
        let s = Self {
            o,
            along: scale(d, 1.0 / norm(d)),
            up,
            out: sub(tip, o),
        };
        (s.volume().abs() > 1e-6).then_some(s)
    }

    fn volume(&self) -> f64 {
        dot(cross(self.along, self.up), self.out)
    }

    fn of(&self, p: [f64; 3]) -> [f64; 3] {
        let (v, q) = (self.volume(), sub(p, self.o));
        [
            dot(cross(q, self.up), self.out) / v,
            dot(cross(self.along, q), self.out) / v,
            dot(cross(self.along, self.up), q) / v,
        ]
    }
}

/// Where the shares go: at each of the root's heights a line through its two
/// joints (`c + m·x`), between them in proportion.
struct Put {
    c: [f64; 3],
    m: [f64; 3],
    /// What a step up adds to `c` and to `m`.
    dc: [f64; 3],
    dm: [f64; 3],
    tip: [f64; 3],
}

impl Put {
    fn new(own: &[Option<Pair>; 2], to: &[Option<Pair>; 2], tip: [f64; 3], of: &Shares) -> Self {
        let line = |own: &Pair, to: &Pair| {
            let (a, b) = (of.of(own[0])[0], of.of(own[1])[0]);
            let m = scale(sub(to[1], to[0]), 1.0 / (b - a));
            (sub(to[0], scale(m, a)), m)
        };
        let both = |k: usize| Some(line(own[k].as_ref()?, to[k].as_ref()?));
        let (c, m) = both(0).expect("the lower joints of the root");
        let (dc, dm) = match both(1) {
            Some((c1, m1)) => (sub(c1, c), sub(m1, m)),
            None => ([0.0, 0.0, 1.0], [0.0; 3]),
        };
        Self { c, m, dc, dm, tip }
    }

    fn point(&self, [x, y, s]: [f64; 3]) -> [f64; 3] {
        // On a line from the root to the tip x and y shrink as 1 − s: so
        // does each of these terms, and the line stays one.
        let r = 1.0 - s;
        let twist = if r > 1e-6 { x * y / r } else { 0.0 };
        [0, 1, 2].map(|i| {
            r * self.c[i] + x * self.m[i] + y * self.dc[i] + twist * self.dm[i] + s * self.tip[i]
        })
    }
}
