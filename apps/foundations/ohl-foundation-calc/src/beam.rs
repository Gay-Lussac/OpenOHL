// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A pole that bends in the ground: a beam on horizontal springs (Winkler,
//! Hetényi 1946), pushed and turned at its head, with the push down on it
//! that bends it further as it moves aside:
//!
//! \\( (EI\,u'')'' + N u'' + k(z)\,u = 0 \\)
//!
//! `z` goes down from the head, `u` is the shift, `k` the springs' stiffness
//! per metre of depth. Bending stiffness and springs change in a straight
//! line over a [`Stretch`] and may jump between two.
//!
//! Finite elements of cubic shape, banded, a few microseconds per solve.
//! The forces come from the elements' equilibrium, not from the curvature,
//! so they balance the loads whatever the mesh.
//!
//! **Ground that yields** ([`Beam::solve_yielding`]): each spring pushes
//! back with \\( k u \\), at most with the limit of its [`Stretch`], against
//! the way the pole has moved there in both directions together. Solved
//! again and again with every yielded spring as soft as its last shift
//! asks (the secant), until the forces of the springs no longer change.
//! What comes out balances the loads, and near what the ground can hold it
//! takes many rounds but goes astray nowhere: the pole's own bending keeps
//! every step definite.
//!
//! **Signs**: the force, the shift and the shear are positive to one side;
//! the moment and the lean are positive where they tip the head to that
//! side.

use crate::root;

/// The fewest elements over the length.
const FEWEST: f64 = 10.0;
/// The same where the ground yields: the depth it ends at falls inside an
/// element.
const FEWEST_YIELDING: f64 = 60.0;
/// Elements over the length on which springs and beam share the work,
/// (EI/k)^¼.
pub(crate) const PER_LENGTH: f64 = 8.0;
/// The most elements of a stretch.
const MOST: f64 = 4000.0;
/// What of the loads may be left at the toe, where nothing holds the pole.
const LEFT: f64 = 1e-5;
/// Rounds until the yielding springs have settled, at most.
const ROUNDS: usize = 3000;
/// The change of the springs' forces in a round, over the loads, at which
/// they have settled.
const SETTLED: f64 = 1e-6;
/// Gauss points on 0 to 1 and their weights: exact to the seventh power, the
/// springs times two shapes.
pub(crate) const GAUSS: [(f64, f64); 4] = [
    (0.069_431_844_202_973_71, 0.173_927_422_568_726_93),
    (0.330_009_478_207_571_9, 0.326_072_577_431_273_1),
    (0.669_990_521_792_428_1, 0.326_072_577_431_273_1),
    (0.930_568_155_797_026_3, 0.173_927_422_568_726_93),
];

/// A part of the pole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// Its top, m below the head.
    pub from: f64,
    /// Its underside.
    pub to: f64,
    /// The bending stiffness at its top and at its underside, N·m².
    pub bending: [f64; 2],
    /// The springs' stiffness per metre of depth there, N/m² (0: no ground
    /// counted on).
    pub springs: [f64; 2],
    /// The most the ground pushes back with per metre of depth there, N/m;
    /// none: not known, it never yields.
    pub limits: Option<[f64; 2]>,
}

impl Stretch {
    fn at(&self, v: [f64; 2], z: f64) -> f64 {
        v[0] + (z - self.from) / (self.to - self.from) * (v[1] - v[0])
    }
}

/// Why there is no answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stop {
    /// Ground and pole do not hold the push down, however small the rest.
    Buckles,
    /// This share of the loads is left at the toe by the arithmetic.
    Rough(f64),
    /// The ground cannot carry the loads: the limits of the springs hold
    /// this many times the loads, force and moment acting the same way.
    GivesWay(f64),
    /// The rounds ended while the ground still softened, though its limits
    /// hold more than the loads.
    NotSettled,
}

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Buckles => {
                f.write_str("the ground and the pole do not hold the push down: the pole buckles")
            }
            Self::Rough(left) => write!(
                f,
                "the pole is too stiff or too soft against the ground to be calculated (a share \
                 of {left:.1e} of the loads is left at its toe)"
            ),
            Self::GivesWay(times) if *times < 1.0 => write!(
                f,
                "the ground cannot carry this load: giving way over the whole depth it holds \
                 {times:.2} times the load"
            ),
            Self::NotSettled => f.write_str(
                "the calculation did not settle within its rounds, the ground softening to the \
                 end: taken as not held, on the safe side",
            ),
            Self::GivesWay(_) => f.write_str(
                "no equilibrium found: the ground gives way under this load and the pole tips",
            ),
        }
    }
}

/// The pole.
#[derive(Debug, Clone, PartialEq)]
pub struct Beam {
    /// From the head down, each beginning where the one before ends.
    pub stretches: Vec<Stretch>,
    /// The push down, N, the same all the way to the toe.
    pub down: f64,
}

/// What pushes at the head: the horizontal force, N, and the moment, N·m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Head {
    /// The horizontal force, N.
    pub force: f64,
    /// The moment, N·m.
    pub moment: f64,
}

/// The pole at a depth.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct At {
    /// Shift, m.
    pub shift: f64,
    /// Lean (its tangent, small).
    pub lean: f64,
    /// Bending moment, N·m.
    pub moment: f64,
    /// Horizontal force carried in it, N.
    pub shear: f64,
}

/// The stiffness at the head: the force and the moment there are this
/// matrix times the shift and the lean.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize)]
pub struct HeadStiffness {
    /// Force per shift without lean, N/m.
    pub force_per_shift: f64,
    /// Force per lean without shift, N, and the same moment per shift
    /// without lean, N·m/m. Below 0: a pole kept upright while it shifts
    /// pushes back with a moment.
    pub force_per_lean: f64,
    /// Moment per lean without shift, N·m.
    pub moment_per_lean: f64,
}

impl HeadStiffness {
    /// From the shifts and the leans for a force of 1 N and for a moment of
    /// 1 N·m.
    fn from_unit(shift: [f64; 2], lean: [f64; 2]) -> Self {
        // The inverse of [shift, lean] per [force, moment].
        let det = shift[0] * lean[1] - lean[0] * shift[1];
        Self {
            force_per_shift: lean[1] / det,
            force_per_lean: -shift[1] / det,
            moment_per_lean: shift[0] / det,
        }
    }

