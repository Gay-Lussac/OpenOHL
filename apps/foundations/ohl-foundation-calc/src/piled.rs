// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A footing on micropiles. After FHWA NHI-05-039, *Micropile Design and
//! Construction* (2005), chapter 5: what the ground holds on the grout, what
//! steel and grout carry, how much a pile gives, and the group pulled up as
//! one block. How pad and piles share a load is equilibrium on common
//! springs ([`crate::group`]).

use ohl_core::units::{Force, Length, Stress};
use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::origin::Missing;
use ohl_foundation_model::piles::{PileRow, Section};

use crate::beam::Head;
use crate::bending;
use crate::footings::{self, Held, SAME, over};
use crate::group::{Base, Bed, Group, Load, Pile, Shares};
use crate::methods::{Method, cases, neutral, not_safe, not_safe_here, safe};
use crate::result::{Assumption, CaseResult, Kind, MethodResult, OnBase, Value};
use crate::site::{Below, Site};
use crate::springs::NOT_SETTLED;
use crate::{Input, value};

/// The part of the grout's strength counted in a push (equation 5-23).
const GROUT: f64 = 0.85;

/// How far the block of ground lifted opens to each side per metre of
/// height (figure 5-6).
const OPENS: f64 = 0.25;

/// A pile of a footing.
struct Strong {
    /// "pile 2 of outer row".
    title: String,
    /// The most the ground holds on it pulled and pushed, N.
    bond: [f64; 2],
    /// The most its steel and grout carry, N.
    steel: [f64; 2],
    /// Its head from the pad's middle, m.
    head: [f64; 2],
    /// Its toe from the pad's middle, m, and below the underside.
    toe: [f64; 3],
    /// The drilled hole, m.
    diameter: f64,
}

/// A footing on its piles.
pub struct Piled {
    piles: Vec<Strong>,
    group: Group,
    /// The value missing to count the ground under the pad.
    no_bed: Option<Missing>,
    weight: f64,
    inputs: Vec<Value>,
}

/// What the steel and the grout of a section carry, pulled and pushed, N
/// (equations 5-23 and 5-24, one yield strength for all its steel).
pub(crate) fn carries(s: &Section, yields: f64, grout: f64) -> [f64; 2] {
    let steel = yields * (s.bar + s.casing);
    [steel, steel + GROUT * grout * s.grout]
}

/// What a pile's steel and grout carry, pulled and pushed, N: the weaker of
/// its cased and its uncased part.
fn steel(row: &PileRow) -> Result<[f64; 2], Missing> {
    let bar = row.bar_yield.map(Stress::si).ok_or_else(|| Missing {
        what: "yield strength of the bar".into(),
        of: "the micropiles".into(),
    })?;
    let grout = row.grout_strength.map_or(0.0, Stress::si);
    let (cased, below) = row.sections();
    let mut out = [f64::INFINITY; 2];
    let mut weaker = |c: [f64; 2]| out = [0, 1].map(|i| out[i].min(c[i]));
    if let (Some(s), Some(c)) = (cased, row.casing) {
        weaker(carries(&s, bar.min(c.yields_at.si()), grout));
    }
    if row.casing.is_none_or(|c| c.length < row.length) {
        weaker(carries(&below, bar, grout));
    }
    Ok(out)
}

/// A pile's stiffness at its head, pulled and pushed, N/m: P / Σ P L / (E A)
/// (equations 5-19 to 5-22), the force in it whole down to the bond length
/// and falling evenly to zero over that.
fn stiffness(row: &PileRow) -> Result<[f64; 2], Missing> {
    if let Some(k) = row.tested.as_ref().and_then(|t| t.stiffness) {
        return Ok([k.si(); 2]);
    }
    let of_steel = row.elasticity.map(Stress::si).ok_or_else(|| Missing {
        what: "elasticity of the steel, nor a stiffness from a load test,".into(),
        of: "the micropiles".into(),
    })?;
    let of_grout = row.grout_elasticity.map_or(0.0, Stress::si);
    let (bond, free) = (row.bond_length.si(), row.length.si() - row.bond_length.si());
    let casing = row.casing.map_or(0.0, |c| c.length.si());
    // Of the bond length, what the casing reaches into.
    let into = (casing - free).max(0.0);
    let in_casing = casing.min(free) + into - into * into / (2.0 * bond);
    let below = (free - casing).max(0.0) + (bond - into).powi(2) / (2.0 * bond);
    let (cased, bare) = row.sections();
    Ok([0.0, of_grout].map(|grout| {
        let ea = |s: &Section| of_steel * (s.bar + s.casing) + grout * s.grout;
        let gives = cased.map_or(0.0, |s| in_casing / ea(&s)) + below / ea(&bare);
        1.0 / gives
    }))
}

impl Piled {
    /// It with the groundwater at its highest, and down at the underside:
    /// what hangs on the piles is the footing's full weight then, and what
    /// they hold does not depend on the water.
    pub fn waters<'s, 'a>(site: &'s Site<'a>) -> Result<Vec<(&'s Site<'a>, Self)>, Missing> {
        (site.waters())
            .map(|s| Ok((s, Self::new(s, &Held::of(s)?)?)))
            .collect()
    }

