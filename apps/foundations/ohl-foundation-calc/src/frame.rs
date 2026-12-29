// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Pads tied to a frame by beams, on the ground, all of it in equilibrium
//! together: every corner a stiff body with six movements, every beam
//! bending two ways, stretched and twisted between two of them, and on the
//! ground below it where it lies on some.
//!
//! **The corners' law is the one of a separate footing** (`movement`):
//! pressed it settles by its load per settlement; pulled it rises by the
//! curve of the measured footings, or as stiff as when pressed, and never
//! holds more than its resistance; pressed with more than its ground carries
//! ([`Corner::carries`], where given) it goes on down under that; it tips by
//! its moment per tilt, more
//! where its base gapes, and with nothing pressing it holds no moment. So
//! without beams the corners are today's separate footings.
//!
//! **The beams**: cubic elements as in [`crate::beam`], turned level, their
//! springs pressing only. A beam cast on the ground carries nothing of its
//! own weight until it moves: the ground below presses with it, and leaves
//! off where the beam has risen by what that pressure had settled it.
//!
//! **Sideways** two ends, the truth between: the whole frame slides, and its
//! beams share the horizontal forces out by what presses on each base; or no
//! base moves, and each holds its own, as far as the friction of what presses
//! there does. For the structure standing on it ([`crate::giving`]) each
//! gives as the ground under it does, up to that friction.
//!
//! Newton's steps on the 24 movements, shortened while the unbalance
//! grows. Each beam is condensed to its two ends; which of its springs
//! press is found inside.
//!
//! **Axes**: x right, y ahead; settlement down; rotations about x, y and
//! the upright, as in [`crate::group`].

use nalgebra::{SMatrix, SVector};

use crate::beam::{
    GAUSS, M4, MISSED, PER_LENGTH, Piece, cubic, element, kept_apart, shapes, solve_band,
};
use crate::fine::Fine;
use crate::movement;
use crate::root;
use crate::springs::{moments, pressed};

/// The movements of the four corners, six each.
type V = SVector<f64, 24>;
type K = SMatrix<f64, 24, 24>;
/// Of the two corners of a beam.
type K12 = SMatrix<f64, 12, 12>;
type Row = SVector<f64, 12>;

/// Steps, and halvings of one, until equilibrium.
const ROUNDS: usize = 40;
const HALVINGS: usize = 12;
/// Turns of finding what presses on the bases.
const TURNS: usize = 60;
/// After so many without a smaller change there is none to be found.
const STANDS: usize = 12;
/// The unbalance left, over the loads.
const NEAR: f64 = 1e-9;
/// The most of it, over the loads, that is taken for what rounding leaves
/// ([`At::rounds`]).
const ROUNDED: f64 = 1e-5;
/// After so many steps in a row that take nothing off.
const IDLE: usize = 3;
/// What springs that stand for nothing may hold, over the loads.
const HELD: f64 = 1e-6;
/// Those springs, over the corners' own.
const WEAK: f64 = 1e-11;
/// The base sideways, over all corners' load per settlement: a frame that
/// slides, soft against its beams; one that is held.
const SLIDES: f64 = 1e-4;
const HOLDS: f64 = 1e2;
/// The fewest elements over a beam.
const FEWEST: f64 = 24.0;
/// The most.
const MOST: f64 = 400.0;
/// The loads grow by such a share of them at a time, and by no less than this.
const GROWS: f64 = 1.0 / 8.0;
const SMALLEST: f64 = 1.0 / 2048.0;
/// The shares of the loads beyond all of them a rest is looked for under where
/// the way up ends before.
const BEYOND: [f64; 5] = [1.002, 1.005, 1.01, 1.02, 1.05];
/// Rounds of finding which part of a beam presses.
const LIFTS: usize = 60;
/// How many times a change that creeps on is taken over at most.
const FURTHEST: f64 = 16.0;

/// How a corner answers a pull.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pulled {
    /// It rises by the curve measured on footings pulled ([`movement::rise`]):
    /// the softest answer.
    Measured,
    /// As stiff as when pressed, up to what it holds: the stiffest.
    AsPressed,
}

/// A corner: a stiff pad on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// Its middle, right of the line and along it, m.
    pub at: [f64; 2],
    /// Its sides, m.
    pub sides: [f64; 2],
    /// Its load per settlement, N/m.
    pub upright: f64,
    /// Its moment per tilt right of the line and along it, N·m.
    pub turning: [f64; 2],
    /// What presses on its base besides the loads, N: its weight, the
    /// ground on it, and what of the beams hangs on it.
    pub weight: f64,
    /// What it holds against a pull, those weights with it, N.
    pub holds: f64,
    /// The most that can press on it besides those weights, N: from there on it
    /// goes down under that. Infinite: any load.
    pub carries: f64,
    /// Its depth, m.
    pub depth: f64,
    /// How it answers a pull.
    pub pulled: Pulled,
    /// The friction under it, over what presses there: the most a base that
    /// does not move holds sideways.
    pub rough: f64,
    /// Its horizontal force per shift right of the line and along it, N/m
    /// ([`Base::Gives`] alone asks).
    pub along: [f64; 2],
}

/// A part of a beam's length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bed {
    /// From the face of the first corner, m.
    pub from: f64,
    /// To.
    pub to: f64,
    /// The springs of the ground below it per metre, N/m² (0: none there).
    pub springs: f64,
    /// Its own weight and the ground's on it per metre, N/m: it hangs on
    /// the beam where no springs are, and lies on the ground where some are.
    pub weight: f64,
}

/// A beam between two corners, along x or y.
#[derive(Debug, Clone, PartialEq)]
pub struct Beam {
    /// The corners it ties (the first with the smaller x or y).
    pub ends: [usize; 2],
    /// Along y, not x.
    pub ahead: bool,
    /// From the middle of either corner to where it leaves it, m.
    pub stiff: f64,
    /// Its axis above the pads' undersides, m.
    pub height: f64,
    /// Its parts, one after the other from face to face.
    pub beds: Vec<Bed>,
    /// The ground under its two halves is not the same, and its parts end at
    /// its middle.
    pub differ: bool,
    /// Its bending stiffness upright and level, N·m².
    pub bending: [f64; 2],
    /// Its stiffness along its axis, N.
    pub axial: f64,
    /// Its stiffness against twist, N·m².
    pub twist: f64,
}

impl Beam {
    /// Its length between the faces, m.
    pub fn length(&self) -> f64 {
        self.beds.last().map_or(0.0, |b| b.to)
    }

    /// The weight that hangs on it, N, by the corner that has it: half of it
    /// either, or that of the half beside it.
    pub fn hangs(&self) -> [f64; 2] {
        let of = |from: f64, to: f64| -> f64 {
            (self.beds.iter())
                .filter(|b| b.springs == 0.0 && b.from >= from && b.to <= to)
                .map(|b| b.weight * (b.to - b.from))
                .sum()
        };
        let long = self.length();
        if self.differ {
            [of(0.0, long / 2.0), of(long / 2.0, long)]
        } else {
            [of(0.0, long) / 2.0; 2]
        }
    }
}

/// The load on a corner at the middle of its underside, without weights.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Load {
    /// Horizontal, right of the line and along it, N.
    pub force: [f64; 2],
    /// The push down, N (a pull: below 0).
    pub down: f64,
    /// The moments about x, y and the upright, N·m.
    pub moment: [f64; 3],
}

/// How the base holds the frame sideways.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Base {
    /// It slides: the beams share the horizontal forces out by what presses
    /// on each base.
    Slides,
    /// No base moves, as far as its friction holds it.
    Holds,
    /// Each gives as its ground does ([`Corner::along`]), up to so much
    /// friction, N per corner. (Given, not from what presses in the same
    /// solve: friction that does has more than one equilibrium.)
    Gives([f64; 4]),
}

/// What a corner has got.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Share {
    /// What it hands to the ground, its [`Corner::weight`] not in it.
    pub load: Load,
    /// How it moves: right, ahead, down (from where it stands under the
    /// weights), turned about x, y and the upright.
    pub movement: [f64; 6],
}

/// A beam at a place.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Station {
    /// From the face of its first corner, m.
    pub at: f64,
    /// How far it goes down, m.
    pub settles: f64,
    /// The bending moment, N·m, positive where its underside is stretched.
    pub moment: f64,
    /// The shear force, N, positive where the part before pushes the one
    /// after down.
    pub shear: f64,
    /// The level bending moment, N·m, positive where the side towards the
    /// larger y (a beam along x) or x (along y) is stretched.
    pub level: f64,
    /// The pressure of the ground below, per metre, N/m.
    pub presses: f64,
}

/// A beam's forces.
#[derive(Debug, Clone, PartialEq)]
pub struct Forces {
    /// Along it.
    pub stations: Vec<Station>,
    /// Its axial force, N, positive: pulled.
    pub axial: f64,
    /// Its twisting moment, N·m.
    pub twist: f64,
    /// Its level shear force, N.
    pub level_shear: f64,
}

/// A frame in equilibrium.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved {
    /// Per corner.
    pub corners: [Share; 4],
    /// Per beam.
    pub beams: Vec<Forces>,
}

/// An element of a beam and what the ground does under it.
#[derive(Clone)]
struct Part {
    h: f64,
    springs: f64,
    weight: f64,
    /// Bending alone.
    bends: M4,
    /// Whether the ground presses, per Gauss point.
    presses: [bool; 4],
}

impl Part {
    /// What the ground presses with where the beam has gone down by `v`.
    fn ground(&self, v: f64) -> f64 {
        if self.springs > 0.0 {
            (self.weight + self.springs * v).max(0.0)
        } else {
            0.0
        }
    }

    /// The stiffness with the springs that press, and what holds the ends
    /// of a beam that has not moved.
    fn stiffness(&self) -> (M4, [f64; 4]) {
        let (mut k, mut f) = (self.bends, [0.0; 4]);
        for ((s, w), on) in GAUSS.into_iter().zip(self.presses) {
            let n = shapes(self.h, s);
            let on = on && self.springs > 0.0;
            for i in 0..4 {
                if on {
                    // (Its weight and the ground's first pressure cancel.)
                    for j in 0..4 {
                        k[i][j] += w * self.h * self.springs * n[i] * n[j];
                    }
                } else {
                    f[i] -= w * self.h * self.weight * n[i];
                }
            }
        }
        (k, f)
    }
}

impl Bed {
    /// The elements of `beam` on it.
    pub(crate) fn parts(&self, beam: &Beam, fine: Fine) -> f64 {
        let long = self.to - self.from;
        let shared = (beam.bending[0] / self.springs).powf(0.25);
        let n = (long / beam.length() * FEWEST)
            .max(long / shared * PER_LENGTH)
            .min(MOST);
        (n * fine.times).ceil().max(1.0)
    }
}

/// A beam upright, condensed to its ends for the springs that press.
#[derive(Clone)]
struct Upright {
    parts: Vec<Part>,
    /// The nodes per movement of the ends, and with the ends held.
    basis: Vec<[f64; 5]>,
    /// What holds the ends: per movement of theirs, and with them held.
    stiffness: SMatrix<f64, 4, 4>,
    held: SVector<f64, 4>,
    /// The nodes as last solved: down and slope.
    nodes: Vec<f64>,
}