    /// Shift and lean, each for a force of 1 N and for a moment of 1 N·m.
    fn inverse(&self) -> [[f64; 2]; 2] {
        let [a, b, c] = [
            self.force_per_shift,
            self.force_per_lean,
            self.moment_per_lean,
        ];
        let det = a * c - b * b;
        [[c / det, -b / det], [-b / det, a / det]]
    }

    /// The same for a head that turns freely: no moment there.
    pub fn hinged(self) -> Self {
        let free = self.force_per_lean * self.force_per_lean / self.moment_per_lean;
        Self {
            force_per_shift: self.force_per_shift - free,
            ..Self::default()
        }
    }

    /// The force and the moment at the head that go with a shift and a lean.
    pub fn pushed(&self, [shift, lean]: [f64; 2]) -> Head {
        Head {
            force: self.force_per_shift * shift + self.force_per_lean * lean,
            moment: self.force_per_lean * shift + self.moment_per_lean * lean,
        }
    }
}

/// The pole solved for a force of 1 N and a moment of 1 N·m at its head
/// (in ground that has yielded: with its springs as the loads left them).
#[derive(Debug, Clone, PartialEq)]
pub struct Solved {
    /// The depths of the nodes, m.
    pub nodes: Vec<f64>,
    unit: [Vec<At>; 2],
    /// Per element the springs at its ends, as soft as they are left, and
    /// the push down through it.
    springs: Vec<[f64; 2]>,
    down: Vec<f64>,
}

pub(crate) type M4 = [[f64; 4]; 4];
/// Per node shift and slope for a force of 1 N and for a moment of 1 N·m at
/// the head, and each element's stiffness.
type Answer = (Vec<[f64; 2]>, Vec<M4>);

/// The shapes of an element of length `h`, for the shift and its slope
/// (du/dz) at its top and underside, at `s` from 0 to 1.
pub(crate) fn shapes(h: f64, s: f64) -> [f64; 4] {
    let (s2, s3) = (s * s, s * s * s);
    [
        1.0 - 3.0 * s2 + 2.0 * s3,
        h * (s - 2.0 * s2 + s3),
        3.0 * s2 - 2.0 * s3,
        h * (s3 - s2),
    ]
}

/// An element of the pole.
#[derive(Debug, Clone)]
struct Part {
    /// Its length, m.
    h: f64,
    /// The bending stiffness at its ends, N·m².
    bending: [f64; 2],
    /// The part of the push down that still goes through it.
    share: f64,
    /// The stiffness of the pole itself with the push down.
    pole: M4,
    /// The springs at its ends, N/m², and their limits, N/m.
    springs: [f64; 2],
    limits: Option<[f64; 2]>,
    /// What is left of the springs' stiffness at the Gauss points.
    left: [f64; 4],
}

impl Part {
    fn stiffness(&self) -> M4 {
        let mut k = self.pole;
        for ((s, w), left) in GAUSS.into_iter().zip(self.left) {
            let n = shapes(self.h, s);
            let ground = self.springs[0] + s * (self.springs[1] - self.springs[0]);
            for i in 0..4 {
                for j in 0..4 {
                    k[i][j] += w * self.h * ground * left * n[i] * n[j];
                }
            }
        }
        k
    }
}

/// What is left of a spring at `s` from 0 to 1 between two ends when the
/// pole has moved by `shift` there.
fn left_at(springs: [f64; 2], limits: Option<[f64; 2]>, s: f64, shift: f64) -> f64 {
    let of = |v: [f64; 2]| v[0] + s * (v[1] - v[0]);
    let push = of(springs) * shift;
    match limits.map(of) {
        Some(most) if push > most => most / push,
        _ => 1.0,
    }
}

/// The pole's own stiffness with the push down, over an element.
pub(crate) fn element(h: f64, bending: [f64; 2], down: f64) -> M4 {
    let mut k = [[0.0; 4]; 4];
    for (s, w) in GAUSS {
        let s2 = s * s;
        let d = [
            (6.0 * s2 - 6.0 * s) / h,
            1.0 - 4.0 * s + 3.0 * s2,
            (6.0 * s - 6.0 * s2) / h,
            3.0 * s2 - 2.0 * s,
        ];
        let c = [
            (12.0 * s - 6.0) / (h * h),
            (6.0 * s - 4.0) / h,
            (6.0 - 12.0 * s) / (h * h),
            (6.0 * s - 2.0) / h,
        ];
        let ei = bending[0] + s * (bending[1] - bending[0]);
        for i in 0..4 {
            for j in 0..4 {
                k[i][j] += w * h * (ei * c[i] * c[j] - down * d[i] * d[j]);
            }
        }
    }
    k
}

/// Solves K x = f for a symmetric matrix of half band width 3 (`k[i][j]` is
/// the entry of row i, column i − 3 + j) and `N` right sides, by Cholesky's
/// method; none: it is not positive definite, the pole does not stand.
pub(crate) fn solve_band<const N: usize>(
    mut k: Vec<[f64; 4]>,
    mut f: Vec<[f64; N]>,
) -> Option<Vec<[f64; N]>> {
    let n = k.len();
    for i in 0..n {
        for j in i.saturating_sub(3)..=i {
            let mut sum = k[i][3 + j - i];
            for m in i.saturating_sub(3)..j {
                sum -= k[i][3 + m - i] * k[j][3 + m - j];
            }
            k[i][3 + j - i] = if j < i {
                sum / k[j][3]
            } else if sum > 0.0 {
                sum.sqrt()
            } else {
                return None;
            };
        }
        let mut x = f[i];
        for m in i.saturating_sub(3)..i {
            x = std::array::from_fn(|c| x[c] - k[i][3 + m - i] * f[m][c]);
        }
        f[i] = x.map(|v| v / k[i][3]);
    }
    for i in (0..n).rev() {
        let mut x = f[i];
        for m in i + 1..n.min(i + 4) {
            x = std::array::from_fn(|c| x[c] - k[m][3 + i - m] * f[m][c]);
        }
        f[i] = x.map(|v| v / k[i][3]);
    }
    Some(f)
}

