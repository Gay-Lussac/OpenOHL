// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The bars of a slab that bends: what they take in a cracked metre of it, and
//! how they are held beyond where they are needed and along their laps.
//!
//! A bar is needed at every place where its face is stretched, by the moment
//! there and the shear across it times the depth, as in a pad
//! ([`crate::sections`]). It is held on both sides of that place: the shorter
//! side counts, up to the bar's first bend.

use ohl_foundation_model::bends::beyond;
use ohl_foundation_model::bodies::{Part, Shape};
use ohl_foundation_model::inside::{Profiles, What};
use ohl_foundation_model::laps::Laps;
use ohl_foundation_model::origin::Missing;

use super::{Laid, Most, NAMES, place};
use crate::column::feet_higher;
use crate::footings::SAME;
use crate::methods::{Method, neutral, not_safe, not_safe_here, safe};
use crate::result::{CaseResult, Kind, MethodResult};
use crate::sections::{SOURCE_OF_BOND, assumed_of_bond, assumed_of_laps, bars_in_pieces};
use crate::{Input, movement, value};

/// The method of how the bars are held beyond where they are needed.
pub(crate) const ENDS_ID: &str = "slab-bars-ends";
/// That of their laps.
pub(crate) const LAPS_ID: &str = "slab-bars-laps";

/// Said in the place of what is not calculated.
pub(crate) const NOT_COMPARED: &str = "NOT ON THE SAFE SIDE: the slab's moments and shear are given and \
     compared with nothing; nor are the stresses of its bars calculated: the slab can fail before \
     the ground does; safe once a design code's strengths and rules are held against them";

/// The same where the stresses of its bars are given.
pub(crate) const BARS_NOT_COMPARED: &str = "NOT ON THE SAFE SIDE: the stresses in the chimneys, the \
     slab and its bars, and the bond the bars need, are given and compared with nothing: steel or \
     concrete can fail before the ground does; safe once a design code's strengths and rules are \
     held against them";

/// Bars of one direction in one face of the slab.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mat {
    /// Their area per metre of the slab, m.
    area: f64,
    /// From the face that is pressed to their middle, m.
    deep: f64,
}

/// The pull in bars of `mat` and the pressure on the concrete, Pa, under the
/// moment `m`, N·m per metre, with the concrete cracked where it is pulled;
/// `ratio`: the steel's modulus over the concrete's. In balance about the
/// pressed zone, x high: x²/2 = n a (d − x).
fn cracked(mat: Mat, m: f64, ratio: f64) -> [f64; 2] {
    let na = ratio * mat.area;
    let x = na * ((1.0 + 2.0 * mat.deep / na).sqrt() - 1.0);
    let arm = mat.deep - x / 3.0;
    [m / arm / mat.area, 2.0 * m / arm / x]
}