    /// The piles of a footing that has some.
    pub fn new(site: &Site, held: &Held) -> Result<Self, Missing> {
        let (mut piles, mut springs, mut inputs) = (Vec::new(), Vec::new(), Vec::new());
        for (k, row) in site.piles().iter().enumerate() {
            let title = row.title(k);
            let tested = row.tested.as_ref();
            let tested = [tested.and_then(|t| t.pull), tested.and_then(|t| t.push)];
            // (The lower of that in the layers below the foot's middle and of
            // that along its own axis.)
            let below = (tested.contains(&None))
                .then(|| site.bond(row))
                .transpose()?;
            let bonds = (0..row.at.len())
                .map(|n| {
                    let Some(below) = below else {
                        return Ok(tested.map(|t| t.map_or(f64::INFINITY, Force::si)));
                    };
                    let along = (site.along.as_ref()).map(|a| a[k][n].clone()).transpose()?;
                    let holds = along.map_or(below, |a| a.min(below));
                    Ok(tested.map(|t| t.map_or(holds, Force::si)))
                })
                .collect::<Result<Vec<_>, Missing>>()?;
            let least = |i: usize| bonds.iter().map(|b| b[i]).fold(f64::INFINITY, f64::min);
            let bond = [least(0), least(1)];
            let (steel, stiff) = (steel(row)?, stiffness(row)?);
            for (what, symbol, v, unit) in [
                ("the ground holds, pulled", "R_g,t", bond[0], "N"),
                ("the ground holds, pushed", "R_g,c", bond[1], "N"),
                ("steel carries, pulled", "R_s,t", steel[0], "N"),
                ("steel and grout carry, pushed", "R_s,c", steel[1], "N"),
                ("stiffness of the head, pulled", "k_t", stiff[0], "N/m"),
                ("stiffness of the head, pushed", "k_c", stiff[1], "N/m"),
            ] {
                inputs.push(value(
                    &format!("a pile of {title}: {what}"),
                    symbol,
                    v,
                    unit,
                ));
            }
            if let Some(below) = below.filter(|b| bond.iter().any(|of| of < b)) {
                inputs.push(value(
                    &format!("a pile of {title}: with the layers below the foot's middle it held"),
                    "R_g,0",
                    below,
                    "N",
                ));
            }
            let [a, b, down] = site.axis(row);
            let long = row.length.si();
            for (n, (at, bond)) in row.at.iter().zip(bonds).enumerate() {
                let head = site.mirrored(at.map(Length::si));
                springs.push(Pile {
                    head,
                    axis: [a, b, down],
                    stiffness: stiff,
                    across: None,
                });
                piles.push(Strong {
                    title: format!("pile {} of {title}", n + 1),
                    bond,
                    steel,
                    head,
                    toe: [head[0] + a * long, head[1] + b * long, down * long],
                    diameter: row.diameter.si(),
                });
            }
        }
        let (bed, no_bed) = match site.base_modulus() {
            _ if !site.pad_carries() => (None, None),
            Ok(modulus) => (
                Some(Bed {
                    outline: site.outline(),
                    modulus,
                }),
                None,
            ),
            Err(m) => (None, Some(m)),
        };
        if let Some(b) = &bed {
            inputs.push(value(
                "subgrade modulus under the pad",
                "C_b",
                b.modulus,
                "N/m³",
            ));
        }
        Ok(Self {
            piles,
            group: Group {
                piles: springs,
                bed,
            },
            no_bed,
            weight: held.weight(),
            inputs,
        })
    }

    /// The values taken for it.
    pub fn into_inputs(self) -> Vec<Value> {
        self.inputs
    }

    /// Whether the pad's share is known: a value can be missing for it.
    pub fn bed(&self) -> Result<(), Missing> {
        self.no_bed.clone().map_or(Ok(()), Err)
    }

    /// Its piles as springs, and the ground under the pad.
    pub fn group(&self) -> &Group {
        &self.group
    }

    /// Per pile what the ground holds on it, pulled and pushed, N.
    pub fn bonds(&self) -> impl Iterator<Item = [f64; 2]> {
        self.piles.iter().map(|p| p.bond)
    }

    /// Which pile has more to hold than it can (`holds`: per pile pulled and
    /// pushed, N), the one farthest beyond, in words.
    pub fn beyond(&self, s: &Shares, holds: &[[f64; 2]]) -> Option<String> {
        let (k, n, most) = (s.piles.iter().zip(holds).enumerate())
            .map(|(k, (n, h))| (k, *n, h[usize::from(*n > 0.0)]))
            .filter(|(_, n, most)| n.abs() > *most)
            .max_by(|a, b| (a.1.abs() / a.2).total_cmp(&(b.1.abs() / b.2)))?;
        Some(format!(
            "{} is {} with {:.0} kN, and holds {:.0} kN",
            self.title(k),
            if n > 0.0 { "pushed" } else { "pulled" },
            n.abs() / 1e3,
            most / 1e3
        ))
    }

    /// "pile 2 of outer row".
    pub fn title(&self, pile: usize) -> &str {
        &self.piles[pile].title
    }

    /// Per pile its head from the pad's middle and its hole's diameter, m.
    pub fn plan(&self) -> Vec<([f64; 2], f64)> {
        self.piles.iter().map(|p| (p.head, p.diameter)).collect()
    }

    /// What acts at the middle of the pad's underside, the weights with it.
    pub fn load(&self, site: &Site, load: &FootLoad) -> Load {
        let [x, y] = site.moment_at(load, site.depth);
        Load {
            force: [load.force[0], load.force[1]],
            down: load.compression() - load.uplift() + self.weight,
            moment: [x, y, load.moment[2]],
        }
    }

    /// How pad and piles share the load of a case.
    pub fn shares(&self, site: &Site, load: &FootLoad, base: Base) -> Result<Shares, String> {
        self.group.solve(&self.load(site, load), base)
    }

    /// What the pad has below and on it; `heads`: what the piles take across
    /// their axes, where they bend.
    pub fn on_base(
        &self,
        s: &Shares,
        heads: Option<&[[Head; 2]]>,
        load: &FootLoad,
        over: f64,
    ) -> OnBase {
        OnBase {
            load: *load,
            leans: [0.0; 2],
            down: s.pad,
            moment: s.pad_off.map(|off| off * s.pad),
            over,
            piles: (self.group.piles.iter().zip(&s.piles).enumerate())
                .map(|(k, (p, n))| p.on_pad(*n, heads.map(|h| &h[k])))
                .collect(),
            beams: Vec::new(),
        }
    }

    /// The same with a pad that carries nothing.
    fn alone(&self, site: &Site, load: &FootLoad) -> Result<Shares, String> {
        let group = Group {
            bed: None,
            ..self.group.clone()
        };
        group.solve(&self.load(site, load), Base::Slides)
    }

    /// What holds against an upright pull, N: the weights and the lower of
    /// all piles together and of the ground they stand in.
    pub fn uplift(&self, site: &Site) -> Result<(f64, Block), Missing> {
        let block = Block::new(site, &self.piles)?;
        let piles: f64 = (self.piles.iter().zip(&self.group.piles))
            .map(|(p, g)| p.bond[0].min(p.steel[0]) * g.axis[2])
            .sum();
        let mut held = piles;
        if self.piles.len() > 1 {
            held = held.min(block.holds);
        }
        Ok((self.weight + held, Block { piles, ..block }))
    }
}

