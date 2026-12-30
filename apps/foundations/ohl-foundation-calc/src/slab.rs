// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A slab under all legs as a plate that bends ([`crate::plate`]) on springs
//! that press and never pull, under what each leg brings.
//!
//! The ground is that of the stiff footing the slab is elsewhere: how far the
//! whole sinks under a push, over its area. Soft all over, stiff all over, and
//! soft under one half; the water high and low. Where the slab rises off the
//! ground its springs go, in rounds until nothing changes.
//!
//! Each leg pushes over the area of its chimney, its moment as two opposite
//! pushes on the halves of that.
//!
//! *Expected cost:* a few milliseconds for each state of the ground, and as
//! much for each round of each load case in which the slab rises.

use ohl_foundation_model::loads::{FootLoad, SupportLoads};
use ohl_foundation_model::origin::Missing;

use crate::footings::SAME;
use crate::methods::{Method, neutral, not_safe, not_safe_here, safe};
use crate::plate::{Bent, On, Plate, Push, Side};
use crate::result::{Assumption, CaseResult, Kind, MethodResult};
use crate::search::in_parallel;
use crate::sections::along_lines;
use crate::site::Site;
use crate::{Input, movement, value};

/// The method's id.
pub const ID: &str = "slab-bending";
/// Its title.
pub const TITLE: &str = "How the slab bends on the ground";

/// Elements along each side of the slab, at the least.
const ALONG: f64 = 24.0;
/// By how much more than the mesh finds is given: elements a third as long
/// found up to 3.2 % more at any place.
const MESH: f64 = 1.04;
/// Its concrete's share of a stretch across: uncracked.
const POISSON: f64 = 0.2;
/// Lines round a chimney's middle, over half its side: the moments peak at its
/// corners.
const ROUND: [f64; 9] = [-1.75, -1.375, -1.0, -0.5, 0.0, 0.5, 1.0, 1.375, 1.75];
/// The rounds in which springs go or come back, at most.
const ROUNDS: usize = 60;

/// What an element has: the moments along the first and the second side and
/// the twisting one, N; the shear both ways, N/m; how far it sinks, m.
type Cell = [f64; 6];

/// A leg on the slab: its chimney's middle from the slab's, and half its
/// side, m.
#[derive(Debug, Clone, Copy)]
struct Leg {
    at: [f64; 2],
    half: f64,
}

impl Leg {
    fn has(&self, p: [f64; 2]) -> bool {
        (0..2).all(|i| (p[i] - self.at[i]).abs() < self.half)
    }

    /// Even pushes for a push down and the first moments of it about the
    /// chimney's middle, along each side.
    fn pushes(&self, down: f64, turns: [f64; 2]) -> Vec<Push> {
        let (from, to) = (
            self.at.map(|v| v - self.half),
            self.at.map(|v| v + self.half),
        );
        let mut out = vec![Push {
            from,
            to,
            force: down,
        }];
        for (i, m) in turns.into_iter().enumerate() {
            let (mut far, mut near) = (from, to);
            far[i] = self.at[i];
            near[i] = self.at[i];
            // (Their middles are half the chimney's side apart.)
            let force = m / self.half;
            out.push(Push {
                from: far,
                to,
                force,
            });
            out.push(Push {
                from,
                to: near,
                force: -force,
            });
        }
        out
    }
}

/// What a leg brings to the slab's mid-plane: down, N, and its first moments
/// along each side, N·m.
fn brings(load: &FootLoad, lever: f64) -> [f64; 3] {
    let [x, y, z] = load.force;
    let [mx, my, _] = load.moment;
    [-z, my + lever * x, -(mx - lever * y)]
}

/// The slab with its legs, in one state of the water.
struct Laid {
    plate: Plate,
    legs: Vec<Leg>,
    /// The middles of its elements.
    middles: Vec<[f64; 2]>,
    /// From the feet down to the slab's mid-plane, m.
    lever: f64,
    /// Its own weight with the ground on it, less the water: Pa all over it.
    even: f64,
    /// What a chimney weighs more than the ground beside it, N.
    chimney: f64,
}