/// The cubic through two ends' values and slopes, at `s` from 0 to 1.
fn cubic(h: f64, s: f64, [a, da]: [f64; 2], [b, db]: [f64; 2]) -> f64 {
    let (s2, s3) = (s * s, s * s * s);
    a * (1.0 - 3.0 * s2 + 2.0 * s3)
        + h * da * (s - 2.0 * s2 + s3)
        + b * (3.0 * s2 - 2.0 * s3)
        + h * db * (s3 - s2)
}

/// Nodes and elements, and what they answer.
#[derive(Debug, Clone)]
struct Mesh {
    nodes: Vec<f64>,
    parts: Vec<Part>,
}

impl Mesh {
    fn new(beam: &Beam) -> Self {
        let length = beam.length();
        let (mut nodes, mut parts) = (vec![0.0], Vec::new());
        for s in &beam.stretches {
            let long = s.to - s.from;
            if long <= 0.0 {
                continue;
            }
            let fewest = if s.limits.is_some() {
                FEWEST_YIELDING
            } else {
                FEWEST
            };
            let shared =
                (s.bending[0].min(s.bending[1]) / s.springs[0].max(s.springs[1])).powf(0.25);
            let n = (long / length * fewest)
                .max(long / shared * PER_LENGTH)
                .ceil()
                .clamp(1.0, MOST);
            let h = long / n;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for e in 0..n as u32 {
                let ends = [f64::from(e) / n, f64::from(e + 1) / n];
                let of = |v: [f64; 2]| ends.map(|x| v[0] + x * (v[1] - v[0]));
                parts.push(Part {
                    h,
                    bending: of(s.bending),
                    share: 1.0,
                    pole: element(h, of(s.bending), beam.down),
                    springs: of(s.springs),
                    limits: s.limits.map(of),
                    left: [1.0; 4],
                });
                nodes.push(s.from + ends[1] * long);
            }
        }
        Self { nodes, parts }
    }

    /// The shifts and slopes for a force of 1 and a moment of 1 at the
    /// head, and the elements' stiffnesses.
    fn answer(&self) -> Result<Answer, Stop> {
        let parts: Vec<M4> = self.parts.iter().map(Part::stiffness).collect();
        let mut k = vec![[0.0; 4]; 2 * self.nodes.len()];
        for (e, part) in parts.iter().enumerate() {
            for i in 0..4 {
                for j in 0..=i {
                    k[2 * e + i][3 + j - i] += part[i][j];
                }
            }
        }
        let mut f = vec![[0.0; 2]; 2 * self.nodes.len()];
        // (The slope du/dz is the lean the other way round.)
        (f[0][0], f[1][1]) = (1.0, -1.0);
        Ok((solve_band(k, f).ok_or(Stop::Buckles)?, parts))
    }

    /// The same with the head held in shift and slope while the rest is
    /// solved: also where the pole stands only because something holds its
    /// head. With it the stiffness at the head.
    fn answer_held(&self) -> Result<(Answer, HeadStiffness), Stop> {
        let parts: Vec<M4> = self.parts.iter().map(Part::stiffness).collect();
        let n = 2 * self.nodes.len();
        let mut k = vec![[0.0; 4]; n - 2];
        let mut f = vec![[0.0; 2]; n - 2];
        for (e, part) in parts.iter().enumerate() {
            for i in 0..4 {
                for j in 0..=i {
                    // (Below the head's two.)
                    if 2 * e + j >= 2 {
                        k[2 * e + i - 2][3 + j - i] += part[i][j];
                    }
                }
            }
        }
        for (i, f) in f.iter_mut().take(2).enumerate() {
            *f = [0, 1].map(|j| -parts[0][i + 2][j]);
        }
        let mut q = vec![[1.0, 0.0], [0.0, 1.0]];
        q.extend(solve_band(k, f).ok_or(Stop::Buckles)?);
        // The force and the moment (the other way round) per shift and slope.
        let head =
            [0, 1].map(|i| [0, 1].map(|c| (0..4).map(|j| parts[0][i][j] * q[j][c]).sum::<f64>()));
        let stiffness = HeadStiffness {
            force_per_shift: head[0][0],
            force_per_lean: -0.5 * (head[0][1] + head[1][0]),
            moment_per_lean: head[1][1],
        };
        // Per force and moment, as `answer` gives them.
        let [shift, lean] = stiffness.inverse();
        for q in &mut q {
            *q = [0, 1].map(|c| q[0] * shift[c] - q[1] * lean[c]);
        }
        Ok(((q, parts), stiffness))
    }

    /// The pole from its shifts and slopes `q`: forces from the elements'
    /// equilibrium. `heads`: the loads the springs have yielded under.
    fn solved(
        self,
        q: &[[f64; 2]],
        k: &[M4],
        beam: &Beam,
        heads: Option<[Head; 2]>,
    ) -> Result<Solved, Stop> {
        let mut unit = [Vec::new(), Vec::new()];
        for (c, unit) in unit.iter_mut().enumerate() {
            let mut below = [0.0; 2];
            for n in 0..self.nodes.len() {
                let forces = |e: usize, i: usize| -> f64 {
                    (0..4).map(|j| k[e][i][j] * q[2 * e + j][c]).sum()
                };
                // What the element below the node is pushed with; at the
                // toe what the one above is left with.
                let [shear, moment] = if n < k.len() {
                    [forces(n, 0), -forces(n, 1)]
                } else {
                    below = [-forces(n - 1, 2), forces(n - 1, 3)];
                    [0.0; 2]
                };
                unit.push(At {
                    shift: q[2 * n][c],
                    lean: -q[2 * n + 1][c],
                    moment,
                    shear,
                });
            }
            // Against 1 N, or the pair of forces 1 N·m is over the length.
            let length = beam.length();
            let force = [1.0, 1.0 / length][c];
            let left = below[0].abs().max(below[1].abs() / length) / force;
            if left.is_nan() || left > LEFT {
                return Err(Stop::Rough(left));
            }
        }
        let springs = (self.parts.iter().enumerate())
            .map(|(e, p)| {
                [0, 1].map(|end| {
                    let moved = heads.map_or(0.0, |heads| moved(heads, q[2 * (e + end)]));
                    #[allow(clippy::cast_precision_loss)]
                    let s = end as f64;
                    p.springs[end] * left_at(p.springs, p.limits, s, moved)
                })
            })
            .collect();
        Ok(Solved {
            nodes: self.nodes,
            unit,
            springs,
            down: self.parts.iter().map(|p| p.share * beam.down).collect(),
        })
    }
}

