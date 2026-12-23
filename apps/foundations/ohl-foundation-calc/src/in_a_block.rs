// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The shear force and the bending moment in a block along its depth, for its
//! bars and links ([`crate::sections`]).
//!
//! The published methods give the largest moment, where the shear is 0. Below
//! it the ground pushes the block back, and the shear there can be several
//! times the force at the top. How much depends on where the ground presses,
//! so it is found for both ends of what can be:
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

/// A block is cut into so many parts at least.
const PARTS: usize = 24;

/// The forces in one depth below the surface counted on, both ways together.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slice {
    z: f64,
    shear: f64,
    moment: f64,
}

/// The depths from 0 to `depth`, `more` among them.
fn depths(depth: f64, more: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut out: Vec<f64> = (0..=PARTS)
        .map(|k| depth * k as f64 / PARTS as f64)
        .chain(more.filter(|z| (0.0..=depth).contains(z)))
        .collect();
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    out
}

/// On springs that never yield, `state` theirs under the force `h` and the
/// moment `m` about x and y at the surface counted on.
fn on_springs(body: &Body, state: &State, h: [f64; 2], m: [f64; 2]) -> Vec<Slice> {
    let presses = |k: usize, z: f64| -> [f64; 2] {
        let shift = state.shift(z);
        [0, 1].map(|i| body.sides[k].modulus(z) * shift[i] * body.push_width[i])
    };
    let borders = body.sides.iter().map(|s| s.to);
    let all = depths(body.depth, borders);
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
fn at_its_limits(ground: &Beam, head: Push) -> Option<Vec<Slice>> {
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
        depths(depth, borders.chain([about]))
            .into_iter()
            .map(of)
            .collect(),
    )
}

/// Notes in the first of the ground's methods `all` that has an answer for a
/// load case what a block with bars has in it along its depth under that.
/// Nothing for another foundation, and where the ground does not hold the
/// load.
pub(crate) fn note(site: &Site, input: &Input, all: &mut [MethodResult]) {
    if input.foundation.block.is_none() || input.foundation.inside_parts().cage.is_none() {
        return;
    }
    let body = body(site).ok();
    let ground = site.ground_beside().ok();
    for (k, c) in input.loads.cases.iter().enumerate() {
        let gone = (all.iter().filter(|m| m.kind == Kind::Failure))
            .filter_map(|m| m.cases.get(k))
            .any(|c| c.no_resistance || c.ratio.is_some_and(|r| r > 1.0));
        if gone {
            continue;
        }
        let load = c.feet[site.index];
        let (demand, _) = site.demand(&load);
        let springs = body.as_ref().and_then(|b| {
            let base = Load {
                force: [load.force[0], load.force[1]],
                down: demand.vertical + site.own_weight().ok()?,
                moment: site.moment_at(&load, site.depth),
            };
            let state = b.solve(&base).ok()?;
            Some(on_springs(
                b,
                &state,
                base.force,
                site.moment_at(&load, 0.0),
            ))
        });
        let limits = ground.as_ref().and_then(|g| {
            let head = Push {
                force: demand.horizontal,
                moment: demand.moment,
            };
            at_its_limits(g, head)
        });
        let first = (all.iter_mut())
            .filter(|m| m.kind != Kind::Comparison)
            .find_map(|m| m.cases.get_mut(k));
        let Some(to) = first else { continue };
        to.turned
            .extend(springs.into_iter().chain(limits).flatten().map(|s| Turned {
                load,
                moment: s.moment,
                z: s.z,
                shear: s.shear,
            }));
    }
}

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
        let all = at_its_limits(&ground, head).unwrap();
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
                }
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
        let all = on_springs(&body, &state, [60e3, 0.0], [0.0; 2]);
        for s in &all {
            let (z, v) = (s.z, 60.0 - 120.0 * s.z + 45.0 * s.z * s.z);
            near(s.shear, v.abs() * 1e3, 1e-9);
            let m = 60.0 * z - 60.0 * z * z + 15.0 * z.powi(3);
            near(s.moment, m.abs() * 1e3, 1e-9);
        }
        let most = (all.iter().filter(|s| s.z > 0.7)).map(|s| s.shear);
        near(most.fold(0.0, f64::max), 20e3, 1e-9);
    }
}