impl Laid {
    fn new(input: &Input, site: &Site, finer: usize) -> Result<Self, Missing> {
        let missing = |what: &str| Missing {
            what: what.into(),
            of: format!("foundation {}", input.foundation.id),
        };
        let slab = (input.foundation.slab.as_ref()).ok_or_else(|| missing("slab"))?;
        let elasticity = (input.foundation.concrete.as_ref())
            .and_then(|c| c.elasticity)
            .ok_or_else(|| {
                missing(
                    "modulus of elasticity of its concrete (page Measures, *Concrete*: \
                     `[concrete] elasticity`)",
                )
            })?;
        let feet: Vec<[f64; 3]> = input.loads.feet.iter().map(|f| f.position).collect();
        #[allow(clippy::cast_precision_loss)]
        let middle = [0, 1].map(|i| feet.iter().map(|p| p[i]).sum::<f64>() / feet.len() as f64);
        // (A round chimney as a square one of its area.)
        let half = slab.chimney_area().sqrt() / 2.0;
        let legs: Vec<Leg> = (feet.iter())
            .map(|p| Leg {
                at: [p[0] - middle[0], p[1] - middle[1]],
                half,
            })
            .collect();
        let sides = [slab.width.si(), slab.length.si()];
        let lines = [0, 1].map(|i| lines(sides[i], i, &legs, finer));
        let middles = (lines[0].windows(2))
            .map(|x| f64::midpoint(x[0], x[1]))
            .flat_map(|x| {
                lines[1]
                    .windows(2)
                    .map(move |y| [x, f64::midpoint(y[0], y[1])])
            })
            .collect();
        let high = slab.pad_height.si();
        let even = site.over_the_pad()?;
        let all = site.own_weight()? + site.ground_on_pad()?;
        #[allow(clippy::cast_precision_loss)]
        let chimney = (all - even * sides[0] * sides[1]) / legs.len() as f64;
        Ok(Self {
            plate: Plate {
                lines,
                thickness: high,
                elasticity: elasticity.si(),
                poisson: POISSON,
            },
            legs,
            middles,
            lever: site.foot + site.top + site.depth - high / 2.0,
            even,
            chimney,
        })
    }

    fn sides(&self) -> [f64; 2] {
        [0, 1].map(|i| {
            let l = &self.plate.lines[i];
            l[l.len() - 1] - l[0]
        })
    }

    fn weighs(&self) -> Push {
        let half = self.sides().map(|s| s / 2.0);
        Push {
            from: half.map(|h| -h),
            to: half,
            force: self.even * 4.0 * half[0] * half[1],
        }
    }

    fn cells(&self, bent: &Bent) -> Vec<Cell> {
        let [m, n] = self.plate.elements();
        (0..m)
            .flat_map(|i| (0..n).map(move |j| [i, j]))
            .map(|at| {
                let ([a, b, c], [x, y]) = (bent.moments(at), bent.shear(at));
                [a, b, c, x, y, bent.sinks_mean(at)]
            })
            .collect()
    }