impl Upright {
    fn new(beam: &Beam, fine: Fine) -> Result<Self, String> {
        let mut parts = Vec::new();
        let shared = |b: &Bed| (beam.bending[0] / b.springs).powf(0.25);
        let pieces: Vec<Piece> = (beam.beds.iter())
            .map(|b| Piece {
                from: b.from,
                to: b.to,
                shared: shared(b),
            })
            .collect();
        for between in kept_apart(&pieces) {
            let long: f64 = between.iter().map(|(_, at)| at[1] - at[0]).sum();
            // (Several of them together: their mean.)
            let mean = |f: fn(&Bed) -> f64| {
                let sum = |(k, at): &(usize, [f64; 2])| f(&beam.beds[*k]) * (at[1] - at[0]);
                between.iter().map(sum).sum::<f64>() / long
            };
            let from = between[0].1[0];
            let b = Bed {
                from,
                to: from + long,
                springs: mean(|b| b.springs),
                weight: mean(|b| b.weight),
            };
            let n = b.parts(beam, fine);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for _ in 0..n as u32 {
                let h = long / n;
                parts.push(Part {
                    h,
                    springs: b.springs,
                    weight: b.weight,
                    bends: element(h, [beam.bending[0]; 2], 0.0),
                    presses: [true; 4],
                });
            }
        }
        let mut out = Self {
            nodes: vec![0.0; 2 * (parts.len() + 1)],
            parts,
            basis: Vec::new(),
            stiffness: SMatrix::zeros(),
            held: SVector::zeros(),
        };
        out.condense()?;
        Ok(out)
    }

    /// The nodes between the ends for each movement of the ends and for the
    /// weights; the ends' stiffness.
    fn condense(&mut self) -> Result<(), String> {
        let n = 2 * (self.parts.len() + 1);
        // The unknowns: all but the first two and the last two.
        let inside = n - 4;
        let mut k = vec![[0.0; 4]; inside];
        let mut f = vec![[0.0; 5]; inside];
        let parts: Vec<(M4, [f64; 4])> = self.parts.iter().map(Part::stiffness).collect();
        let end = |i: usize| match i {
            0 | 1 => Some(i),
            i if i >= n - 2 => Some(i + 4 - n),
            _ => None,
        };
        for (e, (ke, fe)) in parts.iter().enumerate() {
            for i in 0..4 {
                let at = 2 * e + i;
                if end(at).is_some() {
                    continue;
                }
                f[at - 2][4] -= fe[i];
                for (j, stiff) in ke[i].iter().enumerate() {
                    let to = 2 * e + j;
                    match end(to) {
                        Some(c) => f[at - 2][c] -= stiff,
                        None if to <= at => k[at - 2][3 + to - at] += stiff,
                        None => {}
                    }
                }
            }
        }
        let inner = solve_band(k, f).ok_or("a beam of the frame has no stiffness")?;
        self.basis = vec![[0.0; 5]; n];
        for i in 0..4 {
            self.basis[if i < 2 { i } else { n - 4 + i }][i] = 1.0;
        }
        self.basis[2..n - 2].copy_from_slice(&inner);
        self.stiffness = SMatrix::zeros();
        self.held = SVector::zeros();
        for (e, (ke, fe)) in parts.iter().enumerate() {
            for i in 0..4 {
                let Some(r) = end(2 * e + i) else { continue };
                self.held[r] += fe[i];
                for (stiff, b) in ke[i].iter().zip(&self.basis[2 * e..]) {
                    self.held[r] += stiff * b[4];
                    for (c, b) in b[..4].iter().enumerate() {
                        self.stiffness[(r, c)] += stiff * b;
                    }
                }
            }
        }
        Ok(())
    }

    /// The nodes with the springs as they are taken.
    fn nodes_for(&self, ends: &SVector<f64, 4>) -> Vec<f64> {
        (self.basis.iter())
            .map(|b| (0..4).map(|c| b[c] * ends[c]).sum::<f64>() + b[4])
            .collect()
    }

    /// Where the ground presses with the nodes `q`; whether that is another
    /// place than taken.
    fn takes(&mut self, q: &[f64]) -> bool {
        let mut other = false;
        for (e, p) in self.parts.iter_mut().enumerate() {
            if p.springs == 0.0 {
                continue;
            }
            for ((s, _), on) in GAUSS.into_iter().zip(&mut p.presses) {
                let n = shapes(p.h, s);
                let v: f64 = (0..4).map(|i| n[i] * q[2 * e + i]).sum();
                let now = p.weight + p.springs * v > 0.0;
                other |= now != *on;
                *on = now;
            }
        }
        other
    }

    /// How fast the potential grows from `q` along `step` (the ends held).
    fn uphill(&self, q: &[f64], step: &[f64]) -> f64 {
        let mut sum = 0.0;
        for (e, p) in self.parts.iter().enumerate() {
            let [a, d] = [q, step].map(|v| [0, 1, 2, 3].map(|i| v[2 * e + i]));
            for (d, row) in d.iter().zip(&p.bends) {
                for (a, stiff) in a.iter().zip(row) {
                    sum += d * stiff * a;
                }
            }
            for (s, w) in GAUSS {
                let n = shapes(p.h, s);
                let at = |v: [f64; 4]| (0..4).map(|i| n[i] * v[i]).sum::<f64>();
                sum += w * p.h * (p.ground(at(a)) - p.weight) * at(d);
            }
        }
        sum
    }

    /// What holds the ends where they have moved to `ends` (down and slope
    /// of the first and of the last), and what it grows by.
    ///
    /// The potential of the springs is convex, so a step towards the answer
    /// for the springs taken goes downhill and is taken as far as it does.
    fn hold(
        &mut self,
        ends: &SVector<f64, 4>,
    ) -> Result<(SVector<f64, 4>, SMatrix<f64, 4, 4>), String> {
        let mut q = self.nodes_for(ends);
        for _ in 0..LIFTS {
            if !self.takes(&q) {
                self.nodes = q;
                return Ok((self.stiffness * ends + self.held, self.stiffness));
            }
            self.condense()?;
            let to = self.nodes_for(ends);
            let step: Vec<f64> = to.iter().zip(&q).map(|(b, a)| b - a).collect();
            let at = |t: f64| -> Vec<f64> { q.iter().zip(&step).map(|(a, d)| a + t * d).collect() };
            if self.uphill(&to, &step) <= 0.0 {
                q = to;
                continue;
            }
            let (mut from, mut until) = (0.0, 1.0);
            for _ in 0..30 {
                let mid = 0.5 * (from + until);
                if self.uphill(&at(mid), &step) <= 0.0 {
                    from = mid;
                } else {
                    until = mid;
                }
            }
            q = at(until);
        }
        Err("where a beam of the frame lies on the ground is not found".into())
    }

    /// By how much what holds its ends, of `stations`, misses the ground's
    /// pressure less the weight, N: force, and moment about its beginning over
    /// its length. Added up from the settlement alone. And all of them without
    /// their signs.
    fn misses(&self, stations: &[Station]) -> [f64; 2] {
        let (Some(first), Some(last)) = (stations.first(), stations.last()) else {
            return [0.0; 2];
        };
        let long = last.at;
        let mut left = [
            first.shear - last.shear,
            (first.moment - last.moment) / long - last.shear,
        ];
        let mut all = first.shear.abs().max(last.shear.abs());
        let mut from = 0.0;
        for (e, p) in self.parts.iter().enumerate() {
            for (s, w) in GAUSS {
                let n = shapes(p.h, s);
                let v: f64 = (0..4).map(|i| n[i] * self.nodes[2 * e + i]).sum();
                let up = p.ground(v);
                let own = w * p.h * (up - p.weight);
                left[0] -= own;
                left[1] -= own * (from + s * p.h) / long;
                all += w * p.h * (up + p.weight);
            }
            from += p.h;
        }
        // (Turned at its ends alone it has no force but the pair of them.)
        all = all.max((first.moment.abs() + last.moment.abs()) / long);
        [left[0].abs().max(left[1].abs()), all]
    }

    /// The beam from node to node, and between two where its shear passes zero
    /// or is itself largest: there lie the largest moments and shears that no
    /// node has. `level`: the level moment at its ends.
    fn stations(&self, level: [f64; 2]) -> Vec<Station> {
        let long: f64 = self.parts.iter().map(|p| p.h).sum();
        let mut at = 0.0;
        let mut out = Vec::with_capacity(self.parts.len() + 1);
        let last = self.parts.len() - 1;
        for (e, p) in self.parts.iter().enumerate() {
            let q = &self.nodes[2 * e..2 * e + 4];
            let (k, f) = p.stiffness();
            let end = |i: usize| f[i] + (0..4).map(|j| k[i][j] * q[j]).sum::<f64>();
            let mut put = |at: f64, down: f64, shear: f64, moment: f64| {
                out.push(Station {
                    at,
                    settles: down,
                    moment,
                    shear,
                    level: level[0] + (level[1] - level[0]) * at / long,
                    presses: p.ground(down),
                });
            };
            put(at, q[0], end(0), end(1));
            // The equilibrium of a slice: the shear grows by the weight less
            // what the ground presses, the moment falls by the shear.
            let shears = [end(0), -end(2)];
            let moments = [end(1), -end(3)];
            let grows = [q[0], q[2]].map(|down| p.weight - p.ground(down));
            let down = |s: f64| (0..4).map(|i| shapes(p.h, s)[i] * q[i]).sum::<f64>();
            let shear = |s: f64| cubic(p.h, s, [shears[0], grows[0]], [shears[1], grows[1]]);
            let moment = |s: f64| cubic(p.h, s, [moments[0], -shears[0]], [moments[1], -shears[1]]);
            let mut between: Vec<f64> = Vec::new();
            if shears[0] * shears[1] < 0.0 {
                between.push(root::between(0.0, 1.0, shear));
            }
            // (There it lies as it did before it was loaded.)
            if p.springs > 0.0 && q[0] * q[2] < 0.0 {
                between.push(root::between(0.0, 1.0, down));
            }
            between.sort_by(f64::total_cmp);
            for s in between
                .into_iter()
                .filter(|s| (1e-6..1.0 - 1e-6).contains(s))
            {
                put(at + s * p.h, down(s), shear(s), moment(s));
            }
            at += p.h;
            if e == last {
                put(at, q[2], -end(2), -end(3));
            }
        }
        out
    }
}

/// What a footing pressed with all its ground carries still takes of what it
/// would beyond that: so that a frame that sinks still has a movement.
const HARDENS: f64 = 1e-3;

/// What a corner hands to the ground, and what it grows by, for the
/// settlement and the tips right and ahead.
struct Answer {
    down: f64,
    moment: [f64; 2],
    grows: [[f64; 3]; 3],
}

impl Corner {
    /// How far down it is under `load`, N, over where its ground began to give
    /// way.
    pub(crate) fn far(&self, load: f64) -> f64 {
        if load <= self.carries {
            1.0
        } else {
            1.0 + (load / self.carries - 1.0) / HARDENS
        }
    }

