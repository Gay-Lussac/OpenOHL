// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a structure puts on its supports, for its foundations
//! (2026-12-22, in active development):
//!
//! - [`CaseResult::reaction_solves`]: a case solved in several ways (with
//!   and without the joint options, the estimated eccentricities, the foot
//!   movements) keeps the reactions of **each** solve. The results show one
//!   reaction per support, for the joint options component by component the
//!   larger in magnitude ([`crate::joint_envelope`]): no equilibrium, and a
//!   smaller uplift behind a larger push is lost. A foundation needs the
//!   feet of one solve together.
//! - [`GroundForces`]: the force and the moment at a pole's ground line as
//!   vectors, where the pole check gives the moment's size only.

use ohl_loads::pole::PoleCase;
use ohl_structures_fe::Pole;

use crate::{CaseResult, ReactionResult};

/// The reactions of one solve of a case: one equilibrium.
#[derive(Debug, Clone, PartialEq)]
pub struct SolveReactions {
    /// Which solve, in words ("without the joint options"); empty: the
    /// only one.
    pub solve: String,
    /// The reactions, on the structure.
    pub reactions: Vec<ReactionResult>,
}

impl CaseResult {
    /// The reactions of every solve of the case, each in equilibrium with
    /// [`CaseResult::load_sum`]. One solve: [`CaseResult::reactions`].
    pub fn reaction_solves(&self) -> Vec<SolveReactions> {
        if self.solves.is_empty() {
            vec![SolveReactions {
                solve: String::new(),
                reactions: self.reactions.clone(),
            }]
        } else {
            self.solves.clone()
        }
    }
}

/// The solves of two results of one case, told apart by `words` (of `a`
/// and of `b`), with what told their own solves apart.
pub(crate) fn solves_of_both(
    a: &CaseResult,
    b: &CaseResult,
    words: [&str; 2],
) -> Vec<SolveReactions> {
    [a, b]
        .into_iter()
        .zip(words)
        .flat_map(|(r, w)| {
            r.reaction_solves().into_iter().map(move |mut s| {
                s.solve = if s.solve.is_empty() {
                    w.to_owned()
                } else {
                    format!("{w}, {}", s.solve)
                };
                s
            })
        })
        .collect()
}

/// What a pole puts on its ground line in one load case, structure axes (x
/// right of the line, y ahead, z up), factored as the case.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundForces {
    /// The force, N: the loads, the wind on the shaft, its own weight and
    /// ice.
    pub force: [f64; 3],
    /// The moment about the ground line's centre, N·m, first order.
    pub moment: [f64; 3],
    /// Its bending (x, y) in balance with the pole bent under its loads,
    /// N·m (P-Delta; none: not computed).
    pub second_order: Option<[f64; 2]>,
    /// Its twist about the vertical with the pole bent under its loads, N·m
    /// (2026-12-24; none: not computed).
    pub twist: Option<f64>,
}

impl GroundForces {
    /// The moment with P-Delta, N·m: what the ground pushes back with.
    pub fn balanced_moment(&self) -> [f64; 3] {
        let [x, y] = self
            .second_order
            .unwrap_or([self.moment[0], self.moment[1]]);
        [x, y, self.twist.unwrap_or(self.moment[2])]
    }

    /// The moment a foundation is checked with, N·m: with P-Delta, or
    /// without it where the pole's bending under its loads makes it smaller
    /// (on the safe side, as the pole's own check); the larger twist of the
    /// bent and the straight pole beside it.
    pub fn design_moment(&self) -> [f64; 3] {
        let of = |m: [f64; 3]| m[0].hypot(m[1]);
        let balanced = self.balanced_moment();
        let [x, y, _] = if of(balanced) >= of(self.moment) {
            balanced
        } else {
            self.moment
        };
        let twist = if balanced[2].abs() > self.moment[2].abs() {
            balanced[2]
        } else {
            self.moment[2]
        };
        [x, y, twist]
    }
}

/// The pieces the wind on the shaft and its weight are summed over, as the
/// pole check's.
const PIECES: usize = 64;

