// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The frequencies of hanging wires, by hand and as published.

use super::*;

const G: f64 = 9.80665;

/// A wire between two held points `span` apart and level: `length`
/// unstretched, `mass` kg/m, `ea` N; at rest.
fn hung(span: f64, length: f64, mass: f64, ea: f64, bars: usize) -> Chain {
    // From a parabola of about that length.
    let sag = (3.0 * span * (length - span).max(1e-3 * span) / 8.0).sqrt();
    let each = length / bars as f64;
    let mut chain = Chain {
        nodes: (0..=bars)
            .map(|k| {
                let t = k as f64 / bars as f64;
                Node {
                    at: [span * t, 0.0, -4.0 * sag * t * (1.0 - t)],
                    mass: mass * each,
                    load: [0.0, 0.0, -mass * each * G],
                    fixed: k == 0 || k == bars,
                }
            })
            .collect(),
        bars: (0..bars)
            .map(|i| Bar {
                i,
                j: i + 1,
                length: each,
                law: 0,
            })
            .collect(),
        laws: vec![Law::straight(ea, false)],
    };
    let rest = chain.at_rest(&Budget::new()).unwrap();
    for (n, x) in chain.nodes.iter_mut().zip(rest) {
        n.at = x;
    }
    chain
}

/// The lowest `count` small swings of a chain at rest, Hz, and each shape by
/// node, by inverse iteration on a group of shapes.
fn swings(chain: &Chain, count: usize) -> Vec<(f64, Vec<V3>)> {
    let at = chain.places();
    let (place, free) = chain.numbered();
    let bars = Loop::of(chain);
    let mut band = chain.tangent(&bars, &at, &chain.pulls(&at), &place, free);
    assert!(band.split(0.0));
    let mut mass = vec![0.0; 3 * free];
    for (n, &p) in chain.nodes.iter().zip(&place) {
        if p != usize::MAX {
            mass[3 * p..3 * p + 3].fill(n.mass);
        }
    }
    let group = count + 6;
    let mut x: Vec<Vec<f64>> = (0..group)
        .map(|g| {
            (0..3 * free)
                .map(|k| ((k * (g + 3) * 7919) % 1009) as f64 / 1009.0 - 0.5)
                .collect()
        })
        .collect();
    let mut squares = vec![0.0; group];
    for _ in 0..400 {
        for (v, w) in x.iter_mut().zip(&mut squares) {
            for (a, m) in v.iter_mut().zip(&mass) {
                *a *= m;
            }
            let before = v.clone();
            band.solve(v);
            // Rayleigh's quotient of the new shape: xᵀ K x / xᵀ M x.
            let top: f64 = v.iter().zip(&before).map(|(a, b)| a * b).sum();
            let bottom: f64 = v.iter().zip(&mass).map(|(a, m)| m * a * a).sum();
            *w = top / bottom;
        }
        // The slowest first, each apart from those before it.
        let mut order: Vec<usize> = (0..group).collect();
        order.sort_by(|&a, &b| squares[a].total_cmp(&squares[b]));
        x = order.iter().map(|&k| x[k].clone()).collect();
        for g in 0..group {
            let (done, rest) = x.split_at_mut(g);
            let v = &mut rest[0];
            for d in done {
                let s: f64 = v
                    .iter()
                    .zip(d.iter())
                    .zip(&mass)
                    .map(|((a, b), m)| a * b * m)
                    .sum();
                for (a, b) in v.iter_mut().zip(d.iter()) {
                    *a -= s * b;
                }
            }
            let l = v
                .iter()
                .zip(&mass)
                .map(|(a, m)| a * a * m)
                .sum::<f64>()
                .sqrt();
            for a in v.iter_mut() {
                *a /= l;
            }
        }
        squares.sort_by(f64::total_cmp);
    }
    x.iter()
        .zip(&squares)
        .take(count)
        .map(|(v, w)| {
            let shape = place
                .iter()
                .map(|&p| {
                    if p == usize::MAX {
                        [0.0; 3]
                    } else {
                        [v[3 * p], v[3 * p + 1], v[3 * p + 2]]
                    }
                })
                .collect();
            (w.sqrt() / std::f64::consts::TAU, shape)
        })
        .collect()
}