impl Mesh {
    /// Softens the springs as far as the pole of `q` moves under `heads`;
    /// the change of what they push back with, N.
    fn soften(&mut self, q: &[[f64; 2]], heads: [Head; 2]) -> f64 {
        let mut change = 0.0;
        for (e, p) in self.parts.iter_mut().enumerate() {
            for (left, (s, w)) in p.left.iter_mut().zip(GAUSS) {
                let n = shapes(p.h, s);
                let one = [0, 1].map(|c| (0..4).map(|i| n[i] * q[2 * e + i][c]).sum());
                let shift = moved(heads, one);
                let now = left_at(p.springs, p.limits, s, shift);
                let spring = p.springs[0] + s * (p.springs[1] - p.springs[0]);
                change += w * p.h * spring * shift * (now - *left).abs();
                *left = now;
            }
        }
        change
    }
}

/// How far a point goes under the loads in two directions, from its shifts
/// for a force of 1 and a moment of 1.
fn moved(heads: [Head; 2], one: [f64; 2]) -> f64 {
    let [x, y] = heads.map(|h| h.force * one[0] + h.moment * one[1]);
    x.hypot(y)
}

/// A pole whose head something else holds too (a pad on several), its
/// springs softened round by round as far as its loads ask:
/// [`Self::answer`], then the loads from its stiffness and what it is fixed
/// to, then [`Self::soften`], until that changes nothing more.
#[derive(Debug, Clone)]
pub struct Yielding {
    beam: Beam,
    mesh: Mesh,
    q: Vec<[f64; 2]>,
    k: Vec<M4>,
}

impl Yielding {
    /// The pole, nothing yielded yet. Its push down falls evenly to nothing
    /// from `held_from` m below the head to the toe, where the ground takes it
    /// off the sides (at the toe: it is whole all the way).
    pub fn new(beam: &Beam, held_from: f64) -> Self {
        let mut mesh = Mesh::new(beam);
        let fades = beam.length() - held_from;
        let ends = mesh.nodes.windows(2);
        for (p, end) in mesh.parts.iter_mut().zip(ends) {
            if fades > 0.0 {
                let mid = 0.5 * (end[0] + end[1]);
                p.share = ((beam.length() - mid) / fades).min(1.0);
                p.pole = element(p.h, p.bending, p.share * beam.down);
            }
        }
        Self {
            mesh,
            beam: beam.clone(),
            q: Vec::new(),
            k: Vec::new(),
        }
    }

    /// Its length, m.
    pub fn length(&self) -> f64 {
        self.beam.length()
    }

    /// Another push down on it, N.
    pub fn pushed_down(&mut self, down: f64) {
        if down.to_bits() != self.beam.down.to_bits() {
            self.beam.down = down;
            for p in &mut self.mesh.parts {
                p.pole = element(p.h, p.bending, p.share * down);
            }
        }
    }

    /// The stiffness at its head with the springs as they are. It can push
    /// the head on (below 0) where the pole stands only because its head is
    /// held; an error: it does not stand even so.
    pub fn answer(&mut self) -> Result<HeadStiffness, Stop> {
        let head;
        ((self.q, self.k), head) = self.mesh.answer_held()?;
        Ok(head)
    }

    /// Softens the springs as far as `heads` move the pole of the last
    /// [`Self::answer`]; the change of what they push back with, N.
    pub fn soften(&mut self, heads: [Head; 2]) -> f64 {
        self.mesh.soften(&self.q, heads)
    }

    /// The pole of the last [`Self::answer`], its springs yielded under
    /// `heads`.
    pub fn solved(self, heads: [Head; 2]) -> Result<Solved, Stop> {
        self.mesh.solved(&self.q, &self.k, &self.beam, Some(heads))
    }
}

impl Beam {
    pub(crate) fn length(&self) -> f64 {
        self.stretches.last().map_or(0.0, |s| s.to)
    }

    /// The same in ground of which only this share is left.
    pub fn weakened(&self, left: f64) -> Self {
        let mut out = self.clone();
        for s in &mut out.stretches {
            s.springs = s.springs.map(|v| v * left);
            s.limits = s.limits.map(|l| l.map(|v| v * left));
        }
        out
    }

    /// The springs' stiffness at `z` m below the head, N/m², and the most
    /// the ground pushes back with there, N/m (on a boundary: of the upper
    /// stretch).
    pub fn ground_at(&self, z: f64) -> (f64, Option<f64>) {
        (self.stretches.iter().find(|s| z <= s.to))
            .or(self.stretches.last())
            .map_or((0.0, None), |s| {
                (s.at(s.springs, z), s.limits.map(|l| s.at(l, z)))
            })
    }

    /// The pole under its push down in ground that never yields, for any
    /// force and moment at its head; the error says why there is no answer.
    pub fn solve(&self) -> Result<Solved, Stop> {
        let mesh = Mesh::new(self);
        let (q, k) = mesh.answer()?;
        mesh.solved(&q, &k, self, None)
    }

    /// The pole under its push down and `heads`, the loads in two
    /// directions square to each other, in ground that yields. What comes
    /// out holds for these loads only: its springs are as soft as they left
    /// them.
    pub fn solve_yielding(&self, heads: [Head; 2]) -> Result<Solved, Stop> {
        let length = self.length();
        let size = |h: Head| h.force.abs() + h.moment.abs() / length;
        let loads = size(heads[0]).hypot(size(heads[1]));
        let [force, moment] = [|h: Head| h.force, |h: Head| h.moment].map(|f| heads.map(f));
        // Acting the same way, more than the ground holds: at once.
        let whole = Head {
            force: force[0].hypot(force[1]),
            moment: moment[0].hypot(moment[1]),
        };
        let along = force[0] * moment[0] + force[1] * moment[1];
        let holds = self.holds(whole);
        if along >= (1.0 - 1e-9) * whole.force * whole.moment && holds <= 1.0 {
            return Err(Stop::GivesWay(holds));
        }
        let mut mesh = Mesh::new(self);
        let mut tips = holds <= 1.0;
        for _ in 0..ROUNDS {
            let (q, k) = match mesh.answer() {
                Ok(a) => a,
                // Definite with whole springs, no longer with yielded ones.
                Err(Stop::Buckles) if mesh.parts.iter().any(|p| p.left != [1.0; 4]) => {
                    tips = true;
                    break;
                }
                Err(e) => return Err(e),
            };
            if mesh.soften(&q, heads) <= SETTLED * loads {
                return mesh.solved(&q, &k, self, Some(heads));
            }
        }
        Err(if tips {
            Stop::GivesWay(holds)
        } else {
            Stop::NotSettled
        })
    }