/// The first-order force and moment at the ground line of `pole` under `on`:
/// the vectors whose size the pole check gives as `ground_moment` (tested
/// against it). Leaning on its base ([`PoleCase::lean`]), every load and
/// weight stands off the ground line by the lean times its height.
pub(crate) fn ground_forces(
    on: &PoleCase,
    pole: &Pole,
    second_order: Option<[f64; 2]>,
    twist: Option<f64>,
) -> GroundForces {
    let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
    let leans = on.lean != [0.0; 2];
    // What `p` turns about the ground line more, moved by the lean at `z`.
    let off = |m: &mut [f64; 3], z: f64, p: [f64; 3]| {
        let [x, y] = on.lean.map(|a| a * z);
        m[0] += y * p[2];
        m[1] -= x * p[2];
        m[2] += x * p[1] - y * p[0];
    };
    for l in &on.loads {
        let (r, p) = (l.point, l.force);
        if leans {
            off(&mut m, r[2], p);
        }
        for k in 0..3 {
            f[k] += p[k];
        }
        m[0] += r[1] * p[2] - r[2] * p[1] + l.moment[0];
        m[1] += r[2] * p[0] - r[0] * p[2] + l.moment[1];
        m[2] += r[0] * p[1] - r[1] * p[0] + l.moment[2];
    }
    // The wind on its width at each height, and its weight: the area of a
    // circle or a regular polygon of perimeter P and width D across its
    // flats is P·D/4, that of the hole in it smaller as the square.
    let iced = on.iced(pole) * pole.drag_factor();
    let dz = pole.height() / PIECES as f64;
    for k in 0..PIECES {
        let z = (k as f64 + 0.5) * dz;
        let d = pole.diameter_at(z);
        let q = [on.wind[0] * iced * d * dz, on.wind[1] * iced * d * dz];
        f[0] += q[0];
        f[1] += q[1];
        m[0] -= z * q[1];
        m[1] += z * q[0];
        let hole = pole.wall.map_or(0.0, |t| (1.0 - 2.0 * t / d).max(0.0));
        let area = pole.perimeter_at(z) * d / 4.0 * (1.0 - hole * hole);
        let weight = area * dz * pole.density * ohl_core::units::STANDARD_GRAVITY * on.self_weight;
        f[2] -= weight;
        if leans {
            off(&mut m, z, [q[0], q[1], -weight]);
        }
    }
    GroundForces {
        force: f,
        moment: m,
        second_order,
        // (A millionth of the bending is rounding.)
        twist: twist.filter(|t| (t - m[2]).abs() > 1e-6 * (m[0].hypot(m[1]) + 1.0)),
    }
}