    fn outline(&self) -> [[f64; 2]; 4] {
        let [x, y] = self.sides.map(|s| s / 2.0);
        [[-x, -y], [x, -y], [x, y], [-x, y]]
    }

    /// The load, N, for a settlement (a rise: below 0), and what it grows
    /// by.
    fn upright(&self, settles: f64) -> (f64, f64) {
        if settles >= 0.0 {
            let load = self.upright * settles;
            if load <= self.carries {
                return (load, self.upright);
            }
            return (
                self.carries + HARDENS * (load - self.carries),
                HARDENS * self.upright,
            );
        }
        match self.pulled {
            Pulled::AsPressed => {
                let pull = self.upright * settles;
                if pull < -self.holds {
                    (-self.holds, 0.0)
                } else {
                    (pull, self.upright)
                }
            }
            Pulled::Measured => {
                let (share, grows) = movement::pull_at(-settles / self.depth);
                (-self.holds * share, self.holds * grows / self.depth)
            }
        }
    }

    /// The answer of the ground under it; `taken`: what is taken to press on
    /// its base for the moment it holds, N (none: what does).
    fn answer(&self, settles: f64, tips: [f64; 2], taken: Option<f64>) -> Answer {
        let (down, grows) = self.upright(settles);
        let mut out = Answer {
            down,
            moment: [0.0; 2],
            grows: [[0.0; 3]; 3],
        };
        out.grows[0][0] = grows;
        let presses = taken.unwrap_or(self.weight + down);
        let more_presses = if taken.is_some() { 0.0 } else { grows };
        if presses <= 0.0 {
            return out;
        }
        // On a bed of springs of one: tipped as far as its moment without a
        // gap would tip that.
        let area = self.sides[0] * self.sides[1];
        let to = [0, 1].map(|i| self.turning[i] / (area * self.sides[i].powi(2) / 12.0));
        let b = [0, 1].map(|i| tips[i] * to[i]);
        let lifts = 0.5 * (b[0].abs() * self.sides[0] + b[1].abs() * self.sides[1]);
        let outline = self.outline();
        let mut mid = presses / area;
        if mid < lifts {
            // The load on the bed grows ever faster with how far it goes
            // down: from above, every step falls short of the answer.
            mid = lifts;
            for _ in 0..100 {
                let m = moments(&pressed(&outline, mid, b));
                let carries = m[0][0] * mid + m[0][1] * b[0] + m[0][2] * b[1];
                let step = (carries - presses) / m[0][0];
                mid -= step;
                if step.abs() <= 1e-14 * lifts {
                    break;
                }
            }
        }
        let m = moments(&pressed(&outline, mid, b));
        for i in 0..2 {
            out.moment[i] = m[i + 1][0] * mid + m[i + 1][1] * b[0] + m[i + 1][2] * b[1];
            let more = m[i + 1][0] / m[0][0];
            out.grows[i + 1][0] = more * more_presses;
            for j in 0..2 {
                out.grows[i + 1][j + 1] = (m[i + 1][j + 1] - more * m[0][j + 1]) * to[j];
            }
        }
        out
    }
}

/// What a base that does not move holds sideways and against twist, moved by
/// `own` (right, ahead, turned) on springs as stiff as `firm`: at most `most`
/// by friction, the twist as if that rubbed at `third`. And what it grows by:
/// right with right, right with ahead, ahead with ahead, twist.
fn rubs(own: [f64; 3], firm: f64, most: f64, third: f64) -> ([f64; 3], [f64; 4]) {
    let far = own[0].hypot(own[1]);
    let (mut force, mut more) = ([0.0; 3], [0.0; 4]);
    if firm * far <= most {
        (force[0], force[1]) = (firm * own[0], firm * own[1]);
        (more[0], more[2]) = (firm, firm);
    } else if most > 0.0 {
        let [x, y] = [own[0] / far, own[1] / far];
        (force[0], force[1]) = (most * x, most * y);
        let turns = most / far;
        more[0] = turns * y * y;
        more[1] = -turns * x * y;
        more[2] = turns * x * x;
    }
    let firm = firm * third * third;
    let twist = firm * own[2];
    if twist.abs() <= most * third {
        (force[2], more[3]) = (twist, firm);
    } else {
        force[2] = (most * third).copysign(twist);
    }
    (force, more)
}

/// What a base that has slid holds of what it would beyond its friction: so
/// that a frame that slides as a whole still has a movement.
const SLID: f64 = 1e-3;

/// The same of a base that gives by `along` before it slides, and what the
/// two forces grow by with the two shifts, and the twist with the turn.
fn gives(own: [f64; 3], along: [f64; 2], most: f64, third: f64) -> ([f64; 3], [[f64; 2]; 2], f64) {
    let on = [along[0] * own[0], along[1] * own[1]];
    let all = on[0].hypot(on[1]);
    let (force, more) = if all <= most {
        (on, [[along[0], 0.0], [0.0, along[1]]])
    } else {
        let way = on.map(|v| v / all);
        let turns = (1.0 - SLID) * most / all;
        let of = |i: usize, j: usize| {
            let one = if i == j { 1.0 } else { 0.0 };
            (SLID * one + turns * (one - way[i] * way[j])) * along[j]
        };
        (
            [0, 1].map(|i| most * way[i] + SLID * (on[i] - most * way[i])),
            [[of(0, 0), of(0, 1)], [of(1, 0), of(1, 1)]],
        )
    };
    let firm = along[0].min(along[1]) * third * third;
    let (twist, most) = (firm * own[2], most * third);
    if twist.abs() <= most {
        ([force[0], force[1], twist], more, firm)
    } else {
        let most = most.copysign(twist);
        let twist = most + SLID * (twist - most);
        ([force[0], force[1], twist], more, SLID * firm)
    }
}

/// The four corners and the beams between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The corners.
    pub corners: [Corner; 4],
    /// The beams.
    pub beams: Vec<Beam>,
}

/// A beam between its corners' twelve movements: how its ends go down, and
/// the stiffness of all the rest.
#[derive(Clone)]
struct Between {
    upright: Upright,
    /// Down and slope of its first and its last end per movement.
    ends: [Row; 4],
    /// The same: the two movements it goes by, and how much.
    on: [[(usize, f64); 2]; 4],
    /// Longer, twisted; aside and level slope at both ends.
    longer: Row,
    twisted: Row,
    aside: [Row; 4],
    level: SMatrix<f64, 4, 4>,
    rest: K12,
}

impl Between {
    fn new(b: &Beam, fine: Fine) -> Result<Self, String> {
        let long = b.length();
        // Movements of a corner: right 0, ahead 1, down 2, about x 3, about
        // y 4, about the upright 5.
        let row = |terms: &[(usize, f64)]| {
            let mut r = Row::zeros();
            for (i, v) in terms {
                r[*i] += v;
            }
            r
        };
        let mut ends = [Row::zeros(); 4];
        let mut aside = [Row::zeros(); 4];
        let (mut longer, mut twisted) = (Row::zeros(), Row::zeros());
        for k in 0..2 {
            let (at, sign) = (6 * k, [1.0, -1.0][k]);
            let e = sign * b.stiff;
            // Settlement at (x, y): w + θ_y x − θ_x y; a point at the
            // height h goes right by θ_y h, ahead by −θ_x h.
            let (slope, turns) = if b.ahead { (3, -1.0) } else { (4, 1.0) };
            ends[2 * k] = row(&[(at + 2, 1.0), (at + slope, turns * e)]);
            ends[2 * k + 1] = row(&[(at + slope, turns)]);
            let (along, across, twist) = if b.ahead {
                (
                    row(&[(at + 1, 1.0), (at + 3, -b.height)]),
                    // Right of the line there: x − θ_z y.
                    [
                        row(&[(at, 1.0), (at + 4, b.height), (at + 5, -e)]),
                        row(&[(at + 5, -1.0)]),
                    ],
                    row(&[(at + 4, 1.0)]),
                )
            } else {
                (
                    row(&[(at, 1.0), (at + 4, b.height)]),
                    [
                        row(&[(at + 1, 1.0), (at + 3, -b.height), (at + 5, e)]),
                        row(&[(at + 5, 1.0)]),
                    ],
                    row(&[(at + 3, 1.0)]),
                )
            };
            longer -= along * sign;
            twisted -= twist * sign;
            [aside[2 * k], aside[2 * k + 1]] = across;
        }
        let bends = element(long, [b.bending[1]; 2], 0.0);
        let level = SMatrix::<f64, 4, 4>::from_fn(|i, j| bends[i][j]);
        let mut rest = longer * longer.transpose() * (b.axial / long)
            + twisted * twisted.transpose() * (b.twist / long);
        for i in 0..4 {
            for j in 0..4 {
                rest += aside[i] * aside[j].transpose() * level[(i, j)];
            }
        }
        let on = ends.map(|end| {
            let mut out = [(0, 0.0); 2];
            let some = (end.iter().copied().enumerate()).filter(|(_, v)| *v != 0.0);
            for (to, one) in out.iter_mut().zip(some) {
                *to = one;
            }
            out
        });
        Ok(Self {
            upright: Upright::new(b, fine)?,
            ends,
            on,
            longer,
            twisted,
            aside,
            level,
            rest,
        })
    }

    /// What holds it where its corners have moved to `q`, and what that
    /// grows by.
    fn hold(&mut self, q: &Row) -> Result<(Row, K12), String> {
        let ends = SVector::<f64, 4>::from_fn(|i, _| self.ends[i].dot(q));
        let (f, k) = self.upright.hold(&ends)?;
        let (mut force, mut grows) = (self.rest * q, self.rest);
        // (Each end goes by two of the twelve movements at the most.)
        for i in 0..4 {
            for (row, one) in self.on[i] {
                force[row] += one * f[i];
                for j in 0..4 {
                    for (column, other) in self.on[j] {
                        grows[(row, column)] += one * other * k[(i, j)];
                    }
                }
            }
        }
        Ok((force, grows))
    }

    /// Its stiffness, and the forces at its ends ([`InBeams`]) per movement
    /// of its corners, all of it pressed on the ground below and in proportion.
    fn in_proportion(&self, b: &Beam) -> (K12, SMatrix<f64, 8, 12>) {
        let long = b.length();
        let [upright, level] = [
            (&self.ends, &self.upright.stiffness),
            (&self.aside, &self.level),
        ]
        .map(|(at, k)| {
            let at = SMatrix::<f64, 4, 12>::from_fn(|i, j| at[i][j]);
            (at.transpose() * k * at, k * at)
        });
        let along = self.longer * self.longer.transpose() * (b.axial / long);
        let twist = self.twisted * self.twisted.transpose() * (b.twist / long);
        let mut ends = SMatrix::<f64, 8, 12>::zeros();
        ends.set_row(0, &(self.longer.transpose() * (b.axial / long)));
        ends.set_row(3, &(self.twisted.transpose() * (b.twist / long)));
        for (row, from, sign, of) in [
            (1, 0, 1.0, &upright.1),
            (2, 2, 1.0, &upright.1),
            (4, 1, 1.0, &upright.1),
            (5, 3, -1.0, &upright.1),
            (6, 1, 1.0, &level.1),
            (7, 3, -1.0, &level.1),
        ] {
            ends.set_row(row, &(of.row(from) * sign));
        }
        (upright.0 + level.0 + along + twist, ends)
    }

