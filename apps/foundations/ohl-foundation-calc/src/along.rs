// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The shear force and the bending moment in a pole or a block along its
//! depth: for its largest moment, and for a block's bars and links
//! ([`crate::sections`]).
//!
//! The published methods give the largest moment, where the shear is 0, in
//! ground that is one layer. Below it the ground pushes the foundation back,
//! and the shear there can be several times the force at the top. How much
//! depends on where the ground presses, so it is found for both ends of what
//! can be:
//!
//! - **on springs that never yield**: the ground presses by the shift at each
//!   depth ([`crate::springs`]);
//! - **with the ground at its limits**: it pushes one way with all it carries
//!   down to the depth the block turns about, and the other way below
//!   ([`crate::beam::Beam::holds`]), all of it in the proportion the load has
//!   to the one at which that gives way.
//!
//! Both are in equilibrium with the load at every depth, by themselves.

use crate::Input;
use crate::beam::{Beam, Head as Push};
use crate::methods::body;
use crate::result::{Kind, MethodResult, Turned};
use crate::site::Site;
use crate::springs::{Body, Load, State};

/// A block is cut into so many parts at least for its bars, and where moment
/// and shear are largest.
const PARTS: usize = 24;

/// And a pole or a block for its largest moment: what is missed between two
/// depths is below a ten-thousandth of it.
const FINE: usize = 240;

/// The forces in one depth below the surface counted on, both ways together.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slice {
    z: f64,
    shear: f64,
    moment: f64,
}

/// The depths from 0 to `depth` in `parts`, `more` among them.
fn depths(depth: f64, parts: usize, more: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut out: Vec<f64> = (0..=parts)
        .map(|k| depth * k as f64 / parts as f64)
        .chain(more.filter(|z| (0.0..=depth).contains(z)))
        .collect();
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    out
}

/// On springs that never yield, `state` theirs under the force `h` and the
/// moment `m` about x and y at the surface counted on.
fn on_springs(body: &Body, state: &State, [h, m]: [[f64; 2]; 2], parts: usize) -> Vec<Slice> {
    let presses = |k: usize, z: f64| -> [f64; 2] {
        let shift = state.shift(z);
        [0, 1].map(|i| body.sides[k].modulus(z) * shift[i] * body.push_width[i])
    };
    let borders = body.sides.iter().map(|s| s.to);
    let all = depths(body.depth, parts, borders);
    // The way the moment overturns: (my, −mx).
    let (mut v, mut turns) = (h, [m[1], -m[0]]);
    let mut out = vec![Slice {
        z: 0.0,
        shear: v[0].hypot(v[1]),
        moment: turns[0].hypot(turns[1]),
    }];
    for w in all.windows(2) {
        let (from, long) = (w[0], w[1] - w[0]);
        let mid = from + long / 2.0;
        let side = (body.sides.iter()).position(|s| mid >= s.from && mid <= s.to);
        // (The pressure is a square of the depth: Simpson's rule is exact.)
        let [a, b, c] = side.map_or([[0.0; 2]; 3], |k| [from, mid, w[1]].map(|z| presses(k, z)));
        for i in 0..2 {
            let sum = long / 6.0 * (a[i] + 4.0 * b[i] + c[i]);
            let about = long * long / 6.0 * (a[i] + 2.0 * b[i]);
            turns[i] += v[i] * long - about;
            v[i] -= sum;
        }
        out.push(Slice {
            z: w[1],
            shear: v[0].hypot(v[1]),
            moment: turns[0].hypot(turns[1]),
        });
    }
    out
}