/// Adds to the slab's method what its bars take.
pub(super) fn add(method: &mut MethodResult, layers: &[Option<Layer>; 4]) {
    let mats = layers.each_ref().map(|l| l.as_ref().map(|l| l.mat));
    let ratio = layers.iter().flatten().find_map(|l| l.ratio);
    const PULLS: [(&str, &str); 4] = [
        ("pull in the lower bars across the line", "σs+x"),
        ("pull in the lower bars along the line", "σs+y"),
        ("pull in the upper bars across the line", "σs−x"),
        ("pull in the upper bars along the line", "σs−y"),
    ];
    // (What is pushed through the slab has the lower bars, what is pulled the
    // upper ones: the least of them.)
    let deep = mats
        .iter()
        .flatten()
        .map(|m| m.deep)
        .fold(f64::INFINITY, f64::min);
    let all = mats.iter().all(Option::is_some);
    for c in method.cases.iter_mut().filter(|c| c.open.is_none()) {
        let of = |k: usize| {
            c.values
                .iter()
                .find(|v| v.symbol == NAMES[k].1)
                .map_or(0.0, |v| v.value)
        };
        let mut more = Vec::new();
        let mut presses = 0.0_f64;
        let mut bare = Vec::new();
        for (k, mat) in mats.into_iter().enumerate() {
            let (name, symbol) = PULLS[k];
            let m = of(k);
            match (mat, ratio) {
                (Some(mat), Some(ratio)) => {
                    let [pull, press] = cracked(mat, m, ratio);
                    presses = presses.max(press);
                    more.push(value(name, symbol, pull, "Pa"));
                }
                (None, _) if m > 0.0 => bare.push(name.trim_start_matches("pull in ")),
                _ => (),
            }
        }
        if !more.is_empty() {
            more.push(value(
                "largest pressure in the slab's concrete",
                "σc",
                presses,
                "Pa",
            ));
        }
        if all {
            let tau = of(4) / deep;
            more.push(value(
                "shear round a leg over the depth to the bars",
                "τ",
                tau,
                "Pa",
            ));
        }
        c.values.extend(more);
        if !bare.is_empty() {
            c.notes.push(format!(
                "NOT ON THE SAFE SIDE: the slab bends where it has no bars: {}; safe with bars there",
                bare.join(", ")
            ));
        }
    }
    method.assumptions.push(safe(
        "the concrete takes no pull and the bars on the pressed side no push: the bars on the other \
         side take it all",
    ));
    method.assumptions.push(neutral(
        "the bars of a layer are spread evenly over the slab's whole side",
    ));
    if ratio.is_none() {
        method
            .assumptions
            .push(not_safe_here(crate::sections::NO_MODULI));
    }
}

/// The bars of one direction in one face, with what holds them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Layer {
    mat: Mat,
    /// The steel's modulus over the concrete's.
    ratio: Option<f64>,
    diameter: f64,
    /// The line of one of them; they are alike.
    line: Vec<[f64; 3]>,
    /// They run across the line (0) or along it (1).
    axis: usize,
    /// How long one is, all of it, m, and the pieces it comes in.
    long: f64,
    laps: Laps,
}

/// What a bar has to be held with at a place.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Grip {
    /// The bond along its straight part beyond, on the shorter side, Pa.
    bond: f64,
    /// Its pull with what the shear adds, and without, N.
    pull: [f64; 2],
    /// How long it goes on there to its first bend, and from there, m.
    beyond: [f64; 2],
    /// Where, from the slab's middle.
    p: [f64; 2],
}

/// The place where the bars of a layer need the most bond, and that where they
/// pull the most.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Grips {
    ends: Option<Grip>,
    pulls: Option<Grip>,
}

impl Layer {
    /// Under the moment `m` that stretches its face and the shear `v`, both per
    /// metre, where the coordinate along the bar is `at`; none: not pulled, or
    /// the moduli are not given.
    pub(super) fn grip(&self, m: f64, v: f64, at: f64, p: [f64; 2]) -> Option<Grip> {
        let ratio = self.ratio.filter(|_| m > 0.0)?;
        let one = std::f64::consts::FRAC_PI_4 * self.diameter.powi(2);
        let pull = |m: f64| cracked(self.mat, m, ratio)[0] * one;
        let pull = [pull(m + v.abs() * self.mat.deep), pull(m)];
        let on = |sign: f64| beyond(&self.line, self.axis, at, sign).unwrap_or([0.0; 2]);
        let [a, b] = [on(1.0), on(-1.0)];
        let beyond = if a[0] < b[0] { a } else { b };
        Some(Grip {
            bond: pull[0] / (std::f64::consts::PI * self.diameter * beyond[0]),
            pull,
            beyond,
            p,
        })
    }

    /// From `at` to the nearer end of the bar as it is seen from above, m.
    fn to_end(&self, at: f64) -> f64 {
        let along = self.line.iter().map(|p| p[self.axis]);
        let (from, to) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
        (at - from).min(to - at)
    }
}