    fn forces(&self, b: &Beam, q: &Row) -> Forces {
        let long = b.length();
        let aside = SVector::<f64, 4>::from_fn(|i, _| self.aside[i].dot(q));
        let held = self.level * aside;
        Forces {
            stations: self.upright.stations([held[1], -held[3]]),
            axial: b.axial / long * self.longer.dot(q),
            twist: b.twist / long * self.twisted.dot(q),
            level_shear: held[0],
        }
    }
}

/// The unbalance at a state and what it falls by.
struct At {
    left: V,
    grows: K,
    /// What the ground takes at each corner.
    answers: [Answer; 4],
    /// What the base holds sideways and against twist, per corner.
    sideways: [[f64; 3]; 4],
    size: f64,
    /// What of `size` the last digits of the movements alone make: between
    /// feet that nearly touch a beam is so stiff that they are worth more than
    /// the unbalance asked for.
    rounds: f64,
}

impl At {
    /// With its sizes, the moments over a lever: `scale`; no rounding counts
    /// where the springs that stand for nothing, `weak`, hold more than `most`.
    fn sized(mut self, q: &V, (weak, most): (&V, f64), scale: &V) -> Self {
        self.size = self.left.component_mul(scale).norm();
        if weak.component_mul(q).component_mul(scale).norm() <= most {
            let held = self.grows.abs() * q.abs();
            self.rounds = 4.0 * f64::EPSILON * held.component_mul(scale).norm();
        }
        self
    }
}

/// Newton's steps from `q` until nothing is left over, each shortened while
/// that grows; or until no step takes anything more off what rounding leaves.
fn comes_to_rest(
    mut q: V,
    (whole, near): (f64, f64),
    mut look: impl FnMut(&V) -> Result<At, String>,
) -> Result<(V, At), String> {
    let mut now = look(&q)?;
    // Steps in a row that took nothing off.
    let mut idle = 0;
    for _ in 0..ROUNDS {
        if now.size <= near * whole {
            return Ok((q, now));
        }
        let step = (now.grows.lu().solve(&now.left))
            .filter(|s| s.iter().all(|v| v.is_finite()))
            .ok_or(NOT_FOUND)?;
        let mut share = 1.0;
        let mut best: Option<(V, At)> = None;
        let mut falls = false;
        for _ in 0..HALVINGS {
            let to = q + step * share;
            let there = look(&to)?;
            let less = there.size < now.size * (1.0 - 1e-4 * share);
            if best.as_ref().is_none_or(|(_, b)| there.size < b.size) {
                best = Some((to, there));
            }
            if less {
                falls = true;
                break;
            }
            share *= 0.5;
        }
        idle = if falls { 0 } else { idle + 1 };
        if idle >= IDLE && now.size <= now.rounds.min(ROUNDED * whole) {
            return Ok((q, now));
        }
        // (The smallest unbalance found, a larger one than before where
        // nothing else is left: a kink is stepped over so.)
        (q, now) = best.ok_or(NOT_FOUND)?;
    }
    Err(NOT_FOUND.into())
}

/// The same where that finds no rest (a base about to leave the ground
/// holds a moment only as long as something presses): by turns the frame
/// with what presses on each base taken as given, whose potential is convex,
/// so that Newton's step taken as far as it goes downhill always ends; and
/// what presses then. A change there moves the moments a base holds by at
/// most half its width, and that comes back over the distance between the
/// corners: less each time.
fn by_turns(
    corners: &[Corner; 4],
    (whole, near): (f64, f64),
    look: &mut impl FnMut(&V, Option<&[f64; 4]>) -> Result<At, String>,
) -> Result<(V, At), String> {
    let mut q = V::zeros();
    let mut taken = corners.map(|c| c.weight.max(0.0));
    // How much of a change is taken over: less where it goes to and fro, more
    // where it creeps on one way.
    let (mut share, mut was) = (1.0, [0.0; 4]);
    // The smallest change so far, and for how many turns.
    let mut least = (f64::INFINITY, 0);
    for _ in 0..TURNS {
        let mut now = look(&q, Some(&taken))?;
        for _ in 0..ROUNDS {
            if now.size <= near * whole {
                break;
            }
            let step = (now.grows.lu().solve(&now.left))
                .filter(|s| s.iter().all(|v| v.is_finite()))
                .ok_or(NOT_FOUND)?;
            let to = look(&(q + step), Some(&taken))?;
            if step.dot(&to.left) >= 0.0 {
                (q, now) = (q + step, to);
                continue;
            }
            let (mut from, mut until) = (0.0, 1.0);
            for _ in 0..HALVINGS {
                let mid = 0.5 * (from + until);
                if step.dot(&look(&(q + step * mid), Some(&taken))?.left) >= 0.0 {
                    from = mid;
                } else {
                    until = mid;
                }
            }
            q += step * until;
            now = look(&q, Some(&taken))?;
        }
        let presses: [f64; 4] =
            std::array::from_fn(|k| (corners[k].weight + now.answers[k].down).max(0.0));
        let moves: [f64; 4] = std::array::from_fn(|k| presses[k] - taken[k]);
        let largest = |of: &[f64; 4]| of.iter().fold(0.0, |a: f64, v| a.max(v.abs()));
        let change = largest(&moves);
        if largest(&was) > 0.0 && change > 0.7 * largest(&was) {
            let dot = |a: &[f64; 4], b: &[f64; 4]| (0..4).map(|k| a[k] * b[k]).sum::<f64>();
            // What of the change before is left, the same way or the other.
            let left = dot(&moves, &was) / dot(&was, &was);
            share = if left > 0.0 {
                // (Straight on to where it would end: Aitken's step.)
                (share / (1.0 - left).max(0.1)).min(FURTHEST)
            } else {
                f64::max(0.5 * share.min(1.0), 1.0 / 16.0)
            };
        }
        was = moves;
        least = if change < 0.8 * least.0 {
            (change, 0)
        } else {
            (least.0, least.1 + 1)
        };
        if least.1 > STANDS {
            break;
        }
        for (t, p) in taken.iter_mut().zip(presses) {
            *t = (*t + share * (p - *t)).max(0.0);
        }
        // Near the answer Newton's own steps find the rest at once.
        if change <= 1e-3 * whole
            && let Ok(done) = comes_to_rest(q, (whole, near), |q| look(q, None))
        {
            return Ok(done);
        }
        if change <= near * whole {
            let now = look(&q, None)?;
            if now.size <= 10.0 * near * whole {
                return Ok((q, now));
            }
        }
    }
    let free = (corners.iter().zip(&taken))
        .filter(|(c, t)| **t <= 0.01 * c.weight)
        .count();
    if free == 0 {
        // (Every base presses: nothing of the frame's own is at its end.)
        return Err(NOT_SETTLED.into());
    }
    Err(format!(
        "{NOT_FOUND}: {free} of its bases hardly press, as where it lifts off or tips over (whether \
         it does is said by \"The structure as a whole\"); a way out is more weight where the leg \
         pulls, by deeper or larger footings or by wider beams"
    ))
}

/// The loads grow from nothing to all of them, each step from the rest found
/// before; one that finds none is halved. For what neither of the two above
/// finds from far away: where a base is about to leave the ground, its friction
/// and the moment it holds go with it, and Newton's steps only see that from
/// near by. Where the way up ends just before all the loads, as where a base
/// that slides lets go at once, the rest is looked for under a little more than
/// the loads and followed back down to them ([`BEYOND`]). `look`: under this
/// share of the loads. An error: the share up to which rests were found.
fn as_the_loads_grow(
    till: (f64, f64),
    mut look: impl FnMut(&V, f64) -> Result<At, String>,
) -> Result<(V, At), f64> {
    let start = comes_to_rest(V::zeros(), till, |q| look(q, 0.0)).map_err(|_| 0.0)?;
    let (q, now, at) = follows(start, (0.0, 1.0), till, &mut look);
    if at >= 1.0 {
        return Ok((q, now));
    }
    for more in BEYOND {
        for from in [q, V::zeros()] {
            let Ok(there) = comes_to_rest(from, till, |q| look(q, more)) else {
                continue;
            };
            let (q, now, back) = follows(there, (more, 1.0), till, &mut look);
            if back <= 1.0 {
                return Ok((q, now));
            }
        }
    }
    Err(at)
}

/// How a rest found under the share `from` of the loads moves on till the share
/// `to`, step by step: the last rest and its share.
fn follows(
    (mut q, mut now): (V, At),
    (from, to): (f64, f64),
    till: (f64, f64),
    look: &mut impl FnMut(&V, f64) -> Result<At, String>,
) -> (V, At, f64) {
    let long = to - from;
    let mut before = V::zeros();
    // (Of the way from the one share to the other.)
    let (mut gone, mut step, mut last) = (0.0, GROWS, 0.0);
    while gone < 1.0 {
        let next = f64::min(gone + step, 1.0);
        let share = if next >= 1.0 { to } else { from + long * next };
        // (On along the way it went before, else from where it stands.)
        let on = if last > 0.0 {
            q + (q - before) * ((next - gone) / last)
        } else {
            q
        };
        let found = comes_to_rest(on, till, |q| look(q, share))
            .or_else(|_| comes_to_rest(q, till, |q| look(q, share)));
        match found {
            Ok((there, then)) => {
                (before, last) = (q, next - gone);
                (q, now, gone) = (there, then, next);
                step = f64::min(2.0 * step, GROWS);
            }
            Err(_) if step <= SMALLEST => return (q, now, from + long * gone),
            Err(_) => step *= 0.5,
        }
    }
    (q, now, to)
}

/// A frame's beams made ready, and the movements of its corners to begin
/// with: what several solves of the same beams have in common.
#[derive(Clone)]
pub(crate) struct Warm {
    beams: Vec<Between>,
    from: V,
    fine: Fine,
}

/// The forces of the four beams per movement of the corners, eight each: the
/// axial force, the shear at both ends, the twist, the upright moment at both
/// ends and the level one at both.
pub(crate) type InBeams = SMatrix<f64, 32, 24>;

impl Frame {
    /// The stiffness of its beams between the corners' movements, and their
    /// forces, in proportion: pressed on the ground wherever they lie on it.
    pub(crate) fn beams_in_proportion(&self) -> Result<(K, InBeams), String> {
        let (mut all, mut forces) = (K::zeros(), InBeams::zeros());
        for (n, b) in self.beams.iter().enumerate() {
            let (k, ends) = Between::new(b, Fine::RULE)?.in_proportion(b);
            let at: [usize; 12] = std::array::from_fn(|i| 6 * b.ends[i / 6] + i % 6);
            for (j, to) in at.into_iter().enumerate() {
                for (i, from) in at.into_iter().enumerate() {
                    all[(from, to)] += k[(i, j)];
                }
                for i in 0..8 {
                    forces[(8 * n + i, to)] += ends[(i, j)];
                }
            }
        }
        Ok((all, forces))
    }

