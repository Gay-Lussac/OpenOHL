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
//! **Signs**: the force, the shift and the shear are positive to one side;
//! the moment and the lean are positive where they tip the head to that
//! side.

/// The fewest elements over the length.
const FEWEST: f64 = 10.0;
/// Elements over the length on which springs and beam share the work,
/// (EI/k)^¼.
const PER_LENGTH: f64 = 8.0;
/// The most elements of a stretch.
const MOST: f64 = 4000.0;
/// What of the loads may be left at the toe, where nothing holds the pole.
const LEFT: f64 = 1e-5;
/// Gauss points on 0 to 1 and their weights: exact to the seventh power, the
/// springs times two shapes.
const GAUSS: [(f64, f64); 4] = [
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
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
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

/// The pole solved for a force of 1 N and a moment of 1 N·m at its head.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved {
    /// The depths of the nodes, m.
    pub nodes: Vec<f64>,
    unit: [Vec<At>; 2],
    /// Per element the springs at its ends.
    springs: Vec<[f64; 2]>,
    down: f64,
}

type M4 = [[f64; 4]; 4];

/// An element of length `h`: the shapes are for the shift and its slope
/// (du/dz) at its top and underside.
fn element(h: f64, bending: [f64; 2], springs: [f64; 2], down: f64) -> M4 {
    let mut k = [[0.0; 4]; 4];
    for (s, w) in GAUSS {
        let (s2, s3) = (s * s, s * s * s);
        let n = [
            1.0 - 3.0 * s2 + 2.0 * s3,
            h * (s - 2.0 * s2 + s3),
            3.0 * s2 - 2.0 * s3,
            h * (s3 - s2),
        ];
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
        let ground = springs[0] + s * (springs[1] - springs[0]);
        for i in 0..4 {
            for j in 0..4 {
                k[i][j] += w * h * (ei * c[i] * c[j] + ground * n[i] * n[j] - down * d[i] * d[j]);
            }
        }
    }
    k
}

/// Solves K x = f for a symmetric matrix of half band width 3 (`k[i][j]` is
/// the entry of row i, column i − 3 + j), by Cholesky's method; none: it is
/// not positive definite, the pole does not stand.
fn solve_band(mut k: Vec<[f64; 4]>, mut f: Vec<[f64; 2]>) -> Option<Vec<[f64; 2]>> {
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
            x = [0, 1].map(|c| x[c] - k[i][3 + m - i] * f[m][c]);
        }
        f[i] = x.map(|v| v / k[i][3]);
    }
    for i in (0..n).rev() {
        let mut x = f[i];
        for m in i + 1..n.min(i + 4) {
            x = [0, 1].map(|c| x[c] - k[m][3 + i - m] * f[m][c]);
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

impl Beam {
    /// The pole under its push down, for any force and moment at its head;
    /// the error says why there is no answer.
    pub fn solve(&self) -> Result<Solved, String> {
        let length = self.stretches.last().map_or(0.0, |s| s.to);
        let mut nodes = vec![0.0];
        let mut parts: Vec<(M4, [f64; 2])> = Vec::new();
        for s in &self.stretches {
            let long = s.to - s.from;
            if long <= 0.0 {
                continue;
            }
            let shared =
                (s.bending[0].min(s.bending[1]) / s.springs[0].max(s.springs[1])).powf(0.25);
            let n = (long / length * FEWEST)
                .max(long / shared * PER_LENGTH)
                .ceil()
                .clamp(1.0, MOST);
            let h = long / n;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for e in 0..n as u32 {
                let ends = [f64::from(e) / n, f64::from(e + 1) / n];
                let of = |v: [f64; 2]| ends.map(|x| v[0] + x * (v[1] - v[0]));
                let springs = of(s.springs);
                parts.push((element(h, of(s.bending), springs, self.down), springs));
                nodes.push(s.from + ends[1] * long);
            }
        }
        let mut k = vec![[0.0; 4]; 2 * nodes.len()];
        for (e, (part, _)) in parts.iter().enumerate() {
            for i in 0..4 {
                for j in 0..=i {
                    k[2 * e + i][3 + j - i] += part[i][j];
                }
            }
        }
        let mut f = vec![[0.0; 2]; 2 * nodes.len()];
        // (The slope du/dz is the lean the other way round.)
        (f[0][0], f[1][1]) = (1.0, -1.0);
        let q = solve_band(k, f)
            .ok_or("the ground and the pole do not hold the push down: the pole buckles")?;
        let mut unit = [Vec::new(), Vec::new()];
        for (c, unit) in unit.iter_mut().enumerate() {
            let mut below = [0.0; 2];
            for n in 0..nodes.len() {
                let forces = |e: usize, i: usize| -> f64 {
                    (0..4).map(|j| parts[e].0[i][j] * q[2 * e + j][c]).sum()
                };
                // What the element below the node is pushed with; at the
                // toe what the one above is left with.
                let [shear, moment] = if n < parts.len() {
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
            let force = [1.0, 1.0 / length][c];
            let left = below[0].abs().max(below[1].abs() / length) / force;
            if left.is_nan() || left > LEFT {
                return Err(format!(
                    "the pole is too stiff or too soft against the ground to be calculated (a \
                     share of {left:.1e} of the loads is left at its toe)"
                ));
            }
        }
        Ok(Solved {
            nodes,
            unit,
            springs: parts.into_iter().map(|p| p.1).collect(),
            down: self.down,
        })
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
                a.shear + self.down * a.lean,
                b.shear + self.down * b.lean,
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
        // The inverse of [shift, lean] per [force, moment].
        let det = h.shift * m.lean - h.lean * m.shift;
        HeadStiffness {
            force_per_shift: m.lean / det,
            force_per_lean: -m.shift / det,
            moment_per_lean: h.shift / det,
        }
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
        assert!(e.unwrap_err().contains("buckles"));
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
                },
                Stretch {
                    from: free,
                    to: 40.0,
                    bending: [ei; 2],
                    springs: [k; 2],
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
}