    /// The slab on `bed` under all `loads`, one after the other: where it
    /// rises its springs go. None: it finds no rest.
    fn on(&self, bed: &[f64], loads: &[Vec<[f64; 3]>]) -> Vec<Option<Vec<Cell>>> {
        const FREE: [[Side; 2]; 2] = [[Side::Free; 2]; 2];
        let held = |bed: &[f64]| {
            self.plate.stiff(&On {
                sides: FREE,
                posts: &[],
                bed,
                pushes: &[],
            })
        };
        let Some(whole) = held(bed) else {
            return vec![None; loads.len()];
        };
        let of = |pushes: &[Push]| self.cells(&whole.under(pushes));
        let weighs = {
            let mut all = vec![self.weighs()];
            all.extend(
                self.legs
                    .iter()
                    .flat_map(|l| l.pushes(self.chimney, [0.0; 2])),
            );
            all
        };
        let own = of(&weighs);
        // What each leg does with a push and a moment of one.
        let ones: Vec<[Vec<Cell>; 3]> = (self.legs.iter())
            .map(|l| {
                [
                    of(&l.pushes(1.0, [0.0; 2])),
                    of(&l.pushes(0.0, [1.0, 0.0])),
                    of(&l.pushes(0.0, [0.0, 1.0])),
                ]
            })
            .collect();
        in_parallel(loads, |legs| {
            let mut now = own.clone();
            for (one, brings) in ones.iter().zip(legs) {
                for (cells, by) in one.iter().zip(brings) {
                    for (a, b) in now.iter_mut().zip(cells) {
                        (a.iter_mut().zip(b)).for_each(|(a, b)| *a += by * b);
                    }
                }
            }
            let lies = |cells: &[Cell]| -> Vec<bool> { cells.iter().map(|c| c[5] > 0.0).collect() };
            let mut on = vec![true; now.len()];
            let mut next = lies(&now);
            if next == on {
                return Some(now);
            }
            let mut pushes = weighs.clone();
            for (l, [down, x, y]) in self.legs.iter().zip(legs) {
                pushes.extend(l.pushes(*down, [*x, *y]));
            }
            for _ in 0..ROUNDS {
                on = next;
                let left: Vec<f64> = (bed.iter().zip(&on))
                    .map(|(c, on)| if *on { *c } else { 0.0 })
                    .collect();
                now = self.cells(&held(&left)?.under(&pushes));
                next = lies(&now);
                if next == on {
                    return Some(now);
                }
            }
            None
        })
    }

    /// What `cells` have at the most.
    fn most(&self, cells: &[Cell], bed: &[f64], legs: &[[f64; 3]]) -> Most {
        let mut out = Most::default();
        let [m, n] = self.plate.elements();
        let under: Vec<bool> = (self.middles.iter())
            .map(|p| self.legs.iter().any(|l| l.has(*p)))
            .collect();
        for (k, c) in cells.iter().enumerate() {
            let p = self.middles[k];
            out.presses.larger(bed[k] * c[5].max(0.0), p);
            let area: f64 = [0, 1]
                .map(|i| {
                    let at = if i == 0 { k / n } else { k % n };
                    self.plate.lines[i][at + 1] - self.plate.lines[i][at]
                })
                .iter()
                .product();
            if c[5] <= 0.0 {
                out.rises += area / self.sides().iter().product::<f64>();
            }
            // (Under a chimney it is the chimney that bends with it.)
            if under[k] {
                continue;
            }
            let near = |i: usize| {
                let (at, last, step) = if i == 0 { (k / n, m, n) } else { (k % n, n, 1) };
                let before = (at > 0).then(|| k - step).filter(|k| under[*k]);
                before.or((at + 1 < last).then(|| k + step).filter(|k| under[*k]))
            };
            for i in 0..2 {
                // (At a chimney's face what is just inside it counts too: the
                // moments grow towards its middle.)
                let inside = near(i).map_or(*c, |k| cells[k]);
                for (along, twist) in [(c[i], c[2]), (inside[i], inside[2])] {
                    out.lower[i].larger(along + twist.abs(), p);
                    out.upper[i].larger(twist.abs() - along, p);
                }
            }
            let far =
                |l: &Leg| (0..2).any(|i| (p[i] - l.at[i]).abs() > l.half + self.plate.thickness);
            if self.legs.iter().all(far) {
                out.shear.larger(c[3].hypot(c[4]), p);
            }
        }
        for of in
            (out.lower.iter_mut().chain(&mut out.upper)).chain([&mut out.shear, &mut out.presses])
        {
            of.value *= MESH;
        }
        for (l, [down, x, y]) in self.legs.iter().zip(legs) {
            out.round
                .larger(self.round(l, down + self.chimney, [*x, *y]), l.at);
        }
        out
    }