    /// Its beams made ready, the corners where they stand without a load.
    pub(crate) fn warm(&self) -> Result<Warm, String> {
        self.warm_in(Fine::RULE)
    }

    /// The same, as finely as `fine` says.
    pub(crate) fn warm_in(&self, fine: Fine) -> Result<Warm, String> {
        Ok(Warm {
            beams: (self.beams.iter().map(|b| Between::new(b, fine))).collect::<Result<_, _>>()?,
            from: V::zeros(),
            fine,
        })
    }

    /// The frame under `loads`, one per corner, its base held sideways as
    /// `base` says; the error says why there is no equilibrium.
    pub fn solve(&self, loads: &[Load; 4], base: Base) -> Result<Solved, String> {
        self.solve_from(&mut self.warm()?, loads, base)
    }

    /// The same from where its corners stood last, `warm`, which is left
    /// where they stand now.
    pub(crate) fn solve_from(
        &self,
        warm: &mut Warm,
        loads: &[Load; 4],
        base: Base,
    ) -> Result<Solved, String> {
        let Warm { beams, from, fine } = warm;
        let mut f = V::zeros();
        for (k, l) in loads.iter().enumerate() {
            let all = [
                l.force[0],
                l.force[1],
                l.down,
                l.moment[0],
                l.moment[1],
                l.moment[2],
            ];
            for (i, v) in all.into_iter().enumerate() {
                f[6 * k + i] = v;
            }
        }
        // (What hangs on the beams is in the corners' weight already.)
        let mut hangs = [0.0; 4];
        for b in &self.beams {
            for (c, w) in b.ends.into_iter().zip(b.hangs()) {
                hangs[c] += w;
            }
        }
        let mut hung = V::zeros();
        for (k, w) in hangs.iter().enumerate() {
            hung[6 * k + 2] = *w;
        }
        f -= hung;
        let upright: f64 = self.corners.iter().map(|c| c.upright).sum();
        let lever = (self.corners.iter())
            .map(|c| c.sides[0].hypot(c.sides[1]) / 2.0)
            .fold(0.0, f64::max);
        let scale = V::from_fn(|i, _| if i % 6 < 3 { 1.0 } else { 1.0 / lever });
        let whole = f.component_mul(&scale).norm().max(hangs.iter().sum());
        let weak = V::from_fn(|i, _| {
            // (Sideways the base's own can be that soft.)
            let of = match i % 6 {
                0 | 1 => SLIDES,
                2 => 1.0,
                _ => lever * lever,
            };
            WEAK * upright * of
        });
        let mut look = |q: &V, taken: Option<&[f64; 4]>| -> Result<At, String> {
            let a = self.at(q, &f, &weak, (upright, base), taken, beams)?;
            Ok(a.sized(q, (&weak, HELD * whole), &scale))
        };
        let till = (whole, NEAR * fine.near);
        let (q, now) = match comes_to_rest(*from, till, |q| look(q, None)) {
            Ok(done) => done,
            Err(_) => match by_turns(&self.corners, till, &mut look) {
                Ok(done) => done,
                Err(why) => as_the_loads_grow(till, |q, share| {
                    let f = (f + hung) * share - hung;
                    let a = self.at(q, &f, &weak, (upright, base), None, beams)?;
                    Ok(a.sized(q, (&weak, HELD * whole), &scale))
                })
                .map_err(|share| {
                    let of = (share * 1000.0).floor() / 10.0;
                    format!(
                        "{why} (with the loads growing, equilibrium was found up to {of} % of them)"
                    )
                })?,
            },
        };
        *from = q;
        self.solved(&q, &now, &weak, &scale, whole, beams)
    }

    fn at(
        &self,
        q: &V,
        f: &V,
        weak: &V,
        (upright, base): (f64, Base),
        taken: Option<&[f64; 4]>,
        beams: &mut [Between],
    ) -> Result<At, String> {
        let mut left = *f - weak.component_mul(q);
        let mut grows = K::from_diagonal(weak);
        for (b, of) in beams.iter_mut().zip(&self.beams) {
            let at: [usize; 12] = std::array::from_fn(|i| 6 * of.ends[i / 6] + i % 6);
            let (force, k) = b.hold(&Row::from_fn(|i, _| q[at[i]]))?;
            for i in 0..12 {
                left[at[i]] -= force[i];
                for j in 0..12 {
                    grows[(at[i], at[j])] += k[(i, j)];
                }
            }
        }
        let answers: [Answer; 4] = std::array::from_fn(|k| {
            let tips = [q[6 * k + 4], -q[6 * k + 3]];
            self.corners[k].answer(q[6 * k + 2], tips, taken.map(|t| t[k]))
        });
        let presses: [f64; 4] = std::array::from_fn(|k| {
            taken.map_or((self.corners[k].weight + answers[k].down).max(0.0), |t| {
                t[k]
            })
        });
        let all: f64 = presses.iter().sum();
        let mut sideways = [[0.0; 3]; 4];
        for (k, a) in answers.iter().enumerate() {
            let at = 6 * k;
            // (The tip right is the turn about y, the one ahead the turn
            // about x the other way round.)
            let to = [(at + 2, 1.0), (at + 4, 1.0), (at + 3, -1.0)];
            for (i, v) in [a.down, a.moment[0], a.moment[1]].into_iter().enumerate() {
                let (r, sign) = to[i];
                left[r] -= sign * v;
                for (j, &(c, other)) in to.iter().enumerate() {
                    grows[(r, c)] += sign * other * a.grows[i][j];
                }
            }
            let own = [q[at], q[at + 1], q[at + 5]];
            let third = self.corners[k].sides[0].min(self.corners[k].sides[1]) / 3.0;
            let most = self.corners[k].rough * presses[k];
            let alike =
                |(force, m): ([f64; 3], [f64; 4])| (force, [[m[0], m[1]], [m[1], m[2]]], m[3]);
            let (force, more, turns) = match base {
                Base::Slides if all > 0.0 => {
                    let side = SLIDES * upright * presses[k] / all;
                    alike(([side * own[0], side * own[1], 0.0], [side, 0.0, side, 0.0]))
                }
                Base::Slides => alike(([0.0; 3], [0.0; 4])),
                Base::Holds => alike(rubs(own, HOLDS * upright, most, third)),
                Base::Gives(most) => gives(own, self.corners[k].along, most[k], third),
            };
            sideways[k] = force;
            for (i, r) in [(0, at), (1, at + 1), (2, at + 5)] {
                left[r] -= force[i];
            }
            for i in 0..2 {
                for j in 0..2 {
                    grows[(at + i, at + j)] += more[i][j];
                }
            }
            grows[(at + 5, at + 5)] += turns;
        }
        Ok(At {
            left,
            grows,
            answers,
            sideways,
            size: 0.0,
            rounds: 0.0,
        })
    }

    fn solved(
        &self,
        q: &V,
        at: &At,
        weak: &V,
        scale: &V,
        whole: f64,
        beams: &[Between],
    ) -> Result<Solved, String> {
        let stray = weak.component_mul(q).component_mul(scale).norm();
        if stray > HELD * whole {
            return Err(
                "the ground and the weights cannot hold the loads on the frame: it lifts off or \
                 tips over"
                    .into(),
            );
        }
        let corners = std::array::from_fn(|k| {
            let own: [f64; 6] = std::array::from_fn(|i| q[6 * k + i]);
            let (a, [right, ahead, twist]) = (&at.answers[k], at.sideways[k]);
            Share {
                load: Load {
                    force: [right, ahead],
                    down: a.down,
                    moment: [-a.moment[1], a.moment[0], twist],
                },
                movement: own,
            }
        });
        let forces = (beams.iter().zip(&self.beams))
            .map(|(b, of)| {
                let q = Row::from_fn(|i, _| q[6 * of.ends[i / 6] + i % 6]);
                b.forces(of, &q)
            })
            .collect::<Vec<Forces>>();
        // (Beside the most any of them has: one with next to nothing misses
        // it by all of it.)
        let [missed, all] = (beams.iter().zip(&forces))
            .map(|(b, f)| b.upright.misses(&f.stations))
            .fold([0.0, 1e-2 * whole], |a, b| [a[0] + b[0], b[1].max(a[1])]);
        if missed.is_nan() || missed > MISSED * all {
            return Err(format!(
                "a beam of the frame is too stiff or too soft against the ground to be \
                 calculated: what holds its ends and what the ground presses with differ by a \
                 share of {:.1e}",
                missed / all
            ));
        }
        Ok(Solved {
            corners,
            beams: forces,
        })
    }
}

const NOT_FOUND: &str = "no equilibrium found for the frame";
/// The turns ended before the answer.
const NOT_SETTLED: &str = "the calculation of the frame did not settle within its rounds, though \
     every base presses: no answer, which says nothing of whether the ground holds it; a way out is \
     a frame a little stiffer or heavier, or the load case with loads a little larger";