/// With the ground at its limits; none where it does not hold the load.
fn at_its_limits(ground: &Beam, head: Push, parts: usize) -> Option<Vec<Slice>> {
    let (factor, about) = ground.gives_way(head)?;
    if factor < 1.0 {
        return None;
    }
    let borders = ground.stretches.iter().map(|s| s.to);
    let turned = ground.limits_down_to(about);
    let of = |z: f64| {
        let taken = ground.limits_down_to(z);
        let [force, first] = if z <= about {
            taken
        } else {
            [0, 1].map(|i| 2.0 * turned[i] - taken[i])
        };
        Slice {
            z,
            shear: (head.force - force / factor).abs(),
            moment: (head.moment + head.force * z - (z * force - first) / factor).abs(),
        }
    };
    let depth = ground.length();
    Some(
        depths(depth, parts, borders.chain([about]))
            .into_iter()
            .map(of)
            .collect(),
    )
}

/// The depths a block's bars are checked at, from what is in it `of` so many
/// parts: evenly, and where the finer ones have the most.
fn for_bars(of: impl Fn(usize) -> Option<Vec<Slice>>) -> Vec<Slice> {
    let (Some(mut out), Some(fine)) = (of(PARTS), of(FINE)) else {
        return Vec::new();
    };
    let by: [fn(&Slice) -> f64; 2] = [|s| s.moment, |s| s.shear];
    for of in by {
        out.extend(fine.iter().max_by(|a, b| of(a).total_cmp(&of(b))));
    }
    out.sort_by(|a, b| a.z.total_cmp(&b.z));
    out.dedup_by(|a, b| (a.z - b.z).abs() < 1e-9);
    out
}

/// The most a method's own ground has in the pole or block, by its formula
/// `largest` (depth, moment) for the force and the moment `h` and `m`, which
/// it holds `factor` times. The formula puts all the ground can carry near the
/// top. Under a load it holds easily the ground there does less, and the
/// moment lies deeper and is larger: here the ground presses everywhere in the
/// proportion of the load, which is the formula's moment for `factor` times
/// the load, over `factor`.
pub(crate) fn in_proportion(
    factor: f64,
    [h, m]: [f64; 2],
    largest: impl Fn(f64, f64) -> (f64, f64),
) -> (f64, f64) {
    if !factor.is_finite() || factor <= 1.0 {
        return largest(h, m);
    }
    let (depth, moment) = largest(factor * h, factor * m);
    (depth, moment / factor)
}

/// Raises the largest moment the ground's methods `all` found in a pole or
/// block to the one it has with each layer as it is, by both ways the ground
/// can press; and notes in the first of them that has an answer for a load
/// case what a block with bars has in it along its depth under that. Nothing
/// for another foundation, nor where the ground does not hold the load.
pub(crate) fn note(site: &Site, input: &Input, all: &mut [MethodResult]) {
    if !site.embedded && input.foundation.block.is_none() {
        return;
    }
    let bars = input.foundation.block.is_some() && input.foundation.inside_parts().cage.is_some();
    let body = body(site).ok();
    let ground = site.ground_beside().ok();
    for (k, c) in input.loads.cases.iter().enumerate() {
        let load = c.feet[site.index];
        let (demand, _) = site.demand(&load);
        let top = [[load.force[0], load.force[1]], site.moment_at(&load, 0.0)];
        let state = body.as_ref().and_then(|b| {
            let base = Load {
                force: top[0],
                down: demand.vertical + site.own_weight().ok()?,
                moment: site.moment_at(&load, site.depth),
            };
            b.solve(&base).ok()
        });
        let springs = |parts| Some(on_springs(body.as_ref()?, state.as_ref()?, top, parts));
        let limits = |parts| {
            let head = Push {
                force: demand.horizontal,
                moment: demand.moment,
            };
            at_its_limits(ground.as_ref()?, head, parts)
        };
        let given = |m: &MethodResult| m.cases.get(k).is_some_and(|c| c.value("M_max").is_some());
        if all.iter().any(given) {
            let most = [(springs(FINE), ON_SPRINGS), (limits(FINE), AT_LIMITS)]
                .into_iter()
                .flat_map(|(s, how)| s.into_iter().flatten().map(move |s| (s, how)))
                .max_by(|a, b| a.0.moment.total_cmp(&b.0.moment));
            if let Some((s, how)) = most {
                for c in all.iter_mut().filter_map(|m| m.cases.get_mut(k)) {
                    if c.raise_moment((s.z, s.moment)) {
                        c.notes.push(how.to_owned());
                    }
                }
            }
        }
        let gone = (all.iter().filter(|m| m.kind == Kind::Failure))
            .filter_map(|m| m.cases.get(k))
            .any(|c| c.no_resistance || c.ratio.is_some_and(|r| r > 1.0));
        if gone || !bars {
            continue;
        }
        let first = (all.iter_mut())
            .filter(|m| m.kind != Kind::Comparison)
            .find_map(|m| m.cases.get_mut(k));
        let Some(to) = first else { continue };
        to.turned.extend(
            (for_bars(springs).into_iter())
                .chain(for_bars(limits))
                .map(|s| Turned {
                    load,
                    moment: s.moment,
                    z: s.z,
                    shear: s.shear,
                }),
        );
    }
}