    /// How many times the loads the ground holds when it gives way over the
    /// whole depth, one way above a point and the other way below it: the
    /// end of a pole that neither bends nor breaks, without the push down.
    /// `head`: both acting the same way, not below 0. Infinite without load
    /// or where a limit is not known.
    pub fn holds(&self, head: Head) -> f64 {
        self.gives_way(head).map_or(f64::INFINITY, |(k, _)| k)
    }

    /// The same, and the depth below the head it turns about then; none where
    /// [`Self::holds`] is infinite.
    pub(crate) fn gives_way(&self, head: Head) -> Option<(f64, f64)> {
        let length = self.length();
        let known = (self.stretches.iter()).all(|s| s.limits.is_some() || s.springs == [0.0; 2]);
        let size = head.force * length + head.moment;
        if !known || size == 0.0 {
            return None;
        }
        let taken = |z: f64| self.limits_down_to(z);
        let all = taken(length);
        // What they hold at the head when it turns about z: force, moment.
        let at = |z: f64| {
            let above = taken(z);
            [2.0 * above[0] - all[0], all[1] - 2.0 * above[1]]
        };
        let z = root::between(0.0, length, |z| {
            let [force, moment] = at(z);
            head.moment * force - head.force * moment
        });
        let [force, moment] = at(z);
        Some(((force * length + moment) / size, z))
    }

    /// The limits added up from the head to `z`, N, and their moment about it.
    pub(crate) fn limits_down_to(&self, z: f64) -> [f64; 2] {
        let mut sum = [0.0; 2];
        for s in &self.stretches {
            let (Some(l), to) = (s.limits, s.to.min(z)) else {
                continue;
            };
            let long = to - s.from;
            if long > 0.0 {
                let (a, b) = (l[0], s.at(l, to));
                sum[0] += 0.5 * (a + b) * long;
                sum[1] += 0.5 * (a + b) * long * s.from + (a + 2.0 * b) * long * long / 6.0;
            }
        }
        sum
    }
}

impl Solved {
    /// Its length, m.
    pub fn length(&self) -> f64 {
        self.nodes.last().copied().unwrap_or(0.0)
    }

    /// The pole at `z` m below its head under `head`.
    pub fn at(&self, z: f64, head: Head) -> At {
        let last = self.springs.len() - 1;
        let e = self.nodes[1..].partition_point(|n| *n < z).min(last);
        let (top, h) = (self.nodes[e], self.nodes[e + 1] - self.nodes[e]);
        let s = ((z - top) / h).clamp(0.0, 1.0);
        let sum = |n: usize| {
            let [a, b] = [&self.unit[0][n], &self.unit[1][n]];
            let of = |f: fn(&At) -> f64| f(a) * head.force + f(b) * head.moment;
            At {
                shift: of(|v| v.shift),
                lean: of(|v| v.lean),
                moment: of(|v| v.moment),
                shear: of(|v| v.shear),
            }
        };
        let (a, b) = (sum(e), sum(e + 1));
        let between = |f: fn(&At) -> f64, da: f64, db: f64| cubic(h, s, [f(&a), da], [f(&b), db]);
        let ground = self.springs[e];
        At {
            shift: between(|v| v.shift, -a.lean, -b.lean),
            // (The slope of the shift's cubic.)
            lean: {
                let rise = (b.shift - a.shift) / h;
                -(6.0 * rise * (s - s * s)
                    - a.lean * (1.0 - 4.0 * s + 3.0 * s * s)
                    - b.lean * (3.0 * s * s - 2.0 * s))
            },
            // (V = M' − N·lean and V' = −k u, the equilibrium of a slice.)
            moment: between(
                |v| v.moment,
                a.shear + self.down[e] * a.lean,
                b.shear + self.down[e] * b.lean,
            ),
            shear: between(|v| v.shear, -ground[0] * a.shift, -ground[1] * b.shift),
        }
    }

    /// The depth and the value where `of` is largest.
    pub fn largest(&self, of: impl Fn(f64) -> f64) -> (f64, f64) {
        let mut best = (0.0, of(0.0));
        let mut step = 0.0;
        for w in self.nodes.windows(2) {
            for part in [0.5, 1.0] {
                let z = w[0] + part * (w[1] - w[0]);
                let v = of(z);
                if v > best.1 {
                    (best, step) = ((z, v), w[1] - w[0]);
                }
            }
        }
        // Between its neighbours, by thirds.
        let (mut a, mut b) = ((best.0 - step).max(0.0), (best.0 + step).min(self.length()));
        for _ in 0..60 {
            let (c, d) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if of(c) > of(d) { b = d } else { a = c }
        }
        let z = 0.5 * (a + b);
        let v = of(z);
        if v > best.1 { (z, v) } else { best }
    }