/// What of it helps where nothing is known of the frame.
pub(crate) const STIFFER: &str =
    "a way out is a frame a little stiffer or heavier, or the load case with loads a little larger";

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} is not {b}");
    }

    const L: f64 = 6.0;
    const SIDE: f64 = 2.0;

    fn corner(at: [f64; 2]) -> Corner {
        Corner {
            at,
            sides: [SIDE; 2],
            upright: 2.0e8,
            turning: [1.8e8; 2],
            weight: 400e3,
            holds: 900e3,
            carries: f64::INFINITY,
            depth: 2.5,
            pulled: Pulled::AsPressed,
            rough: 0.7,
            along: [1.6e8; 2],
        }
    }

    /// Corners at (∓, −), (±, −), (±, +), (∓, +); beams from pad to pad.
    fn frame(bending: [f64; 2], twist: f64, axial: f64, bed: Bed) -> Frame {
        let h = L / 2.0;
        let beam = |ends, ahead| Beam {
            ends,
            ahead,
            stiff: SIDE / 2.0,
            height: 0.4,
            beds: vec![bed],
            differ: false,
            bending,
            axial,
            twist,
        };
        Frame {
            corners: [[-h, -h], [h, -h], [h, h], [-h, h]].map(corner),
            beams: vec![
                beam([0, 1], false),
                beam([1, 2], true),
                beam([3, 2], false),
                beam([0, 3], true),
            ],
        }
    }

    fn free(springs: f64, weight: f64) -> Bed {
        Bed {
            from: 0.0,
            to: L - SIDE,
            springs,
            weight,
        }
    }

    /// As a tower that tips to the right: up on the left, down on the right.
    fn tipping(up: f64, down: f64) -> [Load; 4] {
        [-up, down, down, -up].map(|v| Load {
            down: v,
            ..Load::default()
        })
    }

    /// Forces and moments of what comes out of the ground, about the middle.
    fn from_the_ground(f: &Frame, s: &Solved) -> [f64; 6] {
        let mut sum = [0.0; 6];
        let mut add = |at: [f64; 2], force: [f64; 3], moment: [f64; 3]| {
            for i in 0..3 {
                sum[i] += force[i];
            }
            // (Down is −z.)
            sum[3] += moment[0] - at[1] * force[2];
            sum[4] += moment[1] + at[0] * force[2];
            sum[5] += moment[2] + at[0] * force[1] - at[1] * force[0];
        };
        for (c, k) in f.corners.iter().zip(&s.corners) {
            let l = &k.load;
            add(c.at, [l.force[0], l.force[1], l.down], l.moment);
        }
        for (b, k) in f.beams.iter().zip(&s.beams) {
            let from = f.corners[b.ends[0]].at;
            for w in k.stations.windows(2) {
                let mid = 0.5 * (w[0].at + w[1].at);
                let bed = b.beds.iter().find(|b| b.to > mid).unwrap();
                // The shear falls by what the ground presses, less the
                // weight.
                let h = w[1].at - w[0].at;
                let up = w[0].shear - w[1].shear + bed.weight * h;
                // Its moment about the piece's end, from the moments at
                // both: M1 = M0 − V0 h − w h²/2 + up (h − x).
                let about = w[1].moment - w[0].moment + w[0].shear * h + bed.weight * h * h / 2.0;
                let end = from[usize::from(b.ahead)] + b.stiff + w[1].at;
                let along = up * end - about;
                if b.ahead {
                    add([from[0], 0.0], [0.0, 0.0, up], [-along, 0.0, 0.0]);
                } else {
                    add([0.0, from[1]], [0.0, 0.0, up], [0.0, along, 0.0]);
                }
            }
        }
        sum
    }

    /// All the loads on the corners, about the middle.
    fn from_the_loads(f: &Frame, loads: &[Load; 4]) -> [f64; 6] {
        let mut on = [0.0; 6];
        for (c, l) in f.corners.iter().zip(loads) {
            for (i, v) in [l.force[0], l.force[1], l.down].into_iter().enumerate() {
                on[i] += v;
            }
            on[3] += l.moment[0] - c.at[1] * l.down;
            on[4] += l.moment[1] + c.at[0] * l.down;
            on[5] += l.moment[2] + c.at[0] * l.force[1] - c.at[1] * l.force[0];
        }
        on
    }

    /// Two parts of its bed all but on each other, with nothing changing
    /// between them, leave every value as it is; so does a strip under the
    /// beam's end too narrow to be an element.
    #[test]
    fn parts_of_the_bed_close_together_change_nothing() {
        let bed = free(4e8, 30e3);
        let of = |cuts: &[f64], none_to: f64| {
            let mut f = frame([3e8, 2e8], 5e7, 1.4e10, bed);
            for b in &mut f.beams {
                b.beds = (cuts.windows(2))
                    .map(|w| Bed {
                        from: w[0],
                        to: w[1],
                        springs: if w[1] <= none_to { 0.0 } else { bed.springs },
                        ..bed
                    })
                    .collect();
            }
            let s = f.solve(&tipping(500e3, 900e3), Base::Slides).unwrap();
            let on = &s.beams[0].stations;
            let most = |g: fn(&Station) -> f64| on.iter().map(|s| g(s).abs()).fold(0.0, f64::max);
            [
                s.corners[0].movement[2],
                s.corners[1].movement[2],
                s.corners[1].load.down,
                most(|s| s.moment),
                most(|s| s.shear),
                most(|s| s.settles),
            ]
        };
        let whole = of(&[0.0, bed.to], 0.0);
        let mut worst = 0.0_f64;
        for thick in [1e-2, 1e-3, 3e-4, 1e-4, 1e-5, 1e-6, 1e-8, 1e-10] {
            for at in [0.0, 1.3, bed.to - thick] {
                let mut cuts = vec![0.0, at, at + thick, bed.to];
                cuts.dedup();
                for (a, b) in of(&cuts, 0.0).iter().zip(whole) {
                    worst = worst.max((a / b - 1.0).abs());
                }
            }
            // (A millimetre without ground is a millimetre without ground.)
            if thick < 5e-3 {
                for (a, b) in of(&[0.0, thick, bed.to], thick).iter().zip(whole) {
                    worst = worst.max((a / b - 1.0).abs() - thick);
                }
            }
        }
        println!("frame: {worst:.1e}");
        assert!(worst < 1e-3, "{worst}");
    }

    /// One of four pressed with more than its ground carries, the bases as
    /// good as free to tilt: statics alone says what the others get. The four
    /// upright forces have to give the loads' sum and moments, so what one has
    /// less (X) its neighbours have more, and the one across less.
    #[test]
    fn what_the_ground_does_not_carry_goes_round_the_frame() {
        let mut f = frame([4e8; 2], 1e-3, 5e9, free(0.0, 0.0));
        for c in &mut f.corners {
            c.turning = [1.0; 2];
        }
        let loads = [300e3, 900e3, 300e3, 600e3].map(|down| Load {
            down,
            ..Load::default()
        });
        let of = |f: &Frame| f.solve(&loads, Base::Holds).unwrap();
        let elastic = of(&f);
        assert!(elastic.corners[1].load.down > 600e3);
        // (More than it is asked for: nothing changes, to the last digit.)
        f.corners[1].carries = 900e3;
        assert_eq!(of(&f), elastic);
        f.corners[1].carries = 500e3;
        let s = of(&f);
        let took = s.corners[1].load.down;
        let on = s.corners[1].movement[2] - 500e3 / 2.0e8;
        assert!(on > 0.0, "{on}");
        near(took, 500e3 + HARDENS * 2.0e8 * on, 1.0);
        let x = 900e3 - took;
        for (c, v) in [(0, 300e3 + x), (2, 300e3 + x), (3, 600e3 - x)] {
            near(s.corners[c].load.down, v, 100.0);
        }
        let bends = |s: &Solved| {
            (s.beams.iter().flat_map(|b| &b.stations)).fold(0.0, |a: f64, s| a.max(s.moment.abs()))
        };
        assert!(bends(&s) > 1.1 * bends(&elastic));
    }

    /// Without beams worth the name every corner keeps its own load.
    #[test]
    fn beams_without_stiffness_leave_every_corner_its_load() {
        let f = frame([1e-6; 2], 1e-6, 1e-6, free(0.0, 0.0));
        let loads: [Load; 4] = std::array::from_fn(|k| {
            let v = [200e3, -350e3, 700e3, 90e3][k];
            Load {
                force: [12e3 + v / 40.0, -8e3],
                down: v,
                moment: [15e3, -v.abs() / 20.0, 0.0],
            }
        });
        for base in [Base::Slides, Base::Holds] {
            let s = f.solve(&loads, base).unwrap();
            for (c, l) in s.corners.iter().zip(&loads) {
                for (a, b) in [
                    (c.load.down, l.down),
                    (c.load.force[0], l.force[0]),
                    (c.load.moment[0], l.moment[0]),
                    (c.load.moment[1], l.moment[1]),
                ] {
                    near(a, b, 1e-7 * 700e3);
                }
            }
        }
    }

    /// The closed form of a tower that tips square to a side, its beams
    /// clear of the ground (docs/theory/foundations.md): V = 2 b d /
    /// (1 + b l² / 2 K_t), A = K d + V, turn = V l / 2 K_t, M = V c / 2 at
    /// the pad's face, b = 12 EI / c³.
    #[test]
    fn a_tower_that_tips_by_hand() {
        let (ei, c) = (4.0e8, L - SIDE);
        // (Up and down differ by what presses on all, so that no base gapes.)
        let f = frame([ei, 3e8], 1e7, 1e9, free(0.0, 0.0));
        let (up, down) = (100e3, 500e3);
        let s = f.solve(&tipping(up, down), Base::Holds).unwrap();
        let (k, kt) = (2.0e8, 1.8e8);
        let b = 12.0 * ei / c.powi(3);
        // V = r d, and d = A / (K + r).
        let r = 2.0 * b / (1.0 + b * L * L / (2.0 * kt));
        let a = (up + down) / 2.0;
        let d = a / (k + r);
        let v = r * d;
        near(s.corners[1].load.down, (down - up) / 2.0 + a - v, 1.0);
        near(s.corners[0].load.down, (down - up) / 2.0 - a + v, 1.0);
        let middle = (down - up) / 2.0 / k;
        near(s.corners[1].movement[2], middle + d, 1e-10);
        near(s.corners[1].movement[4], v * L / (2.0 * kt), 1e-10);
        let along = &s.beams[0].stations;
        near(along[0].moment.abs(), v * c / 2.0, 2.0);
        near(along[0].moment + along.last().unwrap().moment, 0.0, 1e-3);
        near(along[0].shear.abs(), v, 1.0);
        // The beams square to that carry nothing.
        for b in [1, 3] {
            let forces = &s.beams[b];
            assert!(forces.stations.iter().all(|s| s.moment.abs() < 1e-3));
            near(forces.twist, 0.0, 1e-3);
        }
    }

    /// Beams as stiff as can be: one body that tips on four pads,
    /// A = d (K + 4 K_t / l²).
    #[test]
    fn endless_stiffness_is_one_body() {
        let f = frame([1e14; 2], 1e14, 1e14, free(0.0, 0.0));
        let s = f.solve(&tipping(100e3, 500e3), Base::Holds).unwrap();
        let d = 300e3 / (2.0e8 + 4.0 * 1.8e8 / (L * L));
        near(s.corners[1].movement[2], 1e-3 + d, 1e-7);
        for c in &s.corners {
            near(c.movement[4], 2.0 * d / L, 1e-7);
        }
        // One of four pressed alone: the plane of a stiff body.
        let mut loads = [Load::default(); 4];
        loads[2].down = 400e3;
        let s = f.solve(&loads, Base::Holds).unwrap();
        let w = |k: usize| s.corners[k].movement[2];
        near(w(0) + w(2), w(1) + w(3), 1e-7);
    }

    /// Whatever the loads, what the ground gives holds them and the weights.
    #[test]
    fn forces_and_moments_balance() {
        let mut random = 7_u64;
        let mut next = |most: f64| {
            random = random
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            #[allow(clippy::cast_precision_loss)]
            let x = (random >> 11) as f64 / (1_u64 << 53) as f64;
            (2.0 * x - 1.0) * most
        };
        let (mut held, mut lifted) = (0, 0);
        for k in 0..400 {
            let on_ground = k % 2 == 0;
            let bed = free(if on_ground { 3e7 } else { 0.0 }, 25e3);
            let stiff = 10f64.powf(8.0 + next(1.0));
            let mut f = frame([stiff, 0.6 * stiff], 0.2 * stiff, 1.4e10, bed);
            for c in &mut f.corners {
                if k % 3 == 0 {
                    c.pulled = Pulled::Measured;
                }
                if !on_ground {
                    c.weight += 2.0 * 25e3 * (L - SIDE) / 2.0;
                    c.holds += 2.0 * 25e3 * (L - SIDE) / 2.0;
                }
            }
            let loads: [Load; 4] = std::array::from_fn(|_| Load {
                force: [next(80e3), next(80e3)],
                down: 150e3 + next(900e3),
                moment: [next(300e3), next(300e3), next(10e3)],
            });
            let base = if k % 4 < 2 { Base::Slides } else { Base::Holds };
            let s = match f.solve(&loads, base) {
                Ok(s) => s,
                Err(why) => {
                    // Only where next to nothing is left on the ground.
                    assert!(why.contains("lifts off"), "{k}: {why}");
                    assert!(!why.contains(": 0 of"), "{k}: {why}");
                    lifted += 1;
                    continue;
                }
            };
            held += 1;
            let mut on = from_the_loads(&f, &loads);
            // (What hangs on the beams is in the corners' weights.)
            let lies = if on_ground {
                4.0 * 25e3 * (L - SIDE)
            } else {
                0.0
            };
            on[2] += lies;
            let from = from_the_ground(&f, &s);
            for i in 0..6 {
                near(from[i], on[i], 5.0);
            }
        }
        assert!(held > 390 && lifted > 0, "{held} held, {lifted} not");
    }

    /// Pads of 3.2 m in gravel, 6 m apart, each tied to the next by beams 1.3 m
    /// high: ground soft or three times as stiff, water high or low.
    fn pads_in_gravel(stiff: [bool; 4], high: [bool; 4], beams: [&[(f64, f64)]; 4]) -> Frame {
        let at = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]];
        let ends = [
            ([0, 1], false),
            ([1, 2], true),
            ([3, 2], false),
            ([0, 3], true),
        ];
        let corner = |k: usize| {
            let by = if stiff[k] { 3.0 } else { 1.0 };
            let (weight, holds) = if high[k] {
                (299e3, 440e3)
            } else {
                (413e3, 606e3)
            };
            Corner {
                at: at[k],
                sides: [3.2; 2],
                upright: 1.410_612e8 * by,
                turning: [3.343_673e8 * by; 2],
                weight,
                holds,
                carries: f64::INFINITY,
                depth: 2.5,
                pulled: if stiff[k] {
                    Pulled::AsPressed
                } else {
                    Pulled::Measured
                },
                rough: 0.6494,
                along: [1.236_975e8 * by; 2],
            }
        };
        // (What hangs over the pads, and between them the half at either end.)
        let over = |high: bool| if high { 1014.0 } else { 1714.0 };
        let between = |k: usize| if high[k] { 11_140.0 } else { 16_524.0 };
        let beam = |k: usize| {
            let ([a, b], ahead) = ends[k];
            let mut from = 0.0;
            let springs = beams[k];
            let parts = [
                (1.25, 0.0, over(high[a])),
                (2.65, springs[0].0, between(a)),
                (4.05, springs[0].1, between(b)),
                (5.3, 0.0, over(high[b])),
            ];
            Beam {
                ends: [a, b],
                ahead,
                stiff: 0.35,
                height: 1.3,
                beds: (parts.into_iter())
                    .map(|(to, springs, weight)| Bed {
                        from: std::mem::replace(&mut from, to),
                        to,
                        springs,
                        weight,
                    })
                    .collect(),
                differ: high[a] != high[b] || stiff[a] != stiff[b],
                bending: [2.56e8, 1e8],
                axial: 4.8e9,
                twist: 0.0,
            }
        };
        Frame {
            corners: std::array::from_fn(corner),
            beams: (0..4).map(beam).collect(),
        }
    }

    /// What the loads are the ground is, and no base holds more by friction.
    fn is_carried(frame: &Frame, loads: &[Load; 4], s: &Solved) {
        // (What hangs on a beam is in the corners' weights, as if it were there.)
        let mut on = from_the_loads(frame, loads);
        for b in &frame.beams {
            let there: f64 = (b.beds.iter())
                .filter(|b| b.springs == 0.0)
                .map(|p| {
                    let middle = f64::midpoint(p.from, p.to) - b.length() / 2.0;
                    p.weight * (p.to - p.from) * middle
                })
                .sum();
            let [first, last] = b.hangs();
            let off = there - (last - first) * (b.length() / 2.0 + b.stiff);
            if b.ahead {
                on[3] -= off;
            } else {
                on[4] += off;
            }
        }
        for (g, w) in from_the_ground(frame, s).iter().zip(on) {
            near(*g, w, 2.0);
        }
        for (c, share) in frame.corners.iter().zip(&s.corners) {
            let presses = (c.weight + share.load.down).max(0.0);
            let [x, y] = share.load.force;
            assert!(x.hypot(y) <= c.rough * presses * (1.0 + 1e-6) + 1.0);
        }
    }

    /// `down`, `force` right and ahead, `moment` about right and ahead.
    fn foot(force: [f64; 2], down: f64, [x, y]: [f64; 2]) -> Load {
        Load {
            force,
            down,
            moment: [x, y, 0.0],
        }
    }

    /// Beams as wide as the feet nearly touch between them: 0.3 and
    /// 0.1 m free, 3 m wide, the frame pushed along while it slides. So stiff
    /// that the last digit of its movement alone is worth more than the
    /// unbalance asked for. It moves as one body, by hand (the loads do not warp
    /// it: beams without a twist would let it).
    #[test]
    fn beams_with_hardly_a_length_come_to_rest() {
        assert!(NOT_SETTLED.contains(STIFFER));
        for free in [0.3, 0.1] {
            let mut f = frame(
                [6.5e9, 6.0e10],
                0.0,
                9.0e10,
                Bed {
                    from: 0.0,
                    to: free,
                    springs: 0.0,
                    weight: 0.0,
                },
            );
            for b in &mut f.beams {
                b.stiff = (L - free) / 2.0;
            }
            let loads = [200e3, 500e3, 600e3, 300e3].map(|down| Load {
                force: [60e3, 25e3],
                down,
                ..Load::default()
            });
            let s = f
                .solve(&loads, Base::Slides)
                .unwrap_or_else(|e| panic!("{free}: {e}"));
            // Settles by the mean, tips by the moments about the middle.
            let h = L / 2.0;
            let (k, turns) = (2.0e8, 1.8e8);
            let all: f64 = loads.iter().map(|l| l.down).sum();
            let about = |i: usize| -> f64 {
                f.corners
                    .iter()
                    .zip(&loads)
                    .map(|(c, l)| c.at[i] * l.down)
                    .sum()
            };
            let stiff = 4.0 * (k * h * h + turns);
            for (c, is) in f.corners.iter().zip(&s.corners) {
                let down = all / 4.0 / k + (0..2).map(|i| about(i) / stiff * c.at[i]).sum::<f64>();
                near(is.load.down, k * down, 2e-3 * all);
            }
            let sum: f64 = s.corners.iter().map(|c| c.load.down).sum();
            near(sum, all, 1e-4 * all);
        }
    }

    /// A leg pulled nearly out: the base there presses with next to nothing, and
    /// friction and the moment it holds go with that. Neither Newton's steps from
    /// the start nor turns find that; growing loads do.
    #[test]
    fn a_base_about_to_leave_the_ground_comes_to_rest_too() {
        let hangs: [&[(f64, f64)]; 4] = [&[(0.0, 0.0)]; 4];
        let mut frame = pads_in_gravel(
            [true, false, false, false],
            [true, false, false, false],
            hangs,
        );
        let own = [365_956.0, 479_885.0, 479_885.0, 479_885.0];
        for (c, w) in frame.corners.iter_mut().zip(own) {
            c.holds += w - c.weight;
            c.weight = w;
        }
        // The pull on the first foot, a little more and a little less of it.
        for pull in [-360_900.0, -360_000.0, -355_000.0, -350_000.0, -365_000.0] {
            let loads = [
                foot([3220.7, 6717.7], pull, [-18_809.4, 9018.0]),
                foot([11_753.7, -1838.1], 150_812.3, [5146.7, 32_910.4]),
                foot([9522.0, 4440.6], 506_405.0, [-12_433.6, 26_661.7]),
                foot([13_090.8, 14_936.8], -5307.2, [-41_823.0, 36_654.1]),
            ];
            let s = (frame.solve(&loads, Base::Holds)).unwrap_or_else(|e| panic!("{pull}: {e}"));
            is_carried(&frame, &loads, &s);
        }
    }

    /// A base that lets go at once as the loads grow: at 99.97 % of them it still
    /// presses with 15 kN, at all of them with nothing. Found from beyond.
    #[test]
    fn a_base_that_lets_go_at_once_comes_to_rest_too() {
        let (stiff, soft) = (2.2e8, 7.4e7);
        let frame = pads_in_gravel(
            [true, true, true, false],
            [false, false, true, false],
            [
                &[(stiff, stiff)],
                &[(stiff, stiff)],
                &[(soft, stiff)],
                &[(stiff, soft)],
            ],
        );
        let loads = [
            foot(
                [-19_233.197, 13_476.142],
                199_049.707,
                [-37_733.196, -53_852.953],
            ),
            foot(
                [-16_485.117, -3677.900],
                -434_815.978,
                [10_298.121, -46_158.328],
            ),
            foot([-8827.582, 3098.258], -23_621.487, [-8675.122, -24_717.229]),
            foot(
                [-17_746.427, 16_683.209],
                610_244.197,
                [-46_712.986, -49_689.997],
            ),
        ];
        let s = frame.solve(&loads, Base::Holds).unwrap();
        // (The two beams beside it lie on the ground: only what is held sideways.)
        assert!(frame.corners[1].weight + s.corners[1].load.down < 1.0);
    }

    /// Two feet of one side pulled: what they carry at most is their hold and what
    /// tips the other two about their outer edge. Above it there is no equilibrium,
    /// and the result names the share of the loads up to which there is.
    #[test]
    fn without_equilibrium_the_share_that_is_carried_is_named() {
        let frame = pads_in_gravel([false; 4], [false; 4], [&[(0.0, 0.0)]; 4]);
        let c = &frame.corners[0];
        // (The edge 1.6 m beyond the middle, the pulled feet 7.6 m from it.)
        let most = c.holds + c.weight * 1.6 / 7.6;
        let pulls = |p: f64| {
            let up = |down| foot([0.0; 2], down, [0.0; 2]);
            [up(-p), up(0.0), up(0.0), up(-p)]
        };
        assert!(frame.solve(&pulls(0.97 * most), Base::Holds).is_ok());
        let why = frame.solve(&pulls(1.25 * most), Base::Holds).unwrap_err();
        let named = why
            .split("found up to ")
            .nth(1)
            .and_then(|t| t.split(' ').next());
        let named: f64 = named.unwrap_or_else(|| panic!("{why}")).parse().unwrap();
        assert!((78.0..=80.0).contains(&named), "{why}");
    }

    /// Beams whose one half lies on ground and whose other hangs, another
    /// ground under every corner: all of it in equilibrium. Two halves alike
    /// are the beam in one piece.
    #[test]
    fn two_halves_on_their_own_ground() {
        let half = (L - SIDE) / 2.0;
        let bed = |from: f64, springs: f64, weight: f64| Bed {
            from,
            to: from + half,
            springs,
            weight,
        };
        let loads: [Load; 4] = std::array::from_fn(|k| Load {
            force: [[40e3, -5e3, 12e3, 0.0][k], [3e3, 25e3, 0.0, -9e3][k]],
            down: [-300e3, 500e3, 900e3, 100e3][k],
            moment: [[60e3, 0.0, -20e3, 5e3][k], [0.0, 80e3, 30e3, 0.0][k], 0.0],
        });
        let whole = frame([3e8, 2e8], 5e7, 1.4e10, free(3e7, 25e3));
        let mut cut = whole.clone();
        for b in &mut cut.beams {
            b.beds = vec![bed(0.0, 3e7, 25e3), bed(half, 3e7, 25e3)];
            b.differ = true;
        }
        let mut other = whole.clone();
        for (k, c) in other.corners.iter_mut().enumerate() {
            c.upright *= [1.0, 0.3, 0.6, 1.5][k];
            c.turning = c.turning.map(|t| t * [1.0, 0.3, 0.6, 1.5][k]);
        }
        for b in &mut other.beams {
            b.beds = vec![bed(0.0, 3e7, 25e3), bed(half, 0.0, 18e3)];
            b.differ = true;
        }
        for base in [Base::Slides, Base::Holds] {
            let [a, b] = [&whole, &cut].map(|f| f.solve(&loads, base).unwrap());
            for (a, b) in a.corners.iter().zip(&b.corners) {
                near(a.load.down, b.load.down, 1e-3);
                near(a.movement[4], b.movement[4], 1e-11);
            }
            let s = other.solve(&loads, base).unwrap();
            let mut on = [0.0; 6];
            let mut add = |at: [f64; 2], down: f64| {
                on[2] += down;
                on[3] -= at[1] * down;
                on[4] += at[0] * down;
            };
            for (c, l) in other.corners.iter().zip(&loads) {
                add(c.at, l.down);
            }
            for b in &other.beams {
                let from = other.corners[b.ends[0]].at;
                for part in &b.beds {
                    let weight = part.weight * (part.to - part.from);
                    let mut at = from;
                    at[usize::from(b.ahead)] += b.stiff + 0.5 * (part.from + part.to);
                    add(at, weight);
                }
                // (What hangs is in the corners' weights already.)
                for (c, w) in b.ends.into_iter().zip(b.hangs()) {
                    add(other.corners[c].at, -w);
                }
            }
            for l in &loads {
                on[3] += l.moment[0];
                on[4] += l.moment[1];
            }
            let from = from_the_ground(&other, &s);
            for i in 2..5 {
                near(from[i], on[i], 5.0);
            }
        }
    }

    /// Turned by a quarter, everything turns with it.
    #[test]
    fn a_quarter_turn_changes_nothing() {
        let bed = free(3e7, 25e3);
        let f = frame([3e8, 2e8], 5e7, 1.4e10, bed);
        let loads: [Load; 4] = std::array::from_fn(|k| Load {
            force: [[40e3, -5e3, 12e3, 0.0][k], [3e3, 25e3, 0.0, -9e3][k]],
            down: [-300e3, 500e3, 900e3, 100e3][k],
            moment: [
                [60e3, 0.0, -20e3, 5e3][k],
                [0.0, 80e3, 30e3, 0.0][k],
                [2e3, 0.0, 0.0, -4e3][k],
            ],
        });
        // Corner k goes to where k + 1 is: (x, y) → (−y, x).
        let mut turned = [Load::default(); 4];
        for (k, l) in loads.iter().enumerate() {
            turned[(k + 1) % 4] = Load {
                force: [-l.force[1], l.force[0]],
                down: l.down,
                moment: [-l.moment[1], l.moment[0], l.moment[2]],
            };
        }
        for base in [Base::Slides, Base::Holds] {
            let (a, b) = (f.solve(&loads, base), f.solve(&turned, base));
            let (a, b) = (a.unwrap(), b.unwrap());
            for k in 0..4 {
                let (p, q) = (&a.corners[k], &b.corners[(k + 1) % 4]);
                near(p.load.down, q.load.down, 1.0);
                near(p.load.moment[0], q.load.moment[1], 1.0);
                near(p.load.moment[1], -q.load.moment[0], 1.0);
                near(p.movement[2], q.movement[2], 1e-9);
            }
            // The beam ahead on the right was the one behind.
            let most = |s: &Forces| s.stations.iter().map(|s| s.moment).fold(0.0, f64::max);
            near(most(&a.beams[0]), most(&b.beams[1]), 1.0);
            near(most(&a.beams[1]), most(&b.beams[2]), 1.0);
            near(a.beams[0].axial, b.beams[1].axial, 1.0);
            near(a.beams[0].twist.abs(), b.beams[1].twist.abs(), 1.0);
        }
    }

    /// A beam held a little up at both ends lies on the ground in between,
    /// and what hangs free near the ends bends as by hand: with the ground
    /// far stiffer than the beam, a stretch a off the ground with one end
    /// lifted by u and held level is u = w a⁴ / 72 EI, its shear at that
    /// end 2 w a / 3 (moment and slope 0 where it comes down).
    #[test]
    fn a_beam_that_lifts_off_hangs_by_hand() {
        let (ei, w, long) = (2e8, 30e3, 30.0);
        let beam = Beam {
            ends: [0, 1],
            ahead: false,
            stiff: 0.0,
            height: 0.0,
            beds: vec![Bed {
                from: 0.0,
                to: long,
                springs: 1e12,
                weight: w,
            }],
            differ: false,
            bending: [ei; 2],
            axial: 1.0,
            twist: 1.0,
        };
        let mut u = Upright::new(&beam, Fine::RULE).unwrap();
        let a: f64 = 6.0;
        let lift = w * a.powi(4) / (72.0 * ei);
        let (f, _) = u.hold(&SVector::from([-lift, 0.0, -lift, 0.0])).unwrap();
        near(f[0], -2.0 * w * a / 3.0, 0.03 * w * a);
        near(f[2], f[0], 1.0);
        let on = u.stations([0.0; 2]);
        let first = on.iter().find(|s| s.presses > 0.0).unwrap();
        near(first.at, a, 0.2);
        // Pressed again it is the beam on springs it was.
        let (f, _) = u.hold(&SVector::zeros()).unwrap();
        near(f[0], 0.0, 1e-3);
    }

    /// Its own weight on a beam held at both ends, w a² / 12 there and, the
    /// other way, w a² / 24 in the middle, where the shear is zero: in one
    /// element, in three, and with one end let down until the largest moment
    /// lies off the middle. Then on the ground, one end pressed down: the
    /// shear is largest where the beam lies as it did before.
    #[test]
    fn the_largest_moment_lies_between_two_nodes_too() {
        let (ei, w, a): (f64, f64, f64) = (2e7, 12e3, 3.0);
        let beam = |springs| Beam {
            ends: [0, 1],
            ahead: false,
            stiff: 0.0,
            height: 0.0,
            beds: vec![Bed {
                from: 0.0,
                to: a,
                springs,
                weight: w,
            }],
            differ: false,
            bending: [ei; 2],
            axial: 1.0,
            twist: 1.0,
        };
        let in_parts = |n: f64, springs, ends: [f64; 4]| {
            let fine = Fine {
                times: n / FEWEST,
                near: 1.0,
            };
            let mut u = Upright::new(&beam(springs), fine).unwrap();
            u.hold(&SVector::from(ends)).unwrap();
            u.stations([0.0; 2])
        };
        let most = |all: &[Station], of: fn(&Station) -> f64| {
            (all.iter())
                .max_by(|a, b| of(a).total_cmp(&of(b)))
                .copied()
                .unwrap()
        };
        for (n, let_down) in [
            (1.0, 0.0),
            (3.0, 0.0),
            (1.0, 2e-4),
            (5.0, 2e-4),
            (4.0, -1e-4),
        ] {
            let all = in_parts(n, 0.0, [0.0, 0.0, let_down, 0.0]);
            // With one end let down: 6 EI d / a² at the ends, and the shear
            // 12 EI d / a³ all along.
            let (more, along) = (
                6.0 * ei * let_down / (a * a),
                12.0 * ei * let_down / a.powi(3),
            );
            let at_zero = a / 2.0 + along / w;
            let first = -w * a * a / 12.0 - more;
            let by_hand = first + w * at_zero * at_zero / 2.0;
            let s = most(&all, |s| s.moment);
            near(s.at, at_zero, 1e-6);
            near(s.moment, by_hand, 1e-6 * w * a * a);
            near(
                most(&all, |s| -s.moment).moment,
                -w * a * a / 12.0 - more.abs(),
                1e-3,
            );
            assert!(all.windows(2).all(|w| w[0].at < w[1].at));
        }
        // A long beam on springs, its end pressed down by d and level: v = d
        // e^(−bx) (cos bx + sin bx) is 0 at bx = 3π/4; the shear there −4 EI
        // b³ d e^(−3π/4) cos(3π/4), the other way from its end's.
        let (d, springs) = (1e-4, 4.0 * ei * (12.0 / a).powi(4));
        let b: f64 = 12.0 / a;
        let at = 0.75 * std::f64::consts::PI / b;
        let by_hand = -4.0 * ei * b.powi(3) * d * (-b * at).exp() * (b * at).cos();
        // (The ground presses all along: its weight is enough.)
        let mut heavy = beam(springs);
        heavy.beds[0].weight = 2.0 * springs * d;
        let mut u = Upright::new(&heavy, Fine::RULE).unwrap();
        u.hold(&SVector::from([d, 0.0, 0.0, 0.0])).unwrap();
        let all = u.stations([0.0; 2]);
        let (one, other) = (most(&all, |s| s.shear), most(&all, |s| -s.shear));
        let s = if one.at == 0.0 { other } else { one };
        near(s.at, at, 1e-3);
        near(s.shear.abs(), by_hand.abs(), 1e-3 * by_hand.abs());
        assert_eq!(s.presses, heavy.beds[0].weight + springs * s.settles);
    }

    /// A pad tipped until it gapes, against the group's own solution on the
    /// same springs.
    #[test]
    fn a_corner_gapes_as_a_pad_does() {
        let k = 3e7;
        let sides = [2.0, 3.0];
        let area = 6.0;
        let c = Corner {
            sides,
            upright: k * area,
            turning: sides.map(|s| k * area * s * s / 12.0),
            weight: 0.0,
            ..corner([0.0; 2])
        };
        let g = crate::group::Group {
            piles: Vec::new(),
            bed: Some(crate::group::Bed {
                outline: c.outline().to_vec(),
                modulus: k,
            }),
        };
        let load = crate::group::Load {
            down: 500e3,
            moment: [-300e3, 250e3, 0.0],
            ..Default::default()
        };
        let s = g.solve(&load, crate::group::Base::Holds).unwrap();
        let tips = [s.movement[4], -s.movement[3]];
        let a = c.answer(500e3 / c.upright, tips, None);
        near(a.down, 500e3, 1e-3);
        near(a.moment[0], 250e3, 5.0);
        near(a.moment[1], 300e3, 5.0);
        // What it grows by, against small steps.
        let h = 1e-7;
        for j in 0..2 {
            let mut to = tips;
            to[j] += h;
            let b = c.answer(500e3 / c.upright, to, None);
            for i in 0..2 {
                let slope = (b.moment[i] - a.moment[i]) / h;
                near(a.grows[i + 1][j + 1], slope, 1e-4 * a.grows[1][1].abs());
            }
        }
        let b = c.answer(500e3 / c.upright + h, tips, None);
        let slope = (b.moment[0] - a.moment[0]) / h;
        near(a.grows[1][0], slope, 1e-3 * slope.abs());
    }
}