/// The first swings in the wire's plane, the same on both sides and
/// opposite on them, and the two across it, Hz.
fn kinds(chain: &Chain) -> [f64; 4] {
    let middle = chain.nodes.len() / 2;
    let quarter = middle / 2;
    let mut out = [f64::NAN; 4];
    for (f, shape) in swings(chain, 8) {
        let most = |a: usize| shape.iter().map(|x| x[a].abs()).fold(0.0, f64::max);
        let across = most(1) > most(2);
        let a = if across { 1 } else { 2 };
        let even = shape[quarter][a] * shape[2 * middle - quarter][a] > 0.0;
        let k = usize::from(across) * 2 + usize::from(!even);
        if out[k].is_nan() {
            out[k] = f;
        }
    }
    out
}

/// Small swings of a shallow wire against the equation worked out by hand
/// from its equilibrium: with Ω the swing's rate, ω = Ω L √(m/H),
/// tan(ω/2) = ω/2 − (4/λ²)(ω/2)³,
/// λ² = (m g L/H)² · EA L / (H Lₑ), Lₑ = L (1 + (m g L/H)²/8), the same on
/// both sides; a taut string's 2π, opposite on them, and π and 2π across.
#[test]
fn small_swings_are_those_of_the_equation_by_hand() {
    let (span, mass, ea, h) = (300.0, 1.6, 30e6, 25e3);
    let steep = mass * G * span / h;
    let length = span * (1.0 + steep * steep / 24.0) / (1.0 + h / ea);
    let chain = hung(span, length, mass, ea, 128);
    // The pull it really has.
    let at = chain.places();
    let h = chain.pulls(&at)[64] * (at[65][0] - at[64][0]) / norm(sub(at[65], at[64]));
    let steep = mass * G * span / h;
    let lambda = steep * steep * ea * span / (h * span * (1.0 + steep * steep / 8.0));
    // Between π and 2π (half: π/2 and 3π/2), by halving.
    let f = |x: f64| x.tan() - x + 4.0 / lambda * x.powi(3);
    let (mut lo, mut hi) = (0.5001 * std::f64::consts::PI, 1.4999 * std::f64::consts::PI);
    for _ in 0..100 {
        let x = 0.5 * (lo + hi);
        if f(x) < 0.0 { lo = x } else { hi = x }
    }
    let rate = |w: f64| w / span * (h / mass).sqrt() / std::f64::consts::TAU;
    use std::f64::consts::PI;
    let hand = [rate(2.0 * lo), rate(2.0 * PI), rate(PI), rate(2.0 * PI)];
    let found = kinds(&chain);
    println!("by hand {hand:.4?} found {found:.4?} λ² {lambda:.1}");
    for (a, b) in found.iter().zip(hand) {
        assert!((a / b - 1.0).abs() < 0.01, "{found:?} by hand {hand:?}");
    }

    // The same period in time: let go a little off its rest in that shape.
    let shape = swings(&chain, 8)
        .into_iter()
        .find(|s| (s.0 / found[0] - 1.0).abs() < 1e-6)
        .unwrap()
        .1;
    let most = shape.iter().map(|x| x[2].abs()).fold(0.0, f64::max);
    let start: Vec<V3> = at
        .iter()
        .zip(&shape)
        .map(|(x, s)| [0, 1, 2].map(|a| x[a] + 0.01 * s[a] / most))
        .collect();
    let mut history = Vec::new();
    let motion = Motion {
        marks: vec![10.5 / found[0]],
        step: 0.8,
        damping: 0.0,
        over: 0.0,
    };
    let moved = chain
        .let_go_watched(&start, &motion, &Budget::new(), &mut |t, x| {
            history.push((t, x[64][2] - at[64][2]));
        })
        .unwrap();
    let crossings: Vec<f64> = history
        .windows(2)
        .filter(|w| w[0].1.signum() != w[1].1.signum())
        .map(|w| w[0].0 + (w[1].0 - w[0].0) * w[0].1 / (w[0].1 - w[1].1))
        .collect();
    let n = crossings.len() - 1;
    let period = 2.0 * (crossings[n] - crossings[0]) / n as f64;
    println!("period {period:.4} s, by hand {:.4} s", 1.0 / hand[0]);
    assert!((period * hand[0] - 1.0).abs() < 0.01, "{period}");
    assert!(moved.seen[0].energy_error < 1e-3);
}