    /// The stiffness at the head, with the push down on it.
    pub fn stiffness(&self) -> HeadStiffness {
        let (h, m) = (&self.unit[0][0], &self.unit[1][0]);
        HeadStiffness::from_unit([h.shift, m.shift], [h.lean, m.lean])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::springs::{Body, Load, Side};

    fn near(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
    }

    /// One stretch: E·I, the springs at its top and underside.
    fn even(length: f64, ei: f64, springs: [f64; 2], down: f64) -> Beam {
        Beam {
            stretches: vec![Stretch {
                from: 0.0,
                to: length,
                bending: [ei; 2],
                springs,
                limits: None,
            }],
            down,
        }
    }

    const FORCE: Head = Head {
        force: 100e3,
        moment: 0.0,
    };
    const MOMENT: Head = Head {
        force: 0.0,
        moment: 100e3,
    };

    /// Coefficients of a pole with E·I = 1 on springs k = z (a force of 1,
    /// then a moment of 1): shift and lean of either, the largest moment
    /// of the force and its depth. By power series with 80 digits, apart
    /// from this program.
    const GROWING: [(f64, [f64; 6]); 5] = [
        (2.0, [4.73740, 3.41819, 3.41819, 3.21321, 0.51206, 0.83476]),
        (3.0, [2.72661, 1.75752, 1.75752, 1.81845, 0.70354, 1.17631]),
        (4.0, [2.44060, 1.62100, 1.62100, 1.75058, 0.76778, 1.31778]),
        (5.0, [2.43148, 1.62142, 1.62142, 1.74882, 0.77139, 1.32783]),
        (10.0, [2.42918, 1.61940, 1.61940, 1.74677, 0.77176, 1.32838]),
    ];

    #[test]
    fn springs_growing_with_the_depth_exactly() {
        for (z, want) in GROWING {
            let s = even(z, 1.0, [0.0, z], 0.0).solve().unwrap();
            let one = |force, moment| Head { force, moment };
            let (h, m) = (s.at(0.0, one(1.0, 0.0)), s.at(0.0, one(0.0, 1.0)));
            let (depth, most) = s.largest(|z| s.at(z, one(1.0, 0.0)).moment);
            let got = [h.shift, h.lean, m.shift, m.lean, most, depth];
            for (k, (a, b)) in got.iter().zip(want).enumerate() {
                near(*a, b, if k == 5 { 2e-3 } else { 1e-4 });
            }
        }
    }

    #[test]
    fn a_long_pole_exactly_with_the_push_down() {
        // y = e^(−αz)(A cos βz + B sin βz), put into the equation: α² + β²
        // = √(k/EI), β² − α² = N/(2 EI); at the head M = EI y'' and H =
        // EI y''' + N y'.
        let (ei, k, h) = (5e7_f64, 2e7_f64, 100e3);
        for n in [0.0, 5e6, 2e7] {
            let (sum, half) = ((k / ei).sqrt(), n / (2.0 * ei));
            let (a, b) = (((sum - half) / 2.0).sqrt(), ((sum + half) / 2.0).sqrt());
            let sin = (a * a - b * b) / (2.0 * a * b);
            let slope = -a + b * sin;
            let third = -a.powi(3) + 3.0 * a * b * b + sin * (3.0 * a * a * b - b.powi(3));
            let shift = h / (ei * third + n * slope);
            let s = even(40.0, ei, [k; 2], n).solve().unwrap();
            let at = s.at(0.0, FORCE);
            near(at.shift, shift, 1e-5);
            near(at.lean, -slope * shift, 1e-5);
        }
        // Without it 2Hβ/k and 2Hβ²/k; the push down shifts it more.
        let of = |n| {
            even(40.0, ei, [k; 2], n)
                .solve()
                .unwrap()
                .at(0.0, FORCE)
                .shift
        };
        near(of(0.0), 5.623_413e-3, 1e-6);
        assert!(of(5e6) > 1.02 * of(0.0));
        // More than 2 √(k EI): it buckles.
        let e = even(40.0, ei, [k; 2], 2.1 * (k * ei).sqrt()).solve();
        assert_eq!(e.unwrap_err(), Stop::Buckles);
        // A head held by a pad: beyond √(k EI), where the free one gives way,
        // it still stands, up to 2 √(k EI).
        let of = |n: f64| {
            let beam = even(40.0, ei, [k; 2], n * (k * ei).sqrt());
            Yielding::new(&beam, 30.0).answer()
        };
        assert_eq!(
            even(40.0, ei, [k; 2], 1.05 * (k * ei).sqrt())
                .solve()
                .unwrap_err(),
            Stop::Buckles
        );
        assert!(of(0.95).unwrap().hinged().force_per_shift > 0.0);
        assert!(of(1.05).unwrap().hinged().force_per_shift < 0.0);
        assert!(of(1.95).is_ok() && of(2.1).is_err());
        // A push whole to the toe turns that aside first.
        let whole = even(40.0, ei, [k; 2], 1.05 * (k * ei).sqrt());
        assert!(Yielding::new(&whole, 40.0).answer().is_err());
        // The same stiffness as from the free one.
        let (held, free) = (
            of(0.5).unwrap(),
            even(40.0, ei, [k; 2], 0.5 * (k * ei).sqrt()),
        );
        let free = free.solve().unwrap().stiffness();
        near(held.force_per_shift, free.force_per_shift, 1e-6);
        near(held.force_per_lean, free.force_per_lean, 1e-6);
        near(held.moment_per_lean, free.moment_per_lean, 1e-6);
    }

    #[test]
    fn a_stiff_pole_is_the_rigid_body_on_the_same_springs() {
        let (width, depth) = (0.5, 2.5);
        let side = |from, to, constant, growth| Side {
            from,
            to,
            constant,
            growth,
        };
        for sides in [
            vec![side(0.0, depth, 0.0, 24e6)],
            vec![side(0.0, depth, 40e6, 0.0)],
            vec![side(0.0, 1.0, 20e6, 0.0), side(1.0, depth, 0.0, 35e6)],
        ] {
            let stretches = |ei: f64| {
                (sides.iter())
                    .map(|s| Stretch {
                        from: s.from,
                        to: s.to,
                        bending: [ei; 2],
                        springs: [s.from, s.to].map(|z| s.modulus(z) * width),
                        limits: None,
                    })
                    .collect()
            };
            let body = Body {
                depth,
                push_width: [width; 2],
                sides: sides.clone(),
                base: Vec::new(),
                base_modulus: 0.0,
            };
            let (force, moment) = (10e3, 80e3);
            let rigid = body
                .solve(&Load {
                    force: [force, 0.0],
                    down: 0.0,
                    moment: [0.0, moment + force * depth],
                })
                .unwrap();
            let head = Head { force, moment };
            let off = |ei: f64| {
                let s = Beam {
                    stretches: stretches(ei),
                    down: 0.0,
                };
                let s = s.solve().unwrap();
                near(s.at(0.0, head).shift, rigid.shift(0.0)[0], 1e8 / ei);
                s.at(0.0, head).lean / rigid.rotation() - 1.0
            };
            // Nearer the stiffer it is, always from the soft side.
            let (soft, stiff) = (off(1e9), off(1e11));
            assert!(soft > 0.0 && stiff > 0.0 && stiff < 1e-3, "{soft} {stiff}");
            near(soft / stiff, 100.0, 0.01);
        }
    }

    #[test]
    fn a_stretch_without_ground_and_a_narrowing_pole_by_hand() {
        // 1.5 m free, E·I from 40 to 60 MN·m², on a long pole in ground.
        let (free, k, ei) = (1.5, 2e7_f64, 5e7);
        let s = Beam {
            stretches: vec![
                Stretch {
                    from: 0.0,
                    to: free,
                    bending: [4e7, 6e7],
                    springs: [0.0; 2],
                    limits: None,
                },
                Stretch {
                    from: free,
                    to: 40.0,
                    bending: [ei; 2],
                    springs: [k; 2],
                    limits: None,
                },
            ],
            down: 0.0,
        };
        let s = s.solve().unwrap();
        let (h, m) = (30e3, 50e3);
        let b = (k / (4.0 * ei)).powf(0.25);
        let below = m + h * free;
        let lean = 2.0 * h * b * b / k + 4.0 * below * b.powi(3) / k;
        // ∫ M/EI dz and ∫ M z/EI dz over the free part, M = m + h z.
        let (mut turn, mut arm, n) = (0.0, 0.0, 100_000);
        for i in 0..n {
            let z = (f64::from(i) + 0.5) / f64::from(n) * free;
            let c = (m + h * z) / (4e7 + 2e7 * z / free) * free / f64::from(n);
            turn += c;
            arm += c * z;
        }
        let shift = 2.0 * h * b / k + 2.0 * below * b * b / k + lean * free + arm;
        let head = Head {
            force: h,
            moment: m,
        };
        let at = s.at(0.0, head);
        near(at.lean, lean + turn, 1e-4);
        near(at.shift, shift, 1e-4);
        near(s.at(free, head).moment, below, 1e-9);
        near(s.at(free, head).shear, h, 1e-9);
    }

    /// The equation itself, on layers with a jump, a narrowing pole and a
    /// push down: the shear is what the ground has not yet taken, the
    /// moment the shear's sum and the push down's, and E·I times the
    /// curvature of the shift.
    #[test]
    fn layers_and_a_narrowing_pole_satisfy_the_equation() {
        let stretch = |from, to, bending, springs| Stretch {
            from,
            to,
            bending,
            springs,
            limits: None,
        };
        let parts = vec![
            stretch(0.0, 0.4, [9e6, 8e6], [0.0; 2]),
            stretch(0.4, 1.6, [8e6, 5e6], [2e6, 2e6]),
            stretch(1.6, 3.2, [3e6, 2e6], [20e6, 40e6]),
        ];
        let down = 400e3;
        let s = Beam {
            stretches: parts.clone(),
            down,
        };
        let s = s.solve().unwrap();
        let head = Head {
            force: 20e3,
            moment: 90e3,
        };
        let top = s.at(0.0, head);
        let (n, mut shear, mut moment) = (32_000, head.force, head.moment);
        let step = 3.2 / f64::from(n);
        for i in 0..n {
            let z = (f64::from(i) + 0.5) * step;
            let p = parts.iter().find(|p| z < p.to).unwrap();
            let x = (z - p.from) / (p.to - p.from);
            let of = |v: [f64; 2]| v[0] + x * (v[1] - v[0]);
            let at = s.at(z, head);
            let force = of(p.springs) * at.shift * step;
            (moment, shear) = (moment + (shear - force / 2.0) * step, shear - force);
            // (Not beside a jump, where the curvature jumps too.)
            let inside = (z - p.from).min(p.to - z) > 0.03;
            if i % 400 == 200 && inside {
                let whole = moment + down * (top.shift - s.at(z + step / 2.0, head).shift);
                let there = s.at(z + step / 2.0, head);
                near(there.shear, shear, 1e-3 * 20e3 / shear.abs());
                near(there.moment, whole, 1e-3 * 90e3 / whole.abs());
                let d = 0.02;
                let bend =
                    (s.at(z + d, head).shift - 2.0 * at.shift + s.at(z - d, head).shift) / (d * d);
                near(
                    of(p.bending) * bend,
                    at.moment,
                    0.02 * 90e3 / at.moment.abs(),
                );
                near(
                    (s.at(z - d, head).shift - s.at(z + d, head).shift) / (2.0 * d),
                    at.lean,
                    0.01,
                );
            }
        }
        // Nothing is left at the toe.
        assert!(
            shear.abs() < 1.0 && s.at(3.2, head).moment.abs() < 1.0,
            "{shear}"
        );
    }

    #[test]
    fn the_stiffness_at_the_head_gives_the_loads_back() {
        let s = even(3.0, 6e6, [0.0, 30e6], 100e3).solve().unwrap();
        let k = s.stiffness();
        for head in [FORCE, MOMENT] {
            let at = s.at(0.0, head);
            let force = k.force_per_shift * at.shift + k.force_per_lean * at.lean;
            let moment = k.force_per_lean * at.shift + k.moment_per_lean * at.lean;
            assert!((force - head.force).abs() < 1e-3, "{force}");
            assert!((moment - head.moment).abs() < 1e-3, "{moment}");
        }
        // A long pole on even springs: k/β, −k/(2β²), k/(2β³).
        let (ei, g) = (5e7, 2e7_f64);
        let b = (g / (4.0 * ei)).powf(0.25);
        let k = even(40.0, ei, [g; 2], 0.0).solve().unwrap().stiffness();
        near(k.force_per_shift, g / b, 1e-5);
        near(k.force_per_lean, -g / (2.0 * b * b), 1e-5);
        near(k.moment_per_lean, g / (2.0 * b.powi(3)), 1e-5);
    }

    /// `even` in ground that yields at `limits`.
    fn yields(mut b: Beam, limits: [f64; 2]) -> Beam {
        b.stretches[0].limits = Some(limits);
        b
    }

    const NOTHING: Head = Head {
        force: 0.0,
        moment: 0.0,
    };

    #[test]
    fn a_stiff_pole_turned_until_the_ends_yield_exactly() {
        // About its middle by θ: springs whole within c = p/(k θ) of it,
        // M = 2 (k θ c³/3 + p (h² − c²)/2), h half the length.
        let (k, p, h, lean): (f64, f64, f64, f64) = (2e7, 60e3, 1.5, 0.004);
        let c = p / (k * lean);
        assert!(c < h);
        let moment = 2.0 * (k * lean * c.powi(3) / 3.0 + p * (h * h - c * c) / 2.0);
        let b = yields(even(2.0 * h, 1e12, [k; 2], 0.0), [p; 2]);
        let head = Head { force: 0.0, moment };
        for heads in [
            [head, NOTHING],
            // The same split between two directions.
            [0.6, 0.8].map(|part| Head {
                force: 0.0,
                moment: part * moment,
            }),
        ] {
            let s = b.solve_yielding(heads).unwrap();
            let at = heads.map(|h| s.at(0.0, h));
            near(at[0].lean.hypot(at[1].lean), lean, 1e-3);
            near(at[0].shift.hypot(at[1].shift), lean * h, 1e-3);
        }
        // Giving way all over: p h²; and by a force and a moment that push
        // it aside without turning it: 2 p h.
        near(b.holds(head), p * h * h / moment, 1e-9);
        let more = Head {
            force: 0.0,
            moment: 1.001 * p * h * h,
        };
        let e = b.solve_yielding([more, NOTHING]).unwrap_err();
        assert!(matches!(e, Stop::GivesWay(t) if t < 1.0));
        assert!(e.to_string().contains("cannot carry this load"), "{e}");
        let aside = |force| Head {
            force,
            moment: -force * h,
        };
        let s = b.solve_yielding([aside(1.98 * p * h), NOTHING]).unwrap();
        near(s.at(h, aside(1.98 * p * h)).shift, 0.99 * p / k, 1e-3);
        assert!(b.solve_yielding([aside(2.02 * p * h), NOTHING]).is_err());
    }

    #[test]
    fn a_long_pole_with_its_top_in_yielded_ground_exactly() {
        // Down to a the ground pushes with p, below it is whole: a long pole
        // under what is left at a, whose shift there is p/k.
        let (ei, k, p, force): (f64, f64, f64, f64) = (5e7, 2e7, 60e3, 80e3);
        let b = (k / (4.0 * ei)).powf(0.25);
        let left = |a: f64| (force - p * a, force * a - p * a * a / 2.0);
        let shift = |a: f64| {
            let (h, m) = left(a);
            2.0 * h * b / k + 2.0 * m * b * b / k
        };
        let a = root::between(0.0, 2.0, |a| shift(a) - p / k);
        assert!(a > 0.5 && a < 1.9, "{a}");
        let (h, m) = left(a);
        let lean = 2.0 * h * b * b / k + 4.0 * m * b.powi(3) / k;
        let top_lean = lean + (force * a * a / 2.0 - p * a.powi(3) / 6.0) / ei;
        let top = p / k + lean * a + (force * a.powi(3) / 3.0 - p * a.powi(4) / 8.0) / ei;
        // Below a: M = e^(−bz) (m cos bz + (m + h/b) sin bz).
        let below = |z: f64| {
            let (sin, cos) = (b * z).sin_cos();
            (-b * z).exp() * (m * cos + (m + h / b) * sin)
        };
        let most = (0..4000)
            .map(|i| below(f64::from(i) * 1e-3))
            .fold(0.0, f64::max);
        let head = Head { force, moment: 0.0 };
        let pole = yields(even(30.0, ei, [k; 2], 0.0), [p; 2]);
        let s = pole.solve_yielding([head, NOTHING]).unwrap();
        let at = s.at(0.0, head);
        near(at.shift, top, 1e-3);
        near(at.lean, top_lean, 1e-3);
        near(s.largest(|z| s.at(z, head).moment).1, most, 1e-3);
        near(s.at(a, head).shear, h, 5e-3);
        // Softer than whole springs, and the head's stiffness gives the
        // loads back.
        let whole = pole.solve().unwrap();
        assert!(at.shift > 1.1 * whole.at(0.0, head).shift);
        let stiffness = s.stiffness();
        near(
            stiffness.force_per_shift * at.shift + stiffness.force_per_lean * at.lean,
            force,
            1e-6,
        );
    }

    #[test]
    fn limits_never_reached_change_nothing_and_yielding_balances() {
        let layers = |limits: f64| Beam {
            stretches: vec![
                Stretch {
                    from: 0.0,
                    to: 0.4,
                    bending: [9e6; 2],
                    springs: [0.0; 2],
                    limits: Some([0.0; 2]),
                },
                Stretch {
                    from: 0.4,
                    to: 2.8,
                    bending: [9e6, 5e6],
                    springs: [0.0, 40e6],
                    limits: Some([0.0, limits]),
                },
            ],
            down: 200e3,
        };
        let head = Head {
            force: 10e3,
            moment: 40e3,
        };
        let other = Head {
            force: -4e3,
            moment: 15e3,
        };
        let whole = layers(1e9).solve().unwrap();
        let same = layers(1e9).solve_yielding([head, other]).unwrap();
        assert_eq!(whole.at(0.7, head), same.at(0.7, head));
        // Both directions: what the ground pushes with, added up, is the
        // load, and nowhere above its limit.
        let b = layers(250e3);
        let s = b.solve_yielding([head, other]).unwrap();
        let (n, mut sum, mut about) = (40_000, [0.0; 2], [0.0; 2]);
        for i in 0..n {
            let z = (f64::from(i) + 0.5) / f64::from(n) * 2.8;
            let u = [head, other].map(|h| s.at(z, h).shift);
            let far = u[0].hypot(u[1]);
            let (spring, most) = b.ground_at(z);
            let push = (spring * far).min(most.unwrap()) * 2.8 / f64::from(n);
            for d in 0..2 {
                sum[d] += push * u[d] / far;
                about[d] += push * u[d] / far * z;
            }
        }
        for (d, h) in [head, other].into_iter().enumerate() {
            assert!((sum[d] - h.force).abs() < 100.0, "{sum:?}");
            // About the head: the moment, and the push down on the toe.
            let toe = 200e3 * (s.at(0.0, h).shift - s.at(2.8, h).shift);
            assert!((h.moment + about[d] + toe).abs() < 200.0, "{about:?}");
        }
        // Weaker ground: gives way.
        let weak = layers(100e3).solve_yielding([head, NOTHING]);
        assert!(matches!(weak, Err(Stop::GivesWay(_))));
    }
}