/// The ground a group of piles stands in, lifted as one block.
#[derive(Debug, Clone)]
pub struct Block {
    /// All piles together, N.
    piles: f64,
    /// Its sides and height, m.
    sides: [f64; 2],
    height: f64,
    /// Its weight with sides that open upwards, or upright ones, N.
    weight: f64,
    /// The undrained strength on its upright sides with the weight between
    /// them, N (none: no layer has one).
    undrained: Option<f64>,
    /// The lower of the two that applies, N.
    holds: f64,
    /// What was taken, in words.
    notes: Vec<Assumption>,
}

/// The weight, N, of the ground in a block with sides `x` by `y` at its
/// base, `height` above which each side has grown by `opens` twice a metre.
fn weight_of(ground: &[Below], [x, y]: [f64; 2], height: f64, opens: f64) -> f64 {
    let area = |z: f64| {
        let more = 2.0 * opens * (height - z);
        (x + more) * (y + more)
    };
    // (Simpson's rule is exact for a square of the depth.)
    ground
        .iter()
        .map(|b| {
            let mid = 0.5 * (b.from + b.to);
            b.weight * (b.to - b.from) / 6.0 * (area(b.from) + 4.0 * area(mid) + area(b.to))
        })
        .sum()
}

impl Block {
    fn new(site: &Site, piles: &[Strong]) -> Result<Self, Missing> {
        // Down to the shortest pile; as wide as the heads or the toes stand,
        // whichever is less.
        let height = piles.iter().map(|p| p.toe[2]).fold(f64::INFINITY, f64::min);
        let wide = |at: &dyn Fn(&Strong) -> f64| {
            let (a, b) = piles
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                    let (at, half) = (at(p), p.diameter / 2.0);
                    (a.min(at - half), b.max(at + half))
                });
            b - a
        };
        let sides = [0, 1].map(|i| wide(&|p| p.head[i]).min(wide(&|p| p.toe[i])));
        let (ground, water) = site.below(height)?;
        let mut notes: Vec<Assumption> = water.iter().map(|w| neutral(w)).collect();
        let sand = ground.iter().all(|b| b.friction);
        let clay = ground.iter().all(|b| b.undrained.is_some());
        // Past the pad's edge at the top of the block.
        let past = [0, 1]
            .map(|i| (sides[i] + 2.0 * OPENS * height - site.plan[i]) / 2.0)
            .into_iter()
            .fold(0.0, f64::max);
        let meets = site.clear.is_some_and(|c| 2.0 * past > c);
        // (Cut by a slope the sides that open are left out.)
        let slopes = site.falls_beside();
        let opens = if sand && !meets && slopes.is_none() {
            OPENS
        } else {
            0.0
        };
        let weight = weight_of(&ground, sides, height, opens);
        let upright = weight_of(&ground, sides, height, 0.0);
        let friction: f64 = (ground.iter())
            .map(|b| 2.0 * (sides[0] + sides[1]) * (b.to - b.from) * b.undrained.unwrap_or(0.0))
            .sum::<f64>()
            * site.clay_pulled();
        let undrained = (friction > 0.0).then_some(upright + friction);
        if let Some(f) = slopes {
            notes.push(safe(&format!(
                "on the slope of {:.1}° the block's sides are upright, and of an undrained strength \
                 on them {:.0} % counts, as measured with plates pulled out of clay (S. Narasimha \
                 Rao, Y. V. S. N. Prasad 1992); none where the slope is steeper than 45°, the \
                 steepest measured",
                f.angle.to_degrees(),
                100.0 * site.clay_pulled()
            )));
        }
        notes.push(if sand && slopes.is_some() {
            safe("the block's weight counts, not its strength")
        } else if sand && meets {
            safe(
                "the block's sides are upright: opening 1 to 4 they would meet the next footing's, \
                 and the ground between would count twice",
            )
        } else if sand {
            neutral("the block's sides open 1 to 4 upwards, its strength is not counted")
        } else if clay {
            neutral(
                "clay: the undrained strength on the block's upright sides counts with its weight; \
                 no drained strength is given for every layer, so there is no second answer",
            )
        } else {
            safe(
                "layers with and without an undrained strength: it counts on the block's upright \
                 sides where it is given, and nothing on the others",
            )
        });
        let holds = match (sand, undrained) {
            (true, Some(u)) if clay => weight.min(u),
            (true, _) | (_, None) => weight,
            (false, Some(u)) => u,
        };
        Ok(Self {
            piles: 0.0,
            sides,
            height,
            weight,
            undrained,
            holds,
            notes,
        })
    }
}

/// Taken wherever pad and piles share a load.
pub fn shared(site: &Site, p: Option<&Piled>) -> Vec<Assumption> {
    let mut out = vec![
        neutral(
            "our own definition, no published source for a footing with micropiles: a stiff pad on \
             springs, each pile along its axis, the ground under the pad pressed by its subgrade \
             modulus and never pulling; each takes its share by its stiffness, and each is held \
             against its own resistance, never the two added",
        ),
        neutral(
            "the weight of the footing and of the ground on its pad acts with the load from the \
             start; the friction on the footing's sides is not counted, it needs centimetres \
             where the piles need millimetres",
        ),
        not_safe(
            "the piles stay as stiff as their steel and grout until they give way; the slip along \
             the grout before that is not calculated, and it moves load to the pad and to the \
             stiffer piles; safe with a stiffness from a load test at that load",
        ),
        not_safe(
            "each pile gives as if it stood alone; close together they move the ground for each \
             other, and the outer ones take more; safe with a factor, or with a stiffness measured \
             on the group",
        ),
    ];
    out.push(not_safe(
        "the pad does not bend; in a thin one the piles nearest to the chimney take more; safe \
         with a pad stiff enough, which is not checked here",
    ));
    out.push(not_safe(
        "ground that settles round the piles drags them down (negative skin friction): that force \
         comes on top of the load, is largest at the top of the bond length, and bends raked piles \
         too; the source has a method (5.17), not built; to be watched in soft clay, silt and \
         peat, under a new fill, and where the groundwater is lowered; safe in ground that does \
         not settle any more, or with that force added to the loads",
    ));
    match p.map(Piled::bed) {
        _ if !site.pad_carries() => out.push(safe(
            "the ground under the pad is not counted on (page Measures, *The ground under the \
             pad*: `pad_carries = false`): the piles take the whole load",
        )),
        Some(Err(m)) => out.push(safe(&format!(
            "for the piles: the ground under the pad is not counted ({m}); they take the whole \
             load",
        ))),
        _ => out.push(not_safe(
            "the ground under the pad takes a share as long as it is as stiff as its subgrade \
             modulus says; ground that settles away or is washed out leaves it to the piles, \
             stiffer ground gives the pad more; safe by the ratio with a pad that carries nothing, \
             given beside, and with the pad calculated for the highest modulus too",
        )),
    }
    out
}