impl Grips {
    /// `high`: nearer to a bar's end than the slab is high only its pull
    /// counts.
    pub(super) fn larger(&mut self, grip: Option<Grip>, at: f64, layer: &Layer, high: f64) {
        let Some(g) = grip else { return };
        if self.pulls.is_none_or(|w| g.pull[0] > w.pull[0] * SAME) {
            self.pulls = Some(g);
        }
        if layer.to_end(at) >= high && self.ends.is_none_or(|w| g.bond > w.bond * SAME) {
            self.ends = Some(g);
        }
    }
}

/// The slab's bars, below across and along the line and above the same, each
/// layer where it is given.
pub(super) fn layers(input: &Input) -> [Option<Layer>; 4] {
    let f = input.foundation;
    let none = || [const { None }; 4];
    let Some(slab) = f.slab.as_ref().filter(|s| s.pad_bars.is_some()) else {
        return none();
    };
    let feet: Vec<[f64; 3]> = input.loads.feet.iter().map(|f| f.position).collect();
    let higher = feet_higher(f, Some(input.ground), &feet);
    let bodies = f.bodies_higher(&feet, &higher, None);
    // (No profile: the legs' are not asked for.)
    let inside = f.inside_of(&feet, &bodies, &Profiles::default());
    let Some(Shape::Box { min, max }) =
        (bodies.iter().find(|b| b.part == Part::Slab)).map(|b| &b.shape)
    else {
        return none();
    };
    let ratio = (f.steel.as_ref().and_then(|s| s.elasticity))
        .zip(f.concrete.as_ref().and_then(|c| c.elasticity))
        .map(|(s, c)| s.si() / c.si());
    let sides = [slab.width.si(), slab.length.si()];
    [
        (What::BelowAcross, 0),
        (What::BelowAlong, 1),
        (What::AboveAcross, 0),
        (What::AboveAlong, 1),
    ]
    .map(|(what, axis)| {
        let all: Vec<_> = inside.bars.iter().filter(|b| b.what == what).collect();
        let first = all.first()?;
        // (Bent ends go up or down from the straight part, which is the farthest
        // from the face that is pressed.)
        let z = first.line.iter().map(|p| p[2]);
        let deep = match what {
            What::BelowAcross | What::BelowAlong => max[2] - z.fold(f64::INFINITY, f64::min),
            _ => z.fold(f64::NEG_INFINITY, f64::max) - min[2],
        };
        let one = std::f64::consts::FRAC_PI_4 * first.diameter.powi(2);
        // (Across the line they lie side by side along it.)
        #[allow(clippy::cast_precision_loss)]
        let area = one * all.len() as f64 / sides[1 - axis];
        Some(Layer {
            mat: Mat { area, deep },
            ratio,
            diameter: first.diameter,
            line: first.line.clone(),
            axis,
            long: first.length,
            laps: f.laps(what),
        })
    })
}

/// Each layer in words, and how its bond is called.
const LAYERS: [(&str, &str); 4] = [
    ("the lower bars across the line", "τ_b+x"),
    ("the lower bars along the line", "τ_b+y"),
    ("the upper bars across the line", "τ_b−x"),
    ("the upper bars along the line", "τ_b−y"),
];

/// The largest over the states of a load case, by `of`; with the state's name.
fn worst(
    found: &[(String, Option<Most>)],
    of: impl Fn(&Most) -> Option<Grip>,
    by: impl Fn(&Grip) -> f64,
) -> Option<(Grip, &str)> {
    let mut out: Option<(Grip, &str)> = None;
    for (name, most) in found {
        let Some(g) = most.as_ref().and_then(&of) else {
            continue;
        };
        if out.is_none_or(|(w, _)| by(&g) > by(&w) * SAME) {
            out = Some((g, name));
        }
    }
    out
}