/// Which way the ground presses where the moment is largest.
const ON_SPRINGS: &str = "the largest moment is the one on springs that never yield, each layer \
                          with its own";
const AT_LIMITS: &str = "the largest moment is the one with each layer pressing in the \
                         proportion of the load to the one it gives way at";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beam::Stretch;
    use crate::springs::Side;

    fn near(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs().max(1.0), "{a} is not {b}");
    }

    /// 90 kN/m at each depth, 2 m deep, 60 kN at its top: it turns about z
    /// with 90·(2z − 2) = λ·60 and 90·(2 − z²) = 0·λ: z = √2, λ = 1.5·(√2 −
    /// 1)·2 = 1.2426. There the shear is λ⁻¹·90·√2 − 60 = 42.43 kN, 0 at the
    /// other end, as the moment is.
    #[test]
    fn ground_at_its_limits_by_hand() {
        let ground = Beam {
            stretches: vec![Stretch {
                from: 0.0,
                to: 2.0,
                bending: [1.0; 2],
                springs: [1.0; 2],
                limits: Some([90e3; 2]),
            }],
            down: 0.0,
        };
        let head = Push {
            force: 60e3,
            moment: 0.0,
        };
        let all = at_its_limits(&ground, head, PARTS).unwrap();
        let root = 2f64.sqrt();
        let factor = 90e3 * (2.0 * root - 2.0) / 60e3;
        let at = all.iter().find(|s| (s.z - root).abs() < 1e-6).unwrap();
        near(at.shear, 90e3 * root / factor - 60e3, 1e-9);
        near(at.moment, (90e3 / factor - 60e3 * root).abs(), 1e-6);
        let last = all.last().unwrap();
        assert!(last.shear < 1e-3 && last.moment < 1e-3, "{last:?}");
        assert!(
            at_its_limits(
                &ground,
                Push {
                    force: 80e3,
                    ..head
                },
                PARTS
            )
            .is_none()
        );
    }

    /// Even springs of 1 m and 10 MN/m³ over 2 m, no base, 60 kN at the top:
    /// the shift is F/(k·h)·(4 − 6·z/h), so p = 120·1000·… kN/m from 120 to
    /// −60: V = 60 − 120·z + 45·z², smallest where p = 0, at 4/3 m: −20 kN.
    #[test]
    fn springs_by_hand() {
        let body = Body {
            depth: 2.0,
            push_width: [1.0; 2],
            sides: vec![
                Side {
                    from: 0.0,
                    to: 0.7,
                    constant: 10e6,
                    growth: 0.0,
                },
                Side {
                    from: 0.7,
                    to: 2.0,
                    constant: 10e6,
                    growth: 0.0,
                },
            ],
            base: Vec::new(),
            base_modulus: 0.0,
        };
        let state = body
            .solve(&Load {
                force: [60e3, 0.0],
                down: 0.0,
                moment: [0.0, 120e3],
            })
            .unwrap();
        let all = on_springs(&body, &state, [[60e3, 0.0], [0.0; 2]], PARTS);
        for s in &all {
            let (z, v) = (s.z, 60.0 - 120.0 * s.z + 45.0 * s.z * s.z);
            near(s.shear, v.abs() * 1e3, 1e-9);
            let m = 60.0 * z - 60.0 * z * z + 15.0 * z.powi(3);
            near(s.moment, m.abs() * 1e3, 1e-9);
        }
        let most = (all.iter().filter(|s| s.z > 0.7)).map(|s| s.shear);
        near(most.fold(0.0, f64::max), 20e3, 1e-9);
    }

    /// What is missed between two depths, for poles and blocks in even and in
    /// growing ground, layers with a jump, and forces from the surface to far
    /// above it: hardly anything of the largest moment, nor of what the bars
    /// are checked for. Against depths 64 times as close.
    #[test]
    fn little_is_missed_between_two_depths() {
        let side = |from, to, constant, growth| Side {
            from,
            to,
            constant,
            growth,
        };
        let most = |all: &[Slice], of: fn(&Slice) -> f64| all.iter().map(of).fold(0.0, f64::max);
        let (mut off, mut worst) = ([0.0_f64; 3], [""; 3]);
        for (name, sides, limits) in [
            (
                "even",
                vec![side(0.0, 3.0, 20e6, 0.0)],
                vec![(0.0, 3.0, [90e3, 90e3])],
            ),
            (
                "growing",
                vec![side(0.0, 3.0, 0.0, 20e6)],
                vec![(0.0, 3.0, [0.0, 200e3])],
            ),
            (
                "thin hard layer",
                vec![
                    side(0.0, 0.51, 2e6, 0.0),
                    side(0.51, 0.56, 900e6, 0.0),
                    side(0.56, 3.0, 2e6, 1e6),
                ],
                vec![
                    (0.0, 0.51, [20e3, 20e3]),
                    (0.51, 0.56, [900e3, 900e3]),
                    (0.56, 3.0, [20e3, 60e3]),
                ],
            ),
            (
                "clay, nothing at its top",
                vec![side(0.0, 3.0, 20e6, 0.0)],
                vec![(0.0, 0.9, [0.0; 2]), (0.9, 3.0, [150e3; 2])],
            ),
        ] {
            let body = Body {
                depth: 3.0,
                push_width: [1.0; 2],
                sides,
                base: Vec::new(),
                base_modulus: 0.0,
            };
            let ground = Beam {
                stretches: (limits.iter())
                    .map(|(from, to, limits)| Stretch {
                        from: *from,
                        to: *to,
                        bending: [1.0; 2],
                        springs: [1.0; 2],
                        limits: Some(*limits),
                    })
                    .collect(),
                down: 0.0,
            };
            for arm in [0.0, 1.0, 4.0, 15.0] {
                let (h, m) = (1e3, 1e3 * arm);
                let load = Load {
                    force: [h, 0.0],
                    down: 0.0,
                    moment: [0.0, m + h * body.depth],
                };
                let state = body.solve(&load).unwrap();
                let springs = |n| on_springs(&body, &state, [[h, 0.0], [0.0, m]], n);
                let head = Push {
                    force: h,
                    moment: m,
                };
                let limits = |n| at_its_limits(&ground, head, n).unwrap();
                for of in [&springs as &dyn Fn(usize) -> Vec<Slice>, &limits] {
                    let best = of(64 * FINE);
                    let bars = for_bars(|n| Some(of(n)));
                    for (i, (seen, what)) in [
                        (&of(FINE), (|s| s.moment) as fn(&Slice) -> f64),
                        (&bars, |s| s.moment),
                        (&bars, |s| s.shear),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let less = 1.0 - most(seen, what) / most(&best, what);
                        if less > off[i] {
                            (off[i], worst[i]) = (less, name);
                        }
                    }
                }
            }
        }
        println!("missed between the depths: {off:?}, {worst:?}");
        assert!(off.iter().all(|o| *o < 1e-4), "{off:?}");
    }
}