    /// The largest shear per metre round `leg` at its face, N/m: all round it,
    /// and in sections that end at the edges of the slab on its side.
    fn round(&self, leg: &Leg, down: f64, turns: [f64; 2]) -> f64 {
        // Right, left, ahead, behind: how far it is to the edge.
        let edge = [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)]
            .map(|(i, sign): (usize, f64)| self.sides()[i] / 2.0 - sign * leg.at[i]);
        // (Beyond the slab's middle there are other legs.)
        let near = |s: &usize| edge[*s] < edge[*s ^ 1] + 1e-6;
        let near: Vec<usize> = (0..4).filter(near).collect();
        let mut ends = vec![vec![]];
        ends.extend(near.iter().map(|s| vec![*s]));
        ends.extend(
            (near.iter())
                .flat_map(|a| (near.iter().filter(move |b| a < *b)).map(move |b| vec![*a, *b])),
        );
        let mut most = 0.0_f64;
        for ends in ends {
            let far = [0, 1, 2, 3].map(|s| {
                let sign = if s % 2 == 0 { 1.0 } else { -1.0 };
                sign * if ends.contains(&s) { edge[s] } else { leg.half }
            });
            let lines: Vec<[[f64; 2]; 2]> = (0..4)
                .filter(|s| !ends.contains(s))
                .map(|s| match s / 2 {
                    0 => [[far[s], far[3]], [far[s], far[2]]],
                    _ => [[far[1], far[s]], [far[0], far[s]]],
                })
                .collect();
            if let Some([a, b, c]) = along_lines(&lines, down, turns) {
                most = (lines.iter().flatten())
                    .map(|p| (a + b * p[0] + c * p[1]).abs())
                    .fold(most, f64::max);
            }
        }
        most
    }
}

/// Where the elements of a slab's side of `long` meet: at its ends, at the
/// faces and the middles of the chimneys, finely beside them, and between.
fn lines(long: f64, i: usize, legs: &[Leg], finer: usize) -> Vec<f64> {
    let end = long / 2.0;
    let mut at: Vec<f64> = (legs.iter())
        .flat_map(|l| ROUND.map(|d| l.at[i] + d * l.half))
        .chain([-end, end])
        .map(|v| v.clamp(-end, end))
        .collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|a, b| *a - *b < 1e-3 * long);
    if let Some(last) = at.last_mut() {
        *last = end;
    }
    let mut out = vec![-end];
    for w in at.windows(2) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = ((w[1] - w[0]) / long * ALONG - 1e-9).ceil().max(1.0) as usize * finer;
        #[allow(clippy::cast_precision_loss)]
        out.extend((1..=n).map(|k| w[0] + (w[1] - w[0]) * k as f64 / n as f64));
    }
    out
}

/// A largest value and where it is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct At {
    value: f64,
    p: [f64; 2],
}

impl At {
    fn larger(&mut self, value: f64, p: [f64; 2]) {
        if value > self.value * SAME {
            *self = Self { value, p };
        }
    }
}

/// The largest of each thing over the slab.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Most {
    /// The moment the lower bars along each side have to take, N.
    lower: [At; 2],
    /// The same of the upper bars.
    upper: [At; 2],
    /// Round a leg at its chimney's face, N/m.
    round: At,
    /// In the slab, its height away from every chimney, N/m.
    shear: At,
    /// On the ground, Pa.
    presses: At,
    /// The share of the slab that lifts.
    rises: f64,
}

impl Most {
    fn all(&self) -> [At; 7] {
        let (l, u) = (self.lower, self.upper);
        [l[0], l[1], u[0], u[1], self.round, self.shear, self.presses]
    }
}

const NAMES: [(&str, &str, &str); 7] = [
    (
        "moment for the lower bars across the line, per metre",
        "m+x",
        "N·m/m",
    ),
    (
        "moment for the lower bars along the line, per metre",
        "m+y",
        "N·m/m",
    ),
    (
        "moment for the upper bars across the line, per metre",
        "m−x",
        "N·m/m",
    ),
    (
        "moment for the upper bars along the line, per metre",
        "m−y",
        "N·m/m",
    ),
    (
        "shear round a leg at its chimney's face, per metre",
        "q",
        "N/m",
    ),
    (
        "shear in the slab, its height away from the chimneys, per metre",
        "v",
        "N/m",
    ),
    ("largest pressure on the ground", "σ", "Pa"),
];