/// Three deep wires of 850 m against published frequencies (M. Crusells
/// Girona, PhD thesis, University of California, Berkeley, 2017, tables 4.6
/// and 4.7: its own finite elements, sag and end pull at rest and the first
/// swings).
///
/// The first one is hung to its published sag, not cut to its printed
/// length: 840.48 m, stretched under 0.8 % by its pull, does not reach over
/// 850 m with 56.4 m of sag, which takes 859.9 m.
#[test]
fn deep_wires_hang_and_swing_as_published() {
    let (area, modulus, density) = (0.1159, 17.94e9, 8337.9);
    let wire = |length: f64| hung(850.0, length, density * area, modulus * area, 128);
    // Unstretched length m; sag m, end pull kN; Hz: in the plane even and
    // odd, across it even and odd.
    let published = [
        (None, 56.4, 15559.0, [0.146, 0.145, 0.074, 0.147]),
        (Some(870.51), 89.5, 10444.0, [0.158, 0.112, 0.059, 0.117]),
        (Some(926.65), 164.1, 6965.0, [0.119, 0.076, 0.043, 0.085]),
    ];
    for (length, sag, pull, hertz) in published {
        let length = length.unwrap_or_else(|| {
            let (mut lo, mut hi) = (845.0, 865.0);
            for _ in 0..40 {
                let l = 0.5 * (lo + hi);
                if -wire(l).nodes[64].at[2] < sag {
                    lo = l
                } else {
                    hi = l
                }
            }
            lo
        });
        let chain = wire(length);
        let at = chain.places();
        let low = -at[64][2];
        let end = chain.pulls(&at)[0] / 1e3;
        let found = kinds(&chain);
        println!(
            "{length:.2}: sag {low:.1} ({sag}) pull {end:.0} ({pull}) Hz {found:.4?} ({hertz:?})"
        );
        assert!((low / sag - 1.0).abs() < 0.01, "{low} {sag}");
        assert!((end / pull - 1.0).abs() < 0.01, "{end} {pull}");
        for (a, b) in found.iter().zip(hertz) {
            assert!((a / b - 1.0).abs() < 0.02, "{found:?} {hertz:?}");
        }
    }
}

/// Long and short wires, tight and slack, with few and many bars, far from
/// the origin too: every one comes to rest (its pulls and loads in balance
/// to what the last digits allow).
#[test]
fn every_wire_comes_to_rest() {
    for far in [0.0, 5000.0] {
        for span in [30.0, 80.0, 200.0, 400.0, 900.0] {
            for sag in [0.01, 0.03, 0.08] {
                for bars in [32, 64, 128, 256] {
                    let ea = 18e6;
                    let each = span * (1.0 + 8.0 / 3.0 * sag * sag) / f64::from(bars);
                    let nodes = (0..=bars)
                        .map(|k| {
                            let t = f64::from(k) / f64::from(bars);
                            Node {
                                at: [far + span * t, 0.0, -4.0 * sag * span * t * (1.0 - t)],
                                mass: 0.7 * each,
                                load: [0.0, 0.0, -9.81 * 0.7 * each],
                                fixed: k == 0 || k == bars,
                            }
                        })
                        .collect();
                    let chain = Chain {
                        nodes,
                        bars: (0..bars as usize)
                            .map(|i| Bar {
                                i,
                                j: i + 1,
                                length: each,
                                law: 0,
                            })
                            .collect(),
                        laws: vec![Law::straight(ea, false)],
                    };
                    let at = chain
                        .at_rest(&Budget::new())
                        .unwrap_or_else(|e| panic!("{far} {span} {sag} {bars}: {e}"));
                    let sum = -at[bars as usize / 2][2] / span;
                    // (It stretches, so it hangs a little lower.)
                    assert!(sum > 0.99 * sag, "{span} {sag} {bars}: {sum}");
                }
            }
        }
    }
}