/// How the base holds the pad where the piles' axial forces are looked for.
pub fn sideways() -> Assumption {
    safe(
        "how much of the piles' sideways push the friction under the pad holds is not known: \
         calculated with a base that slides and with one that holds, the worse counts",
    )
}

/// Two piles of a footing where they come nearest to each other, from their
/// heads down to their toes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pair {
    /// Axis to axis, m, and over the larger diameter.
    apart: f64,
    diameters: f64,
    /// Below the pad's underside, m.
    deep: f64,
    /// Their heads, over the larger diameter.
    heads: f64,
    /// One leans towards the other: nearer below than at the heads.
    nearer: bool,
}

/// Below this many diameters the source's values for piles beside each
/// other no longer hold (5.5.1 and 5.19.2).
const CLOSE: f64 = 3.0;

/// Up to this many a pile still weakens the ground of the one behind it
/// (5.19.1).
pub const FAR: f64 = 7.0;

/// Every two piles.
fn pairs(rows: &[PileRow]) -> Vec<Pair> {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let at = |a: [f64; 3], s: f64, d: [f64; 3]| [0, 1, 2].map(|c| a[c] + s * d[c]);
    let piles: Vec<([f64; 3], [f64; 3], f64)> = (rows.iter())
        .flat_map(|row| {
            row.at.iter().map(move |h| {
                let long = row.length.si();
                let d = row.axis().map(|v| v * long);
                ([h[0].si(), h[1].si(), 0.0], d, row.diameter.si())
            })
        })
        .collect();
    let mut out = Vec::new();
    for (k, (p, d, one)) in piles.iter().enumerate() {
        for (q, e, other) in &piles[k + 1..] {
            // Two lengths p + s d and q + t e, s and t from 0 to 1.
            let between = [0, 1, 2].map(|c| p[c] - q[c]);
            let (dd, ee, de) = (dot(*d, *d), dot(*e, *e), dot(*d, *e));
            let (pd, pe) = (dot(*d, between), dot(*e, between));
            let det = dd * ee - de * de;
            let parallel = det <= 1e-9 * dd * ee;
            let s = if !parallel {
                ((de * pe - pd * ee) / det).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // The nearest on the second to it, and back once.
            let t = ((de * s + pe) / ee).clamp(0.0, 1.0);
            let s = ((de * t - pd) / dd).clamp(0.0, 1.0);
            let (a, b) = (at(*p, s, *d), at(*q, t, *e));
            let off = [0, 1, 2].map(|c| a[c] - b[c]);
            let apart = dot(off, off).sqrt();
            let diameters = apart / one.max(*other);
            let heads = dot(between, between).sqrt() / one.max(*other);
            out.push(Pair {
                apart,
                diameters,
                deep: 0.5 * (a[2] + b[2]),
                heads,
                // (Two that lean alike are as far apart at every depth.)
                nearer: !parallel && diameters < heads - 1e-6,
            });
        }
    }
    out
}

/// The pair nearest to each other, in diameters.
fn nearest(pairs: impl IntoIterator<Item = Pair>) -> Option<Pair> {
    (pairs.into_iter()).min_by(|a, b| a.diameters.total_cmp(&b.diameters))
}

/// The nearest of the pairs in each other's shadow that come nearer below
/// than at their heads, by which the shares are counted.
fn nearer(rows: &[PileRow]) -> Option<Pair> {
    let below = |p: &Pair| p.nearer && p.diameters < FAR - 1e-9;
    nearest(pairs(rows).into_iter().filter(below))
}

/// Said where two piles stand closer than the source's values are for;
/// `what` they are.
pub fn close(site: &Site, what: &str) -> Option<Assumption> {
    let n = nearest(pairs(site.piles())).filter(|n| n.diameters < CLOSE - 1e-9)?;
    let place = if n.deep < 0.01 {
        "at their heads".to_owned()
    } else {
        format!("{:.1} m below the pad's underside", n.deep)
    };
    Some(not_safe_here(&format!(
        "two piles are only {:.1} diameters apart ({:.2} m from axis to axis, {place}): {what}; safe \
         with every pile at least {CLOSE:.0} diameters from the next all the way down, or with a \
         load test on the group",
        n.diameters, n.apart
    )))
}

/// Which of a pile's two resistances.
#[derive(Clone, Copy, PartialEq)]
enum Of {
    Ground,
    Steel,
    Buckling,
}

/// The methods of the piles.
pub fn all(site: &Site, input: &Input) -> Vec<MethodResult> {
    vec![
        along(site, input, Of::Ground),
        along(site, input, Of::Steel),
        along(site, input, Of::Buckling),
        bending::method(site, input),
        pulled_up(site, input),
    ]
}

/// The assumptions of what the ground, or the steel, holds.
fn of_pile(site: &Site, of: Of) -> Vec<Assumption> {
    let rows = site.piles();
    if of == Of::Ground {
        let mut out = vec![
            neutral(
                "the bond of every layer is as given with the ground, whole and at once over the \
                 bond length; or what a pile held in a load test (page Measures, *Load test*: \
                 `tested`), instead of it",
            ),
            safe("the toe and the ground above the bond length hold nothing"),
            not_safe(
                "a bond that is not from a load test at this site, with this way of drilling and \
                 grouting, can be far off; safe once piles are tested there",
            ),
            not_safe(
                "piles close together hold less each: the source asks for 3 diameters between them \
                 in sand, and lowers the bond of a pushed group in soft clay under 6 diameters \
                 where the pad has no firm contact; not built; safe with that distance",
            ),
            not_safe(
                "a pushed group can go down as one block, or break through into weaker ground \
                 below; the source has both, not built; safe in ground that gets stronger with the \
                 depth",
            ),
            not_safe(
                "the ground creeps under a lasting force, in soft and plastic clay most; safe with \
                 a load test that holds the load long enough",
            ),
        ];
        if site.along.is_some() {
            out.push(safe(
                "the ground is not the same everywhere: each pile's bond is calculated in the \
                 layers below the foot's middle and in those it goes through along its own axis, \
                 as deep below the surface as it is there, and the lower counts",
            ));
        }
        out.extend(close(
            site,
            "the source asks for 3 diameters between piles in all cases (5.5.1); closer ones hold \
             less each, and nothing is taken off for it",
        ));
        if rows.iter().any(|r| r.tested.is_some()) {
            out.push(not_safe_here(
                "what one tested pile held counts for every pile of its row, and one pile says \
                 little about the spread between them; safe with more tests and a factor",
            ));
        }
        return out;
    }
    if of == Of::Buckling {
        return buckles(site);
    }
    let mut out = vec![
        safe(
            "the steel at its yield strength, in the cased part the lower one of bar and casing \
             for both, as in the source's example; the weaker of the cased and the uncased part \
             counts with the whole force",
        ),
        neutral(
            "the axial force alone, the largest it can be; with the bending, which takes a part of \
             the steel: \"Piles: axial force and bending together\"",
        ),
        neutral("without buckling: \"Piles: buckling in the ground\""),
        not_safe(
            "couplers, the casing's joints and the pile's hold in the pad are not calculated, and \
             steel rusts; safe once they carry at least the forces given, and with the steel left \
             after its life (page Measures, *Area of the bar*: `bar_area`, *Casing*: `casing`)",
        ),
    ];
    if rows.iter().any(|r| r.grout_strength.is_none()) {
        out.push(safe(
            "no grout strength is given: only the steel carries a push",
        ));
    }
    out
}

/// What is not known of the ground beside piles closer than that.
const SHADOW: &str = "the shares of the ground left to piles in each other's shadow are the \
                          source's for 3 diameters (5.19.2); closer ones have less left, and \
                          nothing more is taken off";

/// [`close`] for the shares left to piles in each other's shadow; and where
/// a pair comes nearer below its heads than the shares are counted with,
/// also beside another pair that is nearer still.
pub fn shadowed(site: &Site) -> Vec<Assumption> {
    let mut out: Vec<Assumption> = close(site, SHADOW).into_iter().collect();
    // (The pair said to be too close already is not said twice.)
    let least = nearest(pairs(site.piles())).filter(|_| !out.is_empty());
    if let Some(n) = nearer(site.piles()).filter(|n| Some(*n) != least) {
        out.push(not_safe_here(&format!(
            "the shares of the ground left to piles in each other's shadow are counted by the \
             distance of their heads; two that lean come nearer below: {:.1} diameters at their \
             heads, {:.1} at {:.1} m below the pad's underside, and less of the ground can be left \
             there; safe with every pile at least {FAR:.0} diameters from the next all the way \
             down",
            n.heads, n.diameters, n.deep
        )));
    }
    out
}

/// How near the borders of the layers and the end of a casing are taken to be
/// known.
fn borders(site: &Site) -> Assumption {
    match (site.ground.borders_within.as_ref()).map(|w| w.value.si()) {
        Some(0.0) => not_safe_here(
            "the borders between the layers and the end of a casing are taken as lying exactly as \
             given (page Ground layers, *Borders known to within*: `borders_within = \"0 m\"`): a \
             soft layer a little thicker, or a casing that ends in it, lets a pile buckle sooner; \
             safe with how near they are known",
        ),
        of => {
            let far = of.unwrap_or(bending::WITHIN);
            let whence = if of.is_some() {
                "as the ground's file says"
            } else {
                "taken where the ground's file does not say how near they are known (page Ground \
                 layers, *Borders known to within*: `borders_within`)"
            };
            safe(&format!(
                "beside each place of a pile the softest ground up to {far} m above and below it, \
                 and a casing that ends {far} m higher: the borders between the layers can lie \
                 otherwise than given; {whence}"
            ))
        }
    }
}

/// The assumptions of a pile that buckles in the ground.
fn buckles(site: &Site) -> Vec<Assumption> {
    let mut out = vec![
        neutral(
            "the ground beside holds the pile as springs; the push that buckles it is solved for the \
             whole pile in the springs beside it as they change with the depth, and is never taken \
             above what even ground as firm as the firmest beside it gives (equation 5-28 at its \
             lowest)",
        ),
        borders(site),
        safe(
            "the push is whole down to the toe, though the ground takes it off over the bond length, \
             and 1 % is taken off what is found: finer elements would find a little less",
        ),
        safe(
            "each part of a pile, casing or bar, is held against the push that buckles the whole pile",
        ),
        neutral(
            "the pad moves aside and tips as its piles let it, all of them pushed to the same share \
             of what buckles each in a pad that cannot move; piles pushed less hold it better. The \
             load leans on as the pad tips, at the height it acts at",
        ),
        safe(
            "only the steel is stiff, the grout is left out; the source's column curve (equations \
             5-31 and 5-32) with the whole strength of steel and grout, also where the source \
             lets a pile off (equation 5-29)",
        ),
        not_safe(
            "the ground is taken as elastic: soft clay creeps under a lasting push, and ground \
             that liquefies or is washed out holds nothing; safe with a subgrade modulus for \
             lasting loads, and without such ground",
        ),
        not_safe(
            "a pile through a hole in the rock or a void stands free there; the source has the \
             column without any ground for it, not built; safe where none is found",
        ),
        safe(
            "piles in each other's shadow: of the ground beside each 0.8, 0.4 or 0.3 is left, as for \
             the bending (5.19.2); which way they buckle is not known, the least for any way counts. \
             The source gives these shares for a force from the side and says nothing of buckling",
        ),
    ];
    out.extend(bending::heads_held(site));
    out.extend(bending::along_the_axes(site));
    out.extend(shadowed(site));
    if (site.piles().iter())
        .filter_map(|r| r.casing.as_ref())
        .any(|c| c.threaded.is_none())
    {
        out.push(not_safe_here(
            "whether the casing is screwed together is not said (page Measures, *Its pieces*: \
             `threaded`), and it is taken as whole; a thread leaves half the wall; safe with it \
             given",
        ));
    }
    out
}

/// The piles' axial forces against what the ground holds on them, or
/// against their steel.
fn along(site: &Site, input: &Input, of: Of) -> MethodResult {
    let piled = Piled::waters(site);
    let first = piled.as_ref().ok().and_then(|p| p.first());
    let mut assumptions = shared(site, first.map(|(_, p)| p));
    assumptions.extend([sideways(), footings::waters()]);
    assumptions.extend(of_pile(site, of));
    if site.piles().iter().any(|r| r.grout_elasticity.is_none()) {
        assumptions.push(not_safe_here(
            "no elasticity of the grout is given: only the steel is stiff, and a pushed pile is \
             stiffer and takes more from the pad; safe with it given, or by the ratio with a pad \
             that carries nothing",
        ));
    }
    let (id, title, source) = match of {
        Of::Ground => (
            "pile-bond",
            "Piles: what the ground holds on them",
            "FHWA NHI-05-039, Micropile Design and Construction (2005), equation 5-9; movement \
             5-19 to 5-22",
        ),
        Of::Buckling => (
            "pile-buckling",
            "Piles: buckling in the ground",
            "FHWA NHI-05-039, Micropile Design and Construction (2005), 5.20, equations 5-28, 5-31 \
             and 5-32; at a thread 5-26; movement 5-19 to 5-22",
        ),
        Of::Steel => (
            "pile-steel",
            "Piles: steel and grout",
            "FHWA NHI-05-039, Micropile Design and Construction (2005), equations 5-23 and 5-24, \
             sample problem 1; movement 5-19 to 5-22",
        ),
    };
    Method {
        id,
        title,
        source,
        kind: Kind::Failure,
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let states = piled?;
            let (buckled, holds, says) = if of == Of::Buckling {
                let b = bending::buckling(site, &states[0].1)?;
                (b.carries, b.inputs, b.notes)
            } else {
                Default::default()
            };
            // The pile that is nearest to what it holds: the share, which.
            let worst = |p: &Piled, s: &Shares| {
                (s.piles.iter().zip(&p.piles).enumerate())
                    .map(|(k, (n, pile))| {
                        let r = match of {
                            Of::Ground => pile.bond,
                            Of::Steel => pile.steel,
                            Of::Buckling => buckled[k],
                        }[usize::from(*n > 0.0)];
                        (n.abs() / r, k, r)
                    })
                    .fold(
                        (0.0, 0, f64::INFINITY),
                        |a, b| if b.0 > a.0 { b } else { a },
                    )
            };
            let cases = cases(site, input, |r, _, load| {
                footings::worse(&states, r, |(site, p), r| {
                    let slides = match p.shares(site, load, Base::Slides) {
                        Ok(s) => s,
                        Err(why) => {
                            r.open = Some(not_held(&why));
                            return;
                        }
                    };
                    if of == Of::Ground {
                        let all = [
                            Some(slides.clone()),
                            p.shares(site, load, Base::Holds).ok(),
                            p.alone(site, load).ok(),
                        ];
                        let over = site.over_the_pad().unwrap_or(0.0);
                        (r.base)
                            .extend(all.iter().flatten().map(|s| p.on_base(s, None, load, over)));
                    }
                    if of == Of::Steel && slides.left != [0.0; 2] {
                        r.notes.push(BENDS.into());
                    }
                    let holds = (p.shares(site, load, Base::Holds).ok()).filter(|h| {
                        p.group.bed.is_some() && worst(p, h).0 > worst(p, &slides).0 * SAME
                    });
                    if holds.is_some() {
                        r.notes.push(HOLDS.into());
                    }
                    let shares = holds.unwrap_or(slides);
                    let (share, k, most) = worst(p, &shares);
                    r.factor(over(1.0, share));
                    r.resistance = None;
                    let n = shares.piles[k];
                    let way = if n > 0.0 { "push on" } else { "pull on" };
                    let movement = n / p.group.piles[k].stiffness[usize::from(n > 0.0)];
                    r.values.extend([
                        value(
                            &format!("{way} the pile nearest to its limit, {}", p.piles[k].title),
                            "N",
                            n.abs(),
                            "N",
                        ),
                        value("what it holds", "R", most, "N"),
                        value("its head goes in by (out: below 0)", "s", movement, "m"),
                    ]);
                    r.values.extend(shares_of(&shares));
                    if share == f64::INFINITY {
                        r.no_resistance = true;
                        r.notes.push(
                            "NOT CALCULATED: the piles do not hold the pad as they are pushed: \
                             their heads turn freely in it, or nobody said that they cannot, and \
                             nothing else keeps it from tipping or going aside"
                                .into(),
                        );
                    } else if n > 0.0 {
                        r.notes.extend(says.iter().map(|&s| s.into()));
                    }
                });
                if states[0].1.group.bed.is_some() && r.open.is_none() {
                    without_pad(&states, r, load, &worst);
                }
                Ok(())
            })?;
            let mut inputs = Vec::new();
            for (k, (site, p)) in states.into_iter().enumerate() {
                let held = Held::of(site)?;
                if k == 0 {
                    inputs = p.inputs;
                    inputs.extend(held.values());
                } else {
                    inputs.push(footings::full_weight(&held));
                }
            }
            inputs.extend(holds);
            Ok((inputs, cases))
        },
    )
}