/// The ground's stiffness over the slab, N/m³ per element, by its state's
/// name: soft, stiff, and soft under each half.
fn beds(site: &Site, laid: &Laid) -> Result<Vec<(&'static str, Vec<f64>)>, Missing> {
    let sides = laid.sides();
    let per = |g: movement::HalfSpace| g.upright(sides) / sides[0] / sides[1];
    let soft = per(site.half_space()?.0);
    let same = |c: f64| vec![c; laid.middles.len()];
    let mut out = vec![("the ground soft", same(soft))];
    if let Ok(stiff) = site.stiffest(site.depth).map(per) {
        out.push(("the ground stiff", same(stiff)));
        let halves: [(&str, usize, f64); 4] = [
            ("the ground soft on the right and stiff on the left", 0, 1.0),
            (
                "the ground soft on the left and stiff on the right",
                0,
                -1.0,
            ),
            ("the ground soft ahead and stiff behind", 1, 1.0),
            ("the ground soft behind and stiff ahead", 1, -1.0),
        ];
        for (name, i, sign) in halves {
            let of = |p: &[f64; 2]| if sign * p[i] > 0.0 { soft } else { stiff };
            out.push((name, laid.middles.iter().map(of).collect()));
        }
    }
    Ok(out)
}

/// Where `p` is on the slab, by the feet.
fn place(loads: &SupportLoads, legs: &[Leg], p: [f64; 2]) -> String {
    let away = |l: &Leg| (p[0] - l.at[0]).hypot(p[1] - l.at[1]);
    let mut near: Vec<(f64, &str)> = (legs.iter().zip(&loads.feet))
        .map(|(l, f)| (away(l), f.id.as_str()))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    match near[..] {
        [(a, one), (b, two), ..] if a > b / 2.0 => format!("between feet {one} and {two}"),
        [(_, one), ..] => format!("at foot {one}"),
        [] => String::new(),
    }
}

/// Said in the place of what is not calculated.
pub(crate) const NOT_COMPARED: &str = "NOT ON THE SAFE SIDE: the slab's moments and shear are given and \
     compared with nothing; nor are the stresses of its bars calculated: the slab can fail before \
     the ground does; safe once a design code's strengths and rules are held against them";

/// The same where the stresses of its bars are given.
pub(crate) const BARS_NOT_COMPARED: &str = "NOT ON THE SAFE SIDE: the stresses in the chimneys, the \
     slab and its bars are given and compared with nothing; how the slab's bars are held at their \
     ends and in laps is not looked at: steel or concrete can fail before the ground does; safe \
     once a design code's strengths and rules are held against them";

/// Bars of one direction in one face of the slab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mat {
    /// Their area per metre of the slab, m.
    pub area: f64,
    /// From the face that is pressed to their middle, m.
    pub deep: f64,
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