/// How the bars are held beyond where they are needed, and along their laps.
pub(super) fn held(
    input: &Input,
    laid: &Laid,
    found: &[Vec<(String, Option<Most>)>],
) -> Vec<MethodResult> {
    let of_layers: Vec<&Layer> = laid.layers.iter().flatten().collect();
    let first = of_layers[0];
    let longest = of_layers.iter().map(|l| l.long).fold(0.0, f64::max);
    let lap = (first.laps.lap).filter(|_| of_layers.iter().any(|l| l.laps.needed(l.long)));
    let moduli = || match first.ratio {
        Some(_) => Ok(()),
        None => Err(Missing {
            what: "the moduli of elasticity of its steel and its concrete".into(),
            of: format!("foundation {}", input.foundation.id),
        }),
    };
    let run = |method: Method, lapped: Option<f64>| {
        let rank = |c: &CaseResult| c.values.first().map_or(0.0, |v| v.value);
        method.run(rank, || {
            moduli()?;
            let cases = (found.iter().enumerate())
                .map(|(k, found)| {
                    let mut r = movement::of_all(input.loads, k);
                    fill(&mut r, input, laid, found, lapped);
                    r
                })
                .collect();
            Ok((Vec::new(), cases))
        })
    };
    let mut said = vec![
        neutral("the moments and the shear of the slab as it bends on the ground, in every state"),
        safe("the moment and the shear are 4 % larger than its elements find them"),
    ];
    let mut ends = said.clone();
    ends.extend(assumed_of_bond("at a chimney's face"));
    ends.extend([
        safe(
            "at every place where the slab bends, held on both sides of it: the shorter one counts",
        ),
        not_safe(
            "nearer to a bar's end than the slab is high no place is looked at: a crack at 45° from \
             there comes out within the slab's height; safe with bent ends or hooks, or once a \
             code's length is there",
        ),
        bars_in_pieces(first.laps, longest),
    ]);
    let mut out = vec![run(
        Method {
            id: ENDS_ID,
            title: "Inside the concrete, slab: its bars at their ends",
            source: SOURCE_OF_BOND,
            kind: Kind::Forces,
            assumptions: ends,
        },
        None,
    )];
    if let Some(lap) = lap {
        said.extend(assumed_of_laps(first.laps, false));
        out.push(run(
            Method {
                id: LAPS_ID,
                title: "Inside the concrete, slab: its bars along their laps",
                source: SOURCE_OF_BOND,
                kind: Kind::Forces,
                assumptions: said,
            },
            Some(lap),
        ));
    }
    out
}