/// What the piles would have to hold if the ground under the pad carried
/// nothing: the worse state of the groundwater.
fn without_pad(
    states: &[(&Site, Piled)],
    r: &mut CaseResult,
    load: &FootLoad,
    worst: &dyn Fn(&Piled, &Shares) -> (f64, usize, f64),
) {
    let (mut ratio, mut left): (Option<f64>, f64) = (None, 0.0);
    for (site, p) in states {
        match p.alone(site, load) {
            Ok(a) => {
                ratio = Some(worst(p, &a).0.max(ratio.unwrap_or(0.0)));
                left = left.max(a.left[0].hypot(a.left[1]));
            }
            Err(why) => {
                r.notes.push(format!(
                    "NOT ON THE SAFE SIDE: without the ground under the pad {why}; ground that \
                     settles away or is washed out takes the footing with it; safe with piles that \
                     hold the load alone"
                ));
                return;
            }
        }
    }
    r.values
        .extend(ratio.map(|a| value("ratio with a pad that carries nothing", "", a, "")));
    if left > 0.0 {
        r.notes.push(format!(
            "without the ground under the pad {:.1} kN of the horizontal force are not held along \
             the piles' axes: they bend, see \"Piles: axial force and bending together\"",
            left / 1e3
        ));
    }
}