/// Adds to the slab's method what its bars take: `mats` below across, below
/// along, above across, above along, each where it is given.
pub(crate) fn with_bars(method: &mut MethodResult, mats: [Option<Mat>; 4], ratio: Option<f64>) {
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

/// Said on a slope that pushes the slab.
pub(crate) fn pushed() -> Assumption {
    not_safe_here(
        "what the ground uphill pushes is not in how the slab bends: it tips the slab and bends it \
         more; safe where that push is small beside the loads of the legs",
    )
}

/// How the slab of `input` bends; `site`: it as one footing.
pub(crate) fn method(input: &Input, site: &Site) -> MethodResult {
    let one_soft = site.stiffest(site.depth).is_err();
    let mut assumptions = vec![
        neutral(
            "a plate that bends and shears on springs that press and never pull; each leg pushes \
             over its chimney's area; where the slab rises its springs go",
        ),
        neutral(
            "the springs are the ground's stiffness under the whole slab as one stiff footing, over \
             its area; the concrete is not cracked, its share of a stretch across is 0.2",
        ),
        safe(
            "the ground soft and stiff all over, and soft under one half with the other stiff, each \
             way round, the water high and low: the largest of each value counts, whichever state it \
             is from",
        ),
        safe(
            "moments, shear in the slab and pressure are given 4 % larger than its elements find \
             them: elements a third as long found up to 3.2 % more",
        ),
        safe(
            "bars across and along the line get their bending moment and all of the twisting one: \
             enough for a crack in any direction",
        ),
        safe(
            "the shear round a leg has its whole force and moment, all round the chimney or in a \
             section that ends at the edges of the slab on the leg's side; nothing of what the \
             ground under it takes",
        ),
        not_safe(
            "the springs do not know of each other: stiff clay presses more under the slab's edges \
             than they do, which bends it more at the legs; safe with a margin on the moments of the \
             lower bars",
        ),
        not_safe(
            "cracks make the slab softer where it bends most: more pressure under the legs, and the \
             moments go elsewhere; safe with the calculation repeated with a lower modulus of the \
             concrete (page Measures, *Concrete*: `[concrete] elasticity`)",
        ),
        not_safe(
            "the structure does not feel that the slab bends: its legs move against each other, and \
             that puts load on its members; safe where the distance given is small for it",
        ),
    ];
    if one_soft {
        assumptions.push(not_safe_here(
            "only the ground's soft end is calculated, a highest stiffness is not given; stiff \
             ground presses more under the legs, and ground that is soft on one side bends the slab \
             more; safe with it given (page Ground layers, *Stiffness, highest*: `stiffness_upper`)",
        ));
    }
    let method = Method {
        id: ID,
        title: TITLE,
        source: "Reissner and Mindlin's plate on springs, in the elements of Bathe and Dvorkin \
                 (1985); sections round the chimneys by equilibrium",
        kind: Kind::Forces,
        assumptions,
    };
    let rank = |c: &CaseResult| c.values.iter().take(4).map(|v| v.value).fold(0.0, f64::max);
    method.run(rank, || {
        let mut cases: Vec<CaseResult> = (0..input.loads.cases.len())
            .map(|k| movement::of_all(input.loads, k))
            .collect();
        let mut found: Vec<Vec<(String, Option<Most>)>> = vec![Vec::new(); cases.len()];
        for (w, site) in site.waters().enumerate() {
            let laid = Laid::new(input, site, 1)?;
            let loads: Vec<Vec<[f64; 3]>> = (input.loads.cases.iter())
                .map(|c| c.feet.iter().map(|f| brings(f, laid.lever)).collect())
                .collect();
            for (name, bed) in beds(site, &laid)? {
                let name = if w == 0 {
                    name.to_owned()
                } else {
                    format!("{name}, the groundwater down at the underside")
                };
                for (k, cells) in laid.on(&bed, &loads).into_iter().enumerate() {
                    let most = cells.map(|c| laid.most(&c, &bed, &loads[k]));
                    found[k].push((name.clone(), most));
                }
            }
        }
        let laid = Laid::new(input, site, 1)?;
        for (r, of) in cases.iter_mut().zip(&found) {
            fill(r, of, |p| place(input.loads, &laid.legs, p));
        }
        Ok((Vec::new(), cases))
    })
}

/// The largest of all states `of` the ground into `r`.
fn fill(r: &mut CaseResult, of: &[(String, Option<Most>)], place: impl Fn([f64; 2]) -> String) {
    if let Some((name, _)) = of.iter().find(|(_, m)| m.is_none()) {
        r.open = Some(format!(
            "the slab finds no rest on the ground ({name}): it lifts or tips over"
        ));
        return;
    }
    let all: Vec<(&str, Most)> = (of.iter())
        .filter_map(|(name, m)| Some((name.as_str(), (*m)?)))
        .collect();
    let mut wheres: Vec<(String, Vec<&str>)> = Vec::new();
    for (k, (name, symbol, unit)) in NAMES.into_iter().enumerate() {
        let mut most = (At::default(), "");
        for (state, m) in &all {
            let one = m.all()[k];
            if one.value > most.0.value * SAME {
                most = (one, state);
            }
        }
        r.values.push(value(name, symbol, most.0.value, unit));
        if most.0.value > 0.0 {
            let at = format!("{}, {}", place(most.0.p), most.1);
            match wheres.iter_mut().find(|w| w.0 == at) {
                Some(w) => w.1.push(symbol),
                None => wheres.push((at, vec![symbol])),
            }
        }
    }
    let rises = all.iter().map(|m| m.1.rises).fold(0.0, f64::max);
    r.values
        .push(value("share of the slab that lifts", "", rises, ""));
    for (at, symbols) in wheres {
        r.notes
            .push(format!("{}: largest {at}", symbols.join(", ")));
    }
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

    /// 9 × 9 m, 0.9 m high, legs 5 m apart on chimneys of 1 m, no weight.
    fn laid(finer: usize) -> Laid {
        let legs = [[-2.5, -2.5], [2.5, -2.5], [2.5, 2.5], [-2.5, 2.5]];
        let legs = legs.map(|at| Leg { at, half: 0.5 }).to_vec();
        let lines = [0, 1].map(|i| lines(9.0, i, &legs, finer));
        let middles = (lines[0].windows(2))
            .map(|x| f64::midpoint(x[0], x[1]))
            .flat_map(|x| {
                lines[1]
                    .windows(2)
                    .map(move |y| [x, f64::midpoint(y[0], y[1])])
            })
            .collect();
        Laid {
            plate: Plate {
                lines,
                thickness: 0.9,
                elasticity: 32e9,
                poisson: POISSON,
            },
            legs,
            middles,
            lever: 2.0,
            even: 0.0,
            chimney: 0.0,
        }
    }

    /// Soft on the right, three times as stiff on the left.
    fn bed(l: &Laid, soft: f64) -> Vec<f64> {
        let of = |p: &[f64; 2]| if p[0] > 0.0 { soft } else { 3.0 * soft };
        l.middles.iter().map(of).collect()
    }

    /// Over the line through the middle the moments are what the legs and the
    /// ground on one side of it turn, whatever state the ground is in; the
    /// ground holds all of the push.
    #[test]
    fn what_the_middle_bends_with_is_in_balance() {
        let l = laid(1);
        let bed = bed(&l, 6e6);
        let legs = vec![[500e3, 20e3, 0.0]; 4];
        let cells = l.on(&bed, std::slice::from_ref(&legs)).remove(0).unwrap();
        let [m, n] = l.plate.elements();
        let wide = |i: usize, k: usize| l.plate.lines[i][k + 1] - l.plate.lines[i][k];
        let half = m / 2;
        let (mut holds, mut turns, mut bends) = (0.0, 0.0, 0.0);
        for (k, c) in cells.iter().enumerate() {
            let (i, j) = (k / n, k % n);
            let push = bed[k] * c[5] * wide(0, i) * wide(1, j);
            holds += push;
            if i >= half {
                turns += push * l.middles[k][0];
            }
            if i == half || i + 1 == half {
                bends += c[0] / 2.0 * wide(1, j);
            }
        }
        assert!((holds / 2e6 - 1.0).abs() < 1e-3, "{holds}");
        // The two legs on that side: 500 kN 2.5 m away and 20 kN·m each.
        let by_hand = turns - 2.0 * (500e3 * 2.5 + 20e3);
        assert!((bends / by_hand - 1.0).abs() < 0.03, "{bends} {by_hand}");
        assert!(by_hand < 0.0);
    }

    /// With elements half as long nothing is above what is given.
    #[test]
    fn the_mesh_is_fine_enough() {
        let legs = [
            vec![[500e3, 40e3, 10e3]; 4],
            vec![
                [-300e3, 40e3, 10e3],
                [600e3, 40e3, 10e3],
                [600e3, 40e3, 10e3],
                [-300e3, 40e3, 10e3],
            ],
        ];
        for soft in [6e6, 60e6] {
            let [a, b] = [1, 2].map(|finer| {
                let mut l = laid(finer);
                l.even = 40e3;
                let bed = bed(&l, soft);
                let all = l.on(&bed, &legs);
                [0, 1].map(|k| l.most(all[k].as_ref().unwrap(), &bed, &legs[k]).all())
            });
            for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
                // (Both 4 % larger than found.)
                assert!(b.value / MESH <= a.value, "{a:?} {b:?}");
                assert!(b.value > 0.85 * a.value, "{a:?} {b:?}");
            }
        }
    }
}