/// What each layer needs in a load case, along a lap of `lapped` m or beyond
/// where it is needed, into `r`.
fn fill(
    r: &mut CaseResult,
    input: &Input,
    laid: &Laid,
    found: &[(String, Option<Most>)],
    lapped: Option<f64>,
) {
    if found.iter().any(|(_, m)| m.is_none()) {
        r.open = Some("the slab finds no rest on the ground: it lifts or tips over".into());
        return;
    }
    let mut most: Option<(f64, usize, Grip)> = None;
    for (k, layer) in laid.layers.iter().enumerate() {
        let Some(layer) = layer else { continue };
        if lapped.is_some() && !layer.laps.needed(layer.long) {
            continue;
        }
        let one = match lapped {
            Some(_) => worst(found, |m| m.grips[k].pulls, |g| g.pull[0]),
            None => worst(found, |m| m.grips[k].ends, |g| g.bond),
        };
        let bond = |g: &Grip| match lapped {
            Some(l) => g.pull[0] / (std::f64::consts::PI * layer.diameter * l),
            None => g.bond,
        };
        let (name, symbol) = LAYERS[k];
        let bond = one.as_ref().map_or(0.0, |(g, _)| bond(g));
        if !bond.is_finite() {
            r.values.clear();
            r.open = Some(format!(
                "{name} do not go on where the slab bends: nothing holds them there"
            ));
            return;
        }
        r.values
            .push(value(&format!("bond needed by {name}"), symbol, bond, "Pa"));
        let Some((g, state)) = one else { continue };
        r.notes.push(format!(
            "{symbol}: largest {}, {state}",
            place(input.loads, &laid.legs, g.p)
        ));
        if most.is_none_or(|m| bond > m.0) {
            most = Some((bond, k, g));
        }
    }
    let Some((bond, k, g)) = most else { return };
    // (First: a table shows it alone.)
    let name = match lapped {
        Some(_) => "bond needed along the lap",
        None => "bond needed along the straight part beyond",
    };
    r.values.insert(0, value(name, "τ_b", bond, "Pa"));
    r.values.extend([
        value(
            "pull in the bar that needs the most, with what the shear adds",
            "F",
            g.pull[0],
            "N",
        ),
        value("its pull by the bending alone", "F_0", g.pull[1], "N"),
        match lapped {
            Some(l) => value("the lap of its pieces", "l_p", l, "m"),
            None => value("how long it goes on straight", "l", g.beyond[0], "m"),
        },
    ]);
    if lapped.is_none() && g.beyond[1] > 1e-3 {
        r.values.push(value(
            "from its first bend to its end",
            "l_e",
            g.beyond[1],
            "m",
        ));
    }
    let diameter = laid.layers[k].as_ref().map_or(0.0, |l| l.diameter);
    r.values
        .push(value("diameter of the bar", "Ø", diameter, "m"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand, 100 kN·m per metre on ø20 at 150 mm 0.8 m deep, n = 6.25:
    /// a = 2094 mm²/m, n a = 13.09 mm, x = 132.3 mm, the arm 755.9 mm; steel
    /// 63.2 MPa, concrete 2.00 MPa. Both zones hold the same force.
    #[test]
    fn bars_in_a_cracked_metre_by_hand() {
        let mat = Mat {
            area: 0.01_f64.powi(2) * std::f64::consts::PI / 0.15,
            deep: 0.8,
        };
        let [steel, concrete] = cracked(mat, 100e3, 6.25);
        assert!((steel / 63.17e6 - 1.0).abs() < 1e-3, "{steel}");
        assert!((concrete / 2.0e6 - 1.0).abs() < 1e-3, "{concrete}");
    }

    /// By hand, the same bars from 4.4 m left to 4.4 m right with ends bent up
    /// 0.3 m, at 3 m on the right under 100 kN·m and 50 kN per metre: with the
    /// shear times 0.8 m 140 kN·m, so 27.8 kN a bar, held over 1.4 m by
    /// 316 kPa. On the left it goes on 7.4 m.
    #[test]
    fn a_bar_beyond_where_it_is_needed_by_hand() {
        let layer = Layer {
            mat: Mat {
                area: 0.01_f64.powi(2) * std::f64::consts::PI / 0.15,
                deep: 0.8,
            },
            ratio: Some(6.25),
            diameter: 0.02,
            line: vec![
                [-4.4, 1.0, -1.7],
                [-4.4, 1.0, -2.0],
                [4.4, 1.0, -2.0],
                [4.4, 1.0, -1.7],
            ],
            axis: 0,
            long: 9.4,
            laps: Laps::default(),
        };
        let g = layer.grip(100e3, -50e3, 3.0, [3.0, 1.0]).unwrap();
        assert!((g.pull[0] / 27.78e3 - 1.0).abs() < 1e-3, "{g:?}");
        assert!((g.beyond[0] - 1.4).abs() < 1e-9 && (g.beyond[1] - 0.3).abs() < 1e-9);
        assert!((g.bond / 315.8e3 - 1.0).abs() < 1e-3, "{g:?}");
        assert!(layer.grip(-100e3, 50e3, 3.0, [3.0, 1.0]).is_none());
        // Nearer to its end than the slab is high only its pull counts.
        let mut of = Grips::default();
        of.larger(Some(g), 3.0, &layer, 1.5);
        assert!(of.ends.is_none() && of.pulls.is_some());
        of.larger(Some(g), 3.0, &layer, 0.9);
        assert!(of.ends.is_some());
    }
}