/// A pole's bending stiffness E·I at its ground line, N·m²: with the width
/// D across, round or a regular polygon of n sides, I = P D³/64 · (1 +
/// tan²(π/n)/3) for the perimeter P, less the hole's.
pub(crate) fn ground_bending_stiffness(p: &Pole) -> Option<f64> {
    let d = p.ground_diameter;
    let corners = p
        .sides
        .map_or(0.0, |n| (std::f64::consts::PI / f64::from(n)).tan().powi(2));
    let hole = p.wall.map_or(0.0, |t| (1.0 - 2.0 * t / d).max(0.0));
    let i = p.perimeter_at(0.0) * d.powi(3) / 64.0 * (1.0 + corners / 3.0) * (1.0 - hole.powi(4));
    Some(p.elasticity? * i)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use ohl_structures_fe::PoleLoad;
    use ohl_structures_fe::pole::{
        PoleLoading, ShaftAnswer, ShaftCode, ShaftForces, ShaftInput, check_pole_cases,
    };

    use super::*;

    /// A code that keeps the forces it is asked about.
    struct Probe(RefCell<Option<ShaftForces>>);

    impl ShaftCode for Probe {
        fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
            assert_eq!(input.heights[0], 0.0);
            *self.0.borrow_mut() = Some(input.cases[0].forces[0]);
            Err("asked".into())
        }
    }

    /// The forces at the ground line are those the core's pole check takes
    /// there (their sizes: it has no vectors), on an invented tapered
    /// twelve-sided and a round tube with wind, ice, an offset load and a
    /// moment.
    #[test]
    fn the_ground_forces_are_the_pole_check_s() {
        for (sides, lean) in [
            (Some(12), [0.0; 2]),
            (None, [0.0; 2]),
            (Some(12), [0.01, -0.004]),
            (None, [-0.006, -0.002]),
        ] {
            let mut pole = Pole::parse(
                "id = \"p\"\nmaterial = \"steel\"\nlength = \"20 m\"\nembedment = \"0 m\"\n\
                 top_diameter = \"200 mm\"\nground_diameter = \"500 mm\"\nwall = \"8 mm\"\n\
                 yield = \"355 MPa\"\nelasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n\
                 drag = 1.3\n",
            )
            .unwrap();
            pole.sides = sides;
            let mut on = PoleCase::new(1.0, 1.1);
            on.wind = [700.0, -300.0];
            on.lean = lean;
            on.loads.push(PoleLoad {
                point: [1.5, 0.2, 18.0],
                force: [4e3, -2e3, -9e3],
                moment: [300.0, -200.0, 150.0],
            });
            on.put_ice(&pole, ohl_loads::pole::ShaftIce::PerMetre(80.0), 1.5);
            let budget = ohl_structures_fe::default_budget();
            let probe = Probe(RefCell::new(None));
            let _ = check_pole_cases(
                &pole,
                &[PoleLoading {
                    name: "c",
                    loads: &on.loads,
                    wind: on.wind.map(|w| w * on.iced(&pole)),
                    strength: 1.0,
                    self_weight: on.self_weight,
                    lean,
                }],
                false,
                &probe,
                &budget,
            );
            let core = probe.0.borrow().expect("asked with the forces");
            let g = ground_forces(&on, &pole, None, None);
            let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9 * b.abs(), "{a} {b}");
            near(-g.force[2], core.axial);
            near(g.force[0].hypot(g.force[1]), core.shear);
            near(g.moment[0].hypot(g.moment[1]), core.moment);
            // (The core leaves out what the lean adds to the torsion.)
            if lean == [0.0; 2] {
                near(g.moment[2], core.torsion);
            }
            // Turned the way the loads push.
            assert!(g.moment[1] > 0.0 && g.moment[0] > 0.0, "{g:?}");
        }
    }

    /// Bent sideways by a load on an arm, the pole has the pull across it
    /// beside its foot: the tip moves e·(sec kH − 1) = 0.259 m, k² = P/EI,
    /// and 5 kN there twist the foundation by 1.29 kN·m; straight, by none.
    #[test]
    fn a_bent_pole_twists_its_foundation() {
        let pole = Pole::parse(
            "id = \"p\"\nmaterial = \"steel\"\nlength = \"20 m\"\ntop_diameter = \"400 mm\"\n\
             ground_diameter = \"400 mm\"\nwall = \"8 mm\"\nmoment_capacity = \"150 kN m\"\n\
             elasticity = \"210 GPa\"\ndrag = 1.0\n",
        )
        .unwrap();
        let mut on = PoleCase::new(1.0, 1.0);
        for (x, force) in [(1.5, [0.0, 0.0, -30e3]), (0.0, [0.0, 5e3, 0.0])] {
            on.loads.push(PoleLoad {
                point: [x, 0.0, 20.0],
                force,
                moment: [0.0; 3],
            });
        }
        let ei = 210e9 * std::f64::consts::PI / 64.0 * (0.4_f64.powi(4) - 0.384_f64.powi(4));
        let tip = 1.5 * (1.0 / ((30e3 / ei).sqrt() * 20.0).cos() - 1.0);
        let budget = ohl_structures_fe::default_budget();
        let g = crate::giving::ground_leaning(&on, &pole, [0.0; 2], &budget).unwrap();
        assert_eq!(g.moment[2], 0.0);
        for m in [g.design_moment(), g.balanced_moment()] {
            assert!((m[2] / (5e3 * tip) - 1.0).abs() < 5e-3, "{m:?} {tip}");
        }
        // Where the bending takes some of the twist away the straight pole's
        // is kept for the foundation.
        let less = GroundForces {
            moment: [0.0, 0.0, -2e3],
            ..g
        };
        assert_eq!(less.design_moment()[2], -2e3);
        // In the plane of its loads: no twist, not a rounding's either.
        on.loads[1].force = [5e3, 0.0, 0.0];
        let g = crate::giving::ground_leaning(&on, &pole, [0.0; 2], &budget).unwrap();
        assert_eq!((g.twist, g.design_moment()[2]), (None, 0.0));
    }

    /// Against the second moment added up over the outline's triangles.
    #[test]
    fn the_bending_stiffness_of_a_round_and_a_twelve_sided_tube() {
        let outline = |d: f64, n: u32| -> f64 {
            // Width d across the flats: corners at d/2 / cos(π/n).
            let a = std::f64::consts::PI / f64::from(n);
            let r = d / 2.0 / a.cos();
            let at = |k: u32| (2.0 * a * f64::from(k)).sin_cos();
            (0..n)
                .map(|k| {
                    let ((y0, x0), (y1, x1)) = (at(k), at(k + 1));
                    r.powi(4) * (x0 * y1 - x1 * y0) * (y0 * y0 + y0 * y1 + y1 * y1) / 12.0
                })
                .sum()
        };
        let text = "id = \"p\"\nmaterial = \"steel\"\nlength = \"20 m\"\nembedment = \"0 m\"\n\
                    top_diameter = \"200 mm\"\nground_diameter = \"500 mm\"\nwall = \"8 mm\"\n\
                    yield = \"355 MPa\"\ndensity = \"7850 kg/m3\"\ndrag = 1.3\n";
        let mut pole = Pole::parse(text).unwrap();
        assert_eq!(ground_bending_stiffness(&pole), None);
        pole.elasticity = Some(210e9);
        for (sides, n) in [(Some(12), 12), (None, 100_000)] {
            pole.sides = sides;
            let ei = 210e9 * (outline(0.5, n) - outline(0.484, n));
            let got = ground_bending_stiffness(&pole).unwrap();
            assert!((got / ei - 1.0).abs() < 1e-6, "{sides:?}: {got} {ei}");
        }
    }
}