/// Said where the state with a base that holds is the worse one.
const HOLDS: &str = "the worse of two: a base that holds the pad sideways (with one that slides \
                     the piles have less)";

/// Said where the piles leave a horizontal force.
const BENDS: &str = "the piles take no more of the horizontal force than their axes allow; the \
     rest bends them, or the base holds it: see \"Piles: axial force and bending together\" and \
     \"Sliding on the base\"";

/// Said where neither piles nor pad hold a load.
pub fn not_held(why: &str) -> String {
    if why == NOT_SETTLED {
        return format!(
            "NOT ON THE SAFE SIDE: {why}; pad and piles can fail under it; safe once it is shown \
             another way"
        );
    }
    format!(
        "NOT ON THE SAFE SIDE: {why}. One pile, or one row, holds no moment about itself: the \
         piles would have to bend and the ground beside to push back, and that is not calculated; \
         safe with piles on both sides of the middle, or once it is shown another way"
    )
}

/// How a load was shared.
fn shares_of(s: &Shares) -> Vec<Value> {
    let most = |f: fn(f64, f64) -> f64| s.piles.iter().copied().fold(0.0, f);
    let mut out = vec![
        value("largest push on a pile", "", most(f64::max), "N"),
        value("largest pull on a pile", "", -most(f64::min), "N"),
        value("push of the pad on the ground", "N_b", s.pad, "N"),
        value(
            "horizontal force the piles do not take",
            "H_b",
            s.left[0].hypot(s.left[1]),
            "N",
        ),
    ];
    if let Some(w) = s.settles {
        out.push(value(
            "the pad's middle goes down by (up: below 0)",
            "w",
            w,
            "m",
        ));
    }
    out
}

fn pulled_up(site: &Site, input: &Input) -> MethodResult {
    let ran = Held::of(site)
        .and_then(|h| Piled::new(site, &h).map(|p| (h, p)))
        .and_then(|(h, p)| p.uplift(site).map(|u| (h, p, u)));
    let mut assumptions = vec![
        neutral(
            "the weights and the lower of two: all piles together, and the ground they stand in \
             lifted as one block. The sides of the footing are not counted beside them",
        ),
        not_safe(
            "all piles hold with their whole resistance at once; under a moment one of them \
             gives way first; safe only together with the force on each pile",
        ),
        safe(
            "the block reaches down to the shortest pile, and is as wide as the heads or the toes",
        ),
        not_safe(
            "the pull is what is left after the structure's own weight in the load case: a factor \
             on what is left looks larger than one with that weight counted as resistance; safe \
             with load cases in which the weight has the factor a norm asks for where it helps",
        ),
    ];
    if let Ok((_, p, (_, block))) = &ran
        && p.piles.len() > 1
    {
        assumptions.extend(block.notes.iter().cloned());
    }
    Method {
        id: "pile-uplift",
        title: "Pulled up: weight, and the piles or the ground they stand in",
        source: "FHWA NHI-05-039, Micropile Design and Construction (2005), 5.9.4, equations 5-16 \
                 and 5-17",
        kind: Kind::Failure,
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let (held, p, (most, block)) = ran?;
            let mut inputs = held.values().to_vec();
            inputs.push(value("all piles hold, upright", "Σ R", block.piles, "N"));
            if p.piles.len() > 1 {
                inputs.extend([
                    value("block of ground across the line", "X", block.sides[0], "m"),
                    value("block of ground along the line", "Y", block.sides[1], "m"),
                    value("its height", "Z", block.height, "m"),
                    value("its weight", "W_b", block.weight, "N"),
                ]);
                inputs.extend(block.undrained.map(|u| {
                    value(
                        "undrained strength on its upright sides, with the weight between",
                        "",
                        u,
                        "N",
                    )
                }));
                inputs.push(value("the block holds", "Q_ug", block.holds, "N"));
            }
            inputs.push(value("resistance to the pull", "Q_u", most, "N"));
            let cases = cases(site, input, |r, _, load| {
                r.factor(over(most, load.uplift()));
                r.resistance = None;
                r.values.extend([
                    value("pull", "T", load.uplift(), "N"),
                    value("resistance to it", "Q_u", most, "N"),
                ]);
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    )
}

/// What a footing on piles leaves out, beside what every footing does.
pub const LEAVES_OUT: [&str; 2] = [
    "NOT ON THE SAFE SIDE: the reinforcement of the pad round the piles' heads, which carries \
     their forces and moments into it, is not calculated; safe once it is shown",
    "NOT ON THE SAFE SIDE: no measured footing on micropiles with all its data was found; the \
     sharing between pad and piles is held against hand calculations only; safe with a load test \
     at the site",
];

#[cfg(test)]
mod tests {
    use ohl_foundation_model::foundation::FoundationType;

    use super::*;

    fn near(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
    }

    /// Sample problem 1 of FHWA NHI-05-039, pages D-10 to D-15: the casing
    /// less what rusts, 3.6 m to the gravel and 1 m into it, 7.5 m bonded.
    /// Its numbers are allowable ones: 0.55 of the yield strength in
    /// tension, half of the bond.
    #[test]
    fn the_pile_of_the_manuals_sample_problem() {
        let f = FoundationType::parse(
            r#"
            id = "abutment"
            [footing]
            length = "2 m"
            width = "3 m"
            pad_height = "0.75 m"
            chimney_width = "1 m"
            depth = "1 m"
            [[footing.pile]]
            at = [["0 m", "0 m"]]
            length = "12.1 m"
            bond_length = "7.5 m"
            diameter = "191 mm"
            bar_area = "1452 mm2"
            bar_yield = "520 MPa"
            elasticity = "200 GPa"
            grout_strength = "34.5 MPa"
            grout_elasticity = "31 GPa"
            casing = { diameter = "137.8 mm", wall = "7.9 mm", length = "4.6 m", yield = "241 MPa" }
            "#,
        )
        .unwrap();
        let row = &f.footing.as_ref().unwrap().piles[0];
        let (cased, bare) = row.sections();
        let cased = cased.unwrap();
        near(cased.casing, 3224e-6, 1e-3);
        near(cased.grout, 10_240e-6, 1e-3);
        near(bare.grout, 27_200e-6, 1e-3);
        near(0.55 * carries(&cased, 241e6, 34.5e6)[0], 620e3, 1e-3);
        near(0.55 * carries(&bare, 520e6, 34.5e6)[0], 415e3, 1e-3);
        // The weaker of both counts, pulled the bar alone: 755 kN.
        let s = steel(row).unwrap();
        near(s[0], 520e6 * 1452e-6, 1e-9);
        near(
            s[1],
            0.85 * 34.5e6 * cased.grout + 241e6 * (cased.bar + cased.casing),
            1e-9,
        );
        // 595 kN push it in by 2.2 mm over the casing, 2.0 mm below.
        let gives = 595e3 / stiffness(row).unwrap()[1];
        near(
            gives,
            595.0 / 1_252_000.0 * 4.6 + 595.0 / 1_133_000.0 * 3.75,
            2e-3,
        );
        near(gives, 4.2e-3, 2e-2);
    }

    /// Two piles 1 m apart at their heads: upright, crossing below, and
    /// splayed; and three of which two are close.
    #[test]
    fn where_piles_come_nearest() {
        let rows = |piles: &str| {
            let f = FoundationType::parse(&format!(
                r#"
                id = "group"
                [footing]
                length = "2 m"
                width = "2 m"
                pad_height = "0.75 m"
                chimney_width = "1 m"
                depth = "1 m"
                {piles}
                "#
            ));
            f.unwrap().footing.unwrap().piles
        };
        let row = |at: &str, more: &str| {
            format!(
                r#"
                [[footing.pile]]
                at = [{at}]
                length = "10 m"
                bond_length = "5 m"
                diameter = "200 mm"
                bar_area = "1452 mm2"
                bar_yield = "520 MPa"
                elasticity = "200 GPa"
                {more}
                "#
            )
        };
        let (left, right) = (r#"["-0.5 m", "0 m"]"#, r#"["0.5 m", "0 m"]"#);
        assert_eq!(nearest(pairs(&rows(&row(left, "")))), None);
        let n = nearest(pairs(&rows(&row(&format!("{left}, {right}"), "")))).unwrap();
        near(n.apart, 1.0, 1e-12);
        near(n.diameters, 5.0, 1e-12);
        assert_eq!(n.deep, 0.0);
        let raked = |one: &str, other: &str| {
            let way = |w: &str| format!("rake = \"10 deg\"\ntowards = \"{w} deg\"");
            nearest(pairs(&rows(
                &(row(left, &way(one)) + &row(right, &way(other))),
            )))
            .unwrap()
        };
        // Towards each other they meet 0.5 / tan 10° down.
        let n = raked("90", "270");
        assert!(n.apart < 1e-9);
        near(n.deep, 0.5 / 10f64.to_radians().tan(), 1e-9);
        // Away from each other the heads are nearest.
        let n = raked("270", "90");
        near(n.apart, 1.0, 1e-12);
        assert_eq!(n.deep, 0.0);
        // Past each other, one ahead and one back: at the heads again.
        near(raked("0", "180").apart, 1.0, 1e-12);
        let three = format!(r#"{left}, {right}, ["0.5 m", "0.5 m"]"#);
        near(
            nearest(pairs(&rows(&row(&three, "")))).unwrap().diameters,
            2.5,
            1e-12,
        );
        // Upright ones 0.7 m apart (3.5 diameters: nothing to say), and two
        // 1.6 m apart (8) that lean towards each other by 1 to 12.5 and are
        // 0.8 m (4) apart at 5 m, their length: those are said.
        let short = |s: String| {
            s.replace("\"10 m\"", "\"5.016 m\"")
                .replace("\"5 m\"", "\"3 m\"")
        };
        let upright = row(r#"["-0.35 m", "-0.6 m"], ["0.35 m", "-0.6 m"]"#, "");
        let lean = |x: &str, to: &str| {
            let rake = (0.08f64).atan().to_degrees();
            let more = format!("rake = \"{rake} deg\"\ntowards = \"{to} deg\"");
            short(row(&format!(r#"["{x} m", "0.9 m"]"#), &more))
        };
        let both = rows(&(upright.clone() + &lean("-0.8", "90") + &lean("0.8", "270")));
        near(nearest(pairs(&both)).unwrap().diameters, 3.5, 1e-9);
        let n = nearer(&both).unwrap();
        near(n.heads, 8.0, 1e-9);
        near(n.diameters, 4.0, 1e-3);
        near(n.deep, 5.0, 1e-3);
        // Leaning alike, or apart: no nearer than at the heads.
        let alike = lean("-0.8", "90") + &lean("0.4", "90");
        assert_eq!(nearer(&rows(&(upright + &alike))), None);
        let apart = lean("-0.5", "270") + &lean("0.5", "90");
        assert_eq!(nearer(&rows(&apart)), None);
    }

    /// 1 m² that opens 1 to 4 over 4 m to 9 m²: (1 + 9 + 3) / 3 × 4 m³
    /// (equation 5-17), whole or cut in layers.
    #[test]
    fn the_block_that_opens_is_the_manuals() {
        let part = |from, to| Below {
            from,
            to,
            weight: 10e3,
            friction: true,
            undrained: None,
        };
        let volume = 4.0 / 3.0 * 13.0;
        near(
            weight_of(&[part(0.0, 4.0)], [1.0; 2], 4.0, OPENS),
            10e3 * volume,
            1e-12,
        );
        let two = [part(0.0, 1.5), part(1.5, 4.0)];
        near(weight_of(&two, [1.0; 2], 4.0, OPENS), 10e3 * volume, 1e-12);
        near(weight_of(&two, [1.0; 2], 4.0, 0.0), 40e3, 1e-12);
    }
}
