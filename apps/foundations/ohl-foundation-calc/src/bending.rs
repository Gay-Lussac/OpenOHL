// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Micropiles that bend: what they take of a footing's horizontal force and
//! moment across their axes, and their steel under the axial force and the
//! bending together. After FHWA NHI-05-039, *Micropile Design and
//! Construction* (2005), 5.18 and 5.19; the piles in the ground are the
//! bending pole's beams ([`crate::beam`]), their heads move with the pad
//! ([`crate::group`]).

use std::f64::consts::PI;

use ohl_core::units::Stress;
use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::origin::Missing;
use ohl_foundation_model::piles::{PileHead, PileRow};

use crate::beam::{Beam, Head, Solved, Yielding};
use crate::fine::Fine;
use crate::footings::{self, over, waters};
use crate::group::{Base, Group, Load, Shares};
use crate::methods::{
    Method, SOFTER_CLAY, SOFTER_SAND, both, cases_at_once, neutral, not_safe, not_safe_here, safe,
};
use crate::piled::{self, Piled, carries, not_held};
use crate::result::{Assumption, CaseResult, Kind, MethodResult, OnBase, Value};
use crate::site::Site;
use crate::{Input, value};

/// The method's id.
pub(crate) const ID: &str = "pile-bending";

/// Rounds until springs, shares and pushes have settled, at most.
const ROUNDS: usize = 2000;
/// Their change in a round over the loads at which they have.
const SETTLED: f64 = 1e-5;
/// A head that has gone this part of the pile's length aside: the ground
/// has given way.
const GONE: f64 = 0.1;

/// Within these distances piles weaken the ground for each other: in the
/// direction of the force and across it, in diameters (5.19.1).
const REACH: [f64; 2] = [7.0, 3.0];
/// What is left of the ground's push on the first row that way, the second,
/// and all behind it (5.19.2, step 2 b).
const LEFT: [f64; 3] = [0.8, 0.4, 0.3];

/// The upper or the lower part of a pile: from, to along it, m.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    from: f64,
    to: f64,
    /// Bending stiffness of the steel alone, and with the whole grout, N·m².
    bending: [f64; 2],
    /// What it carries pulled and pushed, N (pushed: before it buckles,
    /// [`Self::buckled`]).
    along: [f64; 2],
    /// Bending stiffness of the steel, at a thread where there are any,
    /// N·m².
    thin: f64,
    /// The moment its steel carries alone, N·m.
    moment: f64,
    /// What that steel is.
    name: &'static str,
}

/// I of a full circle.
fn turning(diameter: f64) -> f64 {
    PI / 64.0 * diameter.powi(4)
}

impl Part {
    /// The push that buckles it in the ground, in as many waves as it takes,
    /// N: the least value of equation 5-28 for any length, 2 √(E I E_s), the
    /// one behind equation 5-29. `beam` is the pile in its ground, of which
    /// the share `left` is left beside other piles; its softest place in this
    /// part counts.
    fn buckles_at(&self, beam: &Beam, left: f64) -> f64 {
        let soft = (beam.stretches.iter())
            .filter(|s| s.from < self.to && s.to > self.from)
            .flat_map(|s| s.springs)
            .fold(f64::INFINITY, f64::min);
        2.0 * (self.thin * soft * left).sqrt()
    }

    /// The most it carries pushed in that ground, N: the source's column
    /// curve (equations 5-31 and 5-32) written with the push that buckles it.
    fn buckled(&self, beam: &Beam, left: f64) -> f64 {
        self.pushed(self.buckles_at(beam, left))
    }

    /// The same where it buckles at `critical`, N.
    fn pushed(&self, critical: f64) -> f64 {
        let whole = self.along[1];
        if critical >= whole / 2.0 {
            whole * (1.0 - whole / (4.0 * critical))
        } else {
            critical
        }
    }
}

/// Per pile what its steel and grout carry pulled, and pushed in ground that
/// may let it buckle, N; and the values that go with it. `plan`: per pile its
/// head and its diameter ([`Piled::plan`]). Which way they buckle is not
/// known: the least that is left of the ground beside each, any way, counts,
/// and for a row the least of its piles.
pub fn buckling(
    site: &Site,
    plan: &[([f64; 2], f64)],
) -> Result<(Vec<[f64; 2]>, Vec<Value>), Missing> {
    let across = Across::new(site)?;
    let mut inputs = Vec::new();
    let mut rows = Vec::new();
    let least_left = any_way(plan);
    for (k, row) in site.piles().iter().enumerate() {
        let title = row.title(k);
        let left = (across.row.iter().zip(&least_left))
            .filter(|(row, _)| **row == k)
            .fold(1.0, |a: f64, (_, l)| a.min(*l));
        inputs.push(value(
            &format!("a pile of {title}: left of the ground beside it in the shadow of others"),
            "P_m",
            left,
            "",
        ));
        let mut least = [f64::INFINITY; 2];
        for p in &across.parts[k] {
            let of = |what: &str| format!("a pile of {title}, {} part: {what}", p.name);
            // (Below the foot's middle, and along the axis of each of its piles.)
            let at = |sets: &[Set]| {
                (sets.iter())
                    .flat_map(|set| set.beams.iter().zip(&across.row))
                    .filter(|(_, row)| **row == k)
                    .map(|([beam, _], _)| p.buckles_at(beam, left))
                    .fold(f64::INFINITY, f64::min)
            };
            let (critical, below) = (at(&across.sets), at(&across.sets[..1]));
            if critical < below {
                inputs.push(value(
                    &of("with the ground below the foot's middle it buckled at"),
                    "P_cr,0",
                    below,
                    "N",
                ));
            }
            inputs.extend([
                value(
                    &of("carries pushed, held all along"),
                    "R_c",
                    p.along[1],
                    "N",
                ),
                value(
                    &of("buckles in its softest ground at"),
                    "P_cr",
                    critical,
                    "N",
                ),
                value(&of("carries pushed there"), "R_b", p.pushed(critical), "N"),
            ]);
            least = [least[0].min(p.along[0]), least[1].min(p.pushed(critical))];
        }
        rows.push(least);
    }
    let piles = across.row.iter().map(|k| rows[*k]).collect();
    Ok((piles, inputs))
}

/// The cased part (none: it has none) and the one below it (none: the
/// casing reaches the toe). In bending the casing alone counts, or below it
/// the bar alone; a threaded casing with half its wall (equations 5-4 and
/// 5-26).
fn parts(row: &PileRow) -> Result<Vec<Part>, Missing> {
    let missing = |what: &str| Missing {
        what: what.into(),
        of: "the micropiles".into(),
    };
    let bar_yields = (row.bar_yield).ok_or_else(|| missing("yield strength of the bar"))?;
    let elastic = (row.elasticity.map(Stress::si))
        .ok_or_else(|| missing("elasticity of the steel (for the bending)"))?;
    let of_grout = row.grout_elasticity.map_or(0.0, Stress::si);
    let grout = row.grout_strength.map_or(0.0, Stress::si);
    let (cased, below) = row.sections();
    let bar = (4.0 / PI * row.bar()).sqrt();
    let (long, casing) = (row.length.si(), row.casing.map_or(0.0, |c| c.length.si()));
    let mut out = Vec::new();
    if let (Some(s), Some(c)) = (cased, row.casing) {
        let (outer, wall) = (c.diameter.si(), c.wall.si());
        let inside = outer - 2.0 * wall;
        let steel = elastic * (turning(outer) - turning(inside) + turning(bar));
        let counted = if c.threaded == Some(true) {
            outer - wall
        } else {
            outer
        };
        let modulus = (turning(counted) - turning(inside)) / (counted / 2.0);
        out.push(Part {
            from: 0.0,
            to: casing,
            bending: [steel, steel + of_grout * (turning(inside) - turning(bar))],
            along: carries(&s, bar_yields.si().min(c.yields_at.si()), grout),
            moment: modulus * c.yields_at.si(),
            thin: elastic * (turning(counted) - turning(inside) + turning(bar)),
            name: "casing",
        });
    }
    if casing < long {
        let steel = elastic * turning(bar);
        out.push(Part {
            from: casing,
            to: long,
            bending: [
                steel,
                steel + of_grout * (turning(row.diameter.si()) - turning(bar)),
            ],
            along: carries(&below, bar_yields.si(), grout),
            moment: turning(bar) / (bar / 2.0) * bar_yields.si(),
            thin: steel,
            name: "bar",
        });
    }
    Ok(out)
}

/// What is left of the ground's push on every pile when the group is pushed
/// `towards`: by its row that way, the first, the second and all others;
/// whole where no other pile is near.
fn shadows(piles: &[([f64; 2], f64)], towards: [f64; 2]) -> Vec<f64> {
    let size = towards[0].hypot(towards[1]);
    if size == 0.0 {
        return shadows(piles, [1.0, 0.0]);
    }
    let t = towards.map(|v| v / size);
    // How far j is ahead of i and beside it, in diameters of the larger.
    let apart = |i: usize, j: usize| {
        let d = piles[i].1.max(piles[j].1);
        let [x, y] = [0, 1].map(|c| (piles[j].0[c] - piles[i].0[c]) / d);
        [x * t[0] + y * t[1], (x * t[1] - y * t[0]).abs()]
    };
    let near = |i: usize, j: usize| {
        let [ahead, beside] = apart(i, j);
        i != j && ahead.abs() <= REACH[0] && beside <= REACH[1]
    };
    let n = piles.len();
    // From the front.
    let mut order: Vec<usize> = (0..n).collect();
    let along = |i: &usize| piles[*i].0[0] * t[0] + piles[*i].0[1] * t[1];
    order.sort_by(|a, b| along(b).total_cmp(&along(a)));
    let mut row = vec![0; n];
    for &i in &order {
        row[i] = (0..n)
            .filter(|&j| near(i, j) && apart(i, j)[0] > 0.5)
            .map(|j| row[j] + 1)
            .max()
            .unwrap_or(0);
    }
    (0..n)
        .map(|i| {
            if (0..n).any(|j| near(i, j)) {
                LEFT[row[i].min(2)]
            } else {
                1.0
            }
        })
        .collect()
}

/// The least that is left of the ground beside every pile, whichever way the
/// group moves: the ways from pile to pile, and every 5° between.
fn any_way(piles: &[([f64; 2], f64)]) -> Vec<f64> {
    let ways = (piles.iter())
        .flat_map(|(a, _)| (piles.iter()).map(move |(b, _)| [b[0] - a[0], b[1] - a[1]]))
        .filter(|way| *way != [0.0; 2])
        .chain((0..72).map(|k| {
            let (sin, cos) = (f64::from(k) * PI / 36.0).sin_cos();
            [cos, sin]
        }));
    let mut out = vec![1.0; piles.len()];
    for way in ways {
        for (out, left) in out.iter_mut().zip(shadows(piles, way)) {
            *out = f64::min(*out, left);
        }
    }
    out
}

/// Why pad and piles do not stand.
#[derive(Debug)]
pub(crate) enum Falls {
    /// The ground beside the piles gives way, or a pile buckles.
    GivesWay,
    /// The rounds ended first.
    NotSettled,
    /// The arithmetic does not hold, in words.
    Rough(String),
    /// Nothing holds the load, in words.
    Held(String),
}

/// Pad and piles under a load.
pub(crate) struct Bent {
    pub shares: Shares,
    pub piles: Vec<(Solved, [Head; 2])>,
}

/// Pad and piles in equilibrium: every pile a spring along its axis and a
/// beam across it, its head moved by the pad; the springs of the ground,
/// the shares and the pushes that bend the piles further settle together.
/// Each beam with where its bond length begins, m along it, over which the
/// push in it falls to nothing. `hinged`: the piles whose heads turn freely.
fn bend(group: &Group, load: &Load, beams: &[(Beam, f64)], hinged: &[bool]) -> Result<Bent, Falls> {
    bend_in(group, load, beams, hinged, Fine::RULE)
}

/// The same, as finely as `fine` says.
pub(crate) fn bend_in(
    group: &Group,
    load: &Load,
    beams: &[(Beam, f64)],
    hinged: &[bool],
    fine: Fine,
) -> Result<Bent, Falls> {
    let mut group = group.clone();
    let mut beams: Vec<Yielding> = beams
        .iter()
        .map(|(b, from)| Yielding::divided(b, *from, fine))
        .collect();
    let [h, m] = [
        load.force[0].hypot(load.force[1]),
        load.moment[0].hypot(load.moment[1]).hypot(load.moment[2]),
    ];
    let size = h + m + 1e-3 * load.down.abs();
    if size == 0.0 {
        return Err(Falls::Held("there is no load".into()));
    }
    let mut before = vec![0.0; beams.len()];
    for _ in 0..fine.rounds(ROUNDS) {
        for ((pile, beam), hinged) in group.piles.iter_mut().zip(&mut beams).zip(hinged) {
            let k = beam.answer().map_err(|_| Falls::GivesWay)?;
            if *hinged && k.moment_per_lean <= 0.0 {
                return Err(Falls::GivesWay);
            }
            pile.across = Some(if *hinged { k.hinged() } else { k });
        }
        let shares = group.solve(load, Base::Slides).map_err(Falls::Held)?;
        let mut change = 0.0;
        let mut heads = Vec::with_capacity(beams.len());
        for (k, (pile, beam)) in group.piles.iter().zip(&mut beams).enumerate() {
            let moved = pile.moved(&shares.movement);
            let of = pile.across.unwrap_or_default();
            let head = moved.map(|m| of.pushed(m));
            if moved[0][0].hypot(moved[1][0]) > GONE * beam.length() {
                return Err(Falls::GivesWay);
            }
            // (An upright pull straightens it: left out.)
            let push = shares.piles[k].max(0.0);
            change += beam.soften(head) + (push - before[k]).abs() * 1e-2;
            before[k] = push;
            heads.push(head);
        }
        if change <= SETTLED * fine.near * size {
            if !group.stands(&shares.movement, Base::Slides) {
                return Err(Falls::GivesWay);
            }
            let piles = (beams.into_iter().zip(heads))
                .map(|(b, h)| b.solved(h).map(|s| (s, h)))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| Falls::Rough(e.to_string()))?;
            return Ok(Bent { shares, piles });
        }
        for (beam, push) in beams.iter_mut().zip(&before) {
            beam.pushed_down(*push);
        }
    }
    Err(Falls::NotSettled)
}

/// The place where a pile's steel is nearest to its limit.
struct Worst {
    ratio: f64,
    pile: usize,
    part: Part,
    depth: f64,
    moment: f64,
}

/// A way the piles are calculated: grout whole or not counted, heads that
/// can turn or not, and which of [`Across::sets`].
#[derive(Clone, Copy, PartialEq)]
struct Way {
    whole: bool,
    hinged: bool,
    set: usize,
}

/// The piles of a footing as beams in their ground.
#[derive(Clone)]
struct Set {
    /// Not in the ground below the foot's middle, but along its own axis each.
    along: bool,
    /// The way the surface falls to, from ahead to the right (none: as given).
    falls: Option<f64>,
    /// Per pile, steel alone and with the grout, as if no other were near.
    beams: Vec<[Beam; 2]>,
}

/// Two sets of beams push back the same.
fn alike(a: &[[Beam; 2]], b: &[[Beam; 2]]) -> bool {
    let near = |a: [f64; 2], b: [f64; 2]| {
        (a.iter().zip(b)).all(|(a, b)| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()))
    };
    (a.iter().zip(b)).all(|([a, _], [b, _])| {
        a.stretches.len() == b.stretches.len()
            && (a.stretches.iter().zip(&b.stretches)).all(|(a, b)| {
                near([a.from, a.to], [b.from, b.to])
                    && near(a.springs, b.springs)
                    && near(a.limits.unwrap_or_default(), b.limits.unwrap_or_default())
                    && a.limits.is_some() == b.limits.is_some()
            })
    })
}

/// Beside each pile the weakest of all sets.
fn weakest(sets: Vec<Set>) -> Option<Set> {
    sets.into_iter().reduce(|a, b| {
        let beams = (a.beams.iter().zip(&b.beams))
            .map(|(a, b)| {
                [0, 1].map(|k| Beam {
                    stretches: a[k].weaker(&b[k], [0.0, a[k].length()]),
                    down: 0.0,
                })
            })
            .collect();
        Set {
            along: true,
            falls: None,
            beams,
        }
    })
}

/// The piles of a footing across their axes.
struct Across {
    /// Per row its parts.
    parts: Vec<Vec<Part>>,
    /// All in the ground below the foot's middle, then, where that is another,
    /// each in that along its own axis, once for each way the surface can fall to.
    sets: Vec<Set>,
    /// Per pile its row.
    row: Vec<usize>,
    /// Per row where the bond length begins, m along the pile.
    bond: Vec<f64>,
    fixed: Vec<Option<PileHead>>,
    ways: Vec<Way>,
}

impl Across {
    fn new(site: &Site) -> Result<Self, Missing> {
        let rows = site.piles();
        let parts = (rows.iter().map(parts)).collect::<Result<Vec<_>, _>>()?;
        let mut sets = vec![Set {
            along: false,
            falls: None,
            beams: Vec::new(),
        }];
        for (row, parts) in rows.iter().zip(&parts) {
            let stiff = |k: usize| -> Vec<_> {
                parts.iter().map(|p| (p.from, p.to, p.bending[k])).collect()
            };
            let of = |k: usize| site.beam_of_pile(row, &stiff(k));
            let below = [of(0)?, of(1)?];
            for at in &row.at {
                sets[0].beams.push(below.clone());
                let along = site.beams_along(row, at, &stiff(0))?;
                for (k, (falls, bare)) in along.into_iter().enumerate() {
                    let whole = bare.bending_as(&below[1]);
                    if sets.len() < k + 2 {
                        sets.push(Set {
                            along: true,
                            falls,
                            beams: Vec::new(),
                        });
                    }
                    sets[k + 1].beams.push([bare, whole]);
                }
            }
        }
        let below = sets[0].beams.clone();
        sets.retain(|s| !s.along || !alike(&s.beams, &below));
        let grout = rows.iter().any(|r| r.grout_elasticity.is_some());
        let open = rows.iter().any(|r| r.head.is_none());
        let mut ways = Vec::new();
        for set in 0..sets.len() {
            for whole in [true, false] {
                for hinged in [false, true] {
                    if (grout || !whole) && (open || !hinged) {
                        ways.push(Way { whole, hinged, set });
                    }
                }
            }
        }
        Ok(Self {
            parts,
            sets,
            row: (rows.iter().enumerate())
                .flat_map(|(k, r)| r.at.iter().map(move |_| k))
                .collect(),
            bond: (rows.iter().map(|r| r.length.si() - r.bond_length.si())).collect(),
            fixed: rows.iter().map(|r| r.head).collect(),
            ways,
        })
    }

    /// Pad and piles calculated one way.
    fn bent(&self, group: &Group, load: &Load, left: &[f64], way: Way) -> Result<Bent, Falls> {
        let beams: Vec<(Beam, f64)> = (self.row.iter().zip(left).zip(&self.sets[way.set].beams))
            .map(|((row, left), both)| {
                let beam = &both[usize::from(way.whole)];
                (beam.weakened(*left), self.bond[*row])
            })
            .collect();
        let hinged: Vec<bool> = (self.row.iter())
            .map(|row| self.fixed[*row].map_or(way.hinged, |h| h == PileHead::Hinged))
            .collect();
        bend(group, load, &beams, &hinged)
    }

    /// Where the steel is nearest to its limit: N / R + M / (W f_y). `left`:
    /// per pile what is left of the ground beside it.
    fn worst(&self, bent: &Bent, left: &[f64], set: usize) -> Option<Worst> {
        let mut out: Option<Worst> = None;
        for (pile, (solved, heads)) in bent.piles.iter().enumerate() {
            let n = bent.shares.piles[pile];
            let beam = &self.sets[set].beams[pile][0];
            for part in &self.parts[self.row[pile]] {
                let carries = if n > 0.0 {
                    part.buckled(beam, left[pile])
                } else {
                    part.along[0]
                };
                let inside = |z: f64| z.clamp(part.from, part.to);
                let (z, moment) = solved.largest(|z| both(solved, *heads, inside(z), |a| a.moment));
                let ratio = n.abs() / carries + moment / part.moment;
                if out.as_ref().is_none_or(|o| ratio > o.ratio) {
                    out = Some(Worst {
                        ratio,
                        pile,
                        part: *part,
                        depth: inside(z),
                        moment,
                    });
                }
            }
        }
        out
    }
}

/// Pad and piles where all that gives does so as much as it can: only the
/// steel bends, the heads turn freely unless they are said to be held, and
/// the ground beside each pile is as weak as in the others' shadow any way.
pub(crate) struct Softest {
    across: Across,
    left: Vec<f64>,
}

impl Softest {
    const WAY: Way = Way {
        whole: false,
        hinged: true,
        set: 0,
    };

    /// `plan`: as for [`buckling`].
    pub fn new(site: &Site, plan: &[([f64; 2], f64)]) -> Result<Self, Missing> {
        let mut across = Across::new(site)?;
        // (Beside each pile the weakest of all.)
        let sets = std::mem::take(&mut across.sets);
        across.sets.extend(weakest(sets));
        Ok(Self {
            across,
            left: any_way(plan),
        })
    }

    /// Pad and piles in equilibrium; the error says why there is none.
    pub fn moved(&self, group: &Group, load: &Load) -> Result<Shares, String> {
        match self.across.bent(group, load, &self.left, Self::WAY) {
            Ok(b) => Ok(b.shares),
            Err(Falls::GivesWay) => {
                Err("the ground beside its piles gives way, or they buckle".into())
            }
            Err(Falls::NotSettled) => Err(
                "the calculation of its piles did not settle within its rounds: taken as not \
                 held, on the safe side"
                    .into(),
            ),
            Err(Falls::Held(why) | Falls::Rough(why)) => Err(why),
        }
    }

    /// The same with the ground beside the piles giving in proportion, however
    /// large the load, and nothing that bends them further.
    pub fn in_proportion(&self, group: &Group, load: &Load) -> Result<Shares, String> {
        let mut group = group.clone();
        for (((pile, row), left), [bare, _]) in (group.piles.iter_mut())
            .zip(&self.across.row)
            .zip(&self.left)
            .zip(&self.across.sets[Self::WAY.set].beams)
        {
            let beam = bare.weakened(*left);
            let k = Yielding::new(&beam, self.across.bond[*row])
                .answer()
                .map_err(|_| "the ground beside its piles does not hold them".to_owned())?;
            let fixed = self.across.fixed[*row] == Some(PileHead::Fixed);
            pile.across = Some(if fixed { k } else { k.hinged() });
        }
        group.solve(load, Base::Slides)
    }

    /// Whether the piles of `group` hold any small load by themselves.
    pub fn stands(&self, group: &Group) -> bool {
        let any = Load {
            force: [1e3, 1e3],
            down: 1e3,
            moment: [1e3; 3],
        };
        self.in_proportion(group, &any).is_ok()
    }
}

/// The way a horizontal force and a moment push the pad: the force's; none:
/// the way the moment tips it.
fn towards(load: &Load) -> [f64; 2] {
    if load.force == [0.0; 2] {
        [load.moment[1], -load.moment[0]]
    } else {
        load.force
    }
}

/// The layers beside the piles have clay, have sand.
fn softer(site: &Site) -> Vec<String> {
    let reach = (site.piles().iter())
        .map(|r| r.length.si() * r.axis()[2])
        .fold(0.0, f64::max);
    let below = site.below(reach).map(|b| b.0).unwrap_or_default();
    // (Beside the foot any layer can be met.)
    let round = site.whole.map_or(&[][..], |(ground, _)| &ground.layers);
    let mut out = Vec::new();
    if below.iter().any(|b| b.undrained.is_some())
        || round.iter().any(|l| l.undrained_strength.is_some())
    {
        out.push(SOFTER_CLAY.into());
    }
    if below.iter().any(|b| b.friction) || round.iter().any(|l| l.friction_angle.is_some()) {
        out.push(SOFTER_SAND.into());
    }
    out
}

fn assumptions(site: &Site) -> Vec<Assumption> {
    let rows = site.piles();
    let mut out = vec![
        neutral(
            "pad and piles move together: each pile a spring along its axis and a beam in the \
             ground across it, all solved at once, with the push in it that bends it further",
        ),
        safe(
            "the piles alone hold the horizontal force: neither the friction under the pad nor the \
             ground beside it is counted",
        ),
        neutral(
            "the ground pushes back in proportion to the shift up to the most it carries at that \
             depth (Broms), as on a pole that bends",
        ),
        not_safe(
            "the ground softens long before it gives way, and these springs only then: against \
             measured piles the largest moment came out up to 9 % too small in dense sand and up \
             to 20 % in clay; safe with a factor on the loads or the ground that covers it, or a \
             load test",
        ),
        safe(
            "what the ground carries beside a pile is counted from the pad's underside down: the \
             ground above it presses on nothing",
        ),
        safe(
            "a subgrade modulus found under something wider than the pile is too low for it: \
             softer ground gives larger moments",
        ),
        neutral(
            "a push is held against what the pile carries where it can buckle: \"Piles: buckling \
             in the ground\"",
        ),
        safe(
            "piles in each other's shadow: 0.8 of the ground's push is left for the first row in \
             the direction of the force, 0.4 for the second, 0.3 for all others, as the source \
             asks for at 3 diameters; whole where no other pile is within 7 diameters that way and \
             3 across",
        ),
        safe(
            "in bending only the casing's steel carries, or below it the bar's alone, up to the \
             yield strength at the edge; grout and bar in the casing would add to it",
        ),
        neutral(
            "axial force and bending added as shares of what the section carries of each alone, at \
             the depth of the largest moment, there the axial force whole; what bends the pile \
             further falls evenly to nothing over the bond length",
        ),
        not_safe(
            "the horizontal force in the steel itself is not checked, and neither is the pad's \
             reinforcement round the heads, which has to carry their moments; safe once both are \
             shown with the forces given",
        ),
    ];
    out.push(waters());
    out.extend(along_the_axes(site));
    out.extend(piled::shadowed(site));
    out.extend(piled::held_sideways(site));
    if rows.iter().any(|r| r.head.is_none()) {
        out.push(safe(
            "how the heads are held in the pad is not given (page Measures, *Its head in the pad*: \
             `head`): calculated with heads that cannot turn in it and with heads that turn \
             freely, the worse counts",
        ));
    }
    if rows.iter().any(|r| r.head == Some(PileHead::Fixed)) {
        out.push(not_safe_here(
            "the heads are said to turn only with the pad (page Measures, *Its head in the pad*: \
             `head = \"fixed\"`): the pile then has to reach far enough into the pad to be held \
             there; the source gives the lengths (table 5-11); safe with how they are held not \
             given, or once it is shown",
        ));
    }
    if rows.iter().any(|r| r.rake.si() > 0.0) {
        out.push(not_safe_here(
            "across a raked pile the ground is taken as beside an upright one; one that leans away \
             from the push finds less of it, no source for how much was read; safe with a factor, \
             or with the rows upright",
        ));
    }
    if rows.iter().any(|r| r.grout_elasticity.is_none()) {
        out.push(not_safe_here(
            "no elasticity of the grout is given: only the steel is stiff, and a stiffer pile \
             draws a larger moment; safe with it given",
        ));
    } else {
        out.push(safe(
            "calculated with the steel's stiffness alone, the grout cracked, and with the whole \
             grout: the worse counts",
        ));
    }
    let casings = || rows.iter().filter_map(|r| r.casing.as_ref());
    if casings().any(|c| c.threaded.is_none()) {
        out.push(not_safe_here(
            "whether the casing is screwed together is not said (page Measures, *Its pieces*: \
             `threaded`), and it is taken as whole; a thread leaves half the wall; safe with it \
             given",
        ));
    }
    if casings().any(|c| c.threaded == Some(true)) {
        out.push(safe(
            "screwed casing: half the wall is taken at the depth of the largest moment, wherever \
             the joints are",
        ));
    }
    out
}

/// The steel of the piles under axial force and bending together.
pub fn method(site: &Site, input: &Input) -> MethodResult {
    let mut taken = assumptions(site);
    taken.extend(crate::methods::beside_on_a_slope(site));
    taken.extend(piled::shared(site, None));
    Method {
        id: ID,
        title: "Piles: axial force and bending together",
        source: "FHWA NHI-05-039, Micropile Design and Construction (2005), 5.18.2, 5.19.2, \
                 equations 5-4, 5-6 and 5-26 without the factors of its allowable stresses; the \
                 piles as beams on springs that yield, as \"Pole that bends\"",
        kind: Kind::Failure,
        assumptions: taken,
    }
    .run(
        |_| 0.0,
        || {
            let states = Piled::waters(site)?;
            let across = Across::new(site)?;
            let soft = softer(site);
            let heads = states[0].1.plan();
            let cases = cases_at_once(site, input, |r, load| {
                footings::worse(&states, r, |(site, p), r| {
                    one(site, p, &across, &heads, load, r);
                });
                r.notes.extend(soft.iter().cloned());
            });
            Ok((inputs(site, &across), cases))
        },
    )
}

/// What is said of the ground along the axes, for the bending and for the
/// buckling.
pub(crate) fn along_the_axes(site: &Site) -> Option<Assumption> {
    site.whole.is_some().then(|| {
        safe(
            "the ground is not the same everywhere: calculated once with every pile in the ground \
             below the foot's middle and once with each in that along its own axis, as deep below \
             the surface as it is there; the worse counts. Where the way the surface falls to is not \
             given (page Ground layers, *It falls towards*: `slope_direction`) that is done for 16 \
             ways all round",
        )
    })
}

fn inputs(site: &Site, across: &Across) -> Vec<Value> {
    let mut out = Vec::new();
    for (k, row) in site.piles().iter().enumerate() {
        let title = row.title(k);
        for p in &across.parts[k] {
            let of = |what: &str| format!("a pile of {title}, {} part: {what}", p.name);
            out.extend([
                value(
                    &of("bending stiffness of the steel"),
                    "EI",
                    p.bending[0],
                    "N·m²",
                ),
                value(
                    &of("the same with the whole grout"),
                    "EI",
                    p.bending[1],
                    "N·m²",
                ),
                value(&of("carries pulled"), "R_t", p.along[0], "N"),
                value(&of("carries pushed"), "R_c", p.along[1], "N"),
                value(&of("moment its steel carries"), "W f_y", p.moment, "N·m"),
            ]);
        }
    }
    out
}

/// A case under one state of the groundwater: every way, the worst counts.
fn one(
    site: &Site,
    p: &Piled,
    across: &Across,
    heads: &[([f64; 2], f64)],
    load: &FootLoad,
    r: &mut CaseResult,
) {
    let above = site.over_the_pad().unwrap_or(0.0);
    let at = p.load(site, load);
    let left = shadows(heads, towards(&at));
    let mut worst: Option<(Worst, Way, Bent)> = None;
    for way in &across.ways {
        match across.bent(p.group(), &at, &left, *way) {
            Ok(b) => {
                r.base.push(on_base(p, &b, load, above));
                if let Some(w) = across.worst(&b, &left, way.set)
                    && worst.as_ref().is_none_or(|(o, ..)| w.ratio > o.ratio)
                {
                    worst = Some((w, *way, b));
                }
            }
            Err(e @ (Falls::GivesWay | Falls::NotSettled)) => {
                let why = if matches!(e, Falls::GivesWay) {
                    "no equilibrium{}: the ground beside the piles gives way, or they buckle"
                } else {
                    "the calculation did not settle within its rounds{}: taken as not held, \
                     on the safe side"
                };
                r.no_resistance = true;
                let of = said(*way, across);
                let with = if of.is_empty() { "" } else { " with " };
                let why = why.replace("{}", &format!("{with}{of}"));
                r.notes.push(format!("NOT CALCULATED: {why}"));
                return;
            }
            Err(Falls::Held(why)) => {
                r.open = Some(not_held(&why));
                return;
            }
            // (No finding about the ground.)
            Err(Falls::Rough(why)) => {
                r.open = Some(why);
                return;
            }
        }
    }
    let Some((w, way, bent)) = worst else {
        return;
    };
    r.factor(over(1.0, w.ratio));
    r.resistance = None;
    let n = bent.shares.piles[w.pile];
    let (solved, heads) = &bent.piles[w.pile];
    let moved = bent.shares.movement;
    r.values.extend([
        value(
            &format!(
                "{} the pile nearest to its limit, {}",
                if n > 0.0 { "push on" } else { "pull on" },
                p.title(w.pile)
            ),
            "N",
            n.abs(),
            "N",
        ),
        value(
            &format!("largest moment in its {} part", w.part.name),
            "M",
            w.moment,
            "N·m",
        ),
        value("its distance from the head", "z_M", w.depth, "m"),
        value(
            "horizontal force in it at the head",
            "V",
            heads[0].force.hypot(heads[1].force),
            "N",
        ),
        value("shift of the pad", "u", moved[0].hypot(moved[1]), "m"),
        value("turn of the pad", "θ", moved[3].hypot(moved[4]), ""),
        value(
            "shift of that pile's head across its axis",
            "u_p",
            both(solved, *heads, 0.0, |a| a.shift),
            "m",
        ),
    ]);
    if left.iter().any(|l| *l < 1.0) {
        let least = left[w.pile];
        r.values.push(value(
            "of the ground's push on that pile left in the shadow of others",
            "P_m",
            least,
            "",
        ));
    }
    let of = said(way, across);
    if !of.is_empty() {
        r.notes
            .push(format!("the worst of the ways calculated: {of}"));
    }
    if p.group().bed.is_some() {
        without_pad(p, across, (&at, load, above), &left, r);
    }
}

/// What the pad has below and on it, with what the piles' heads hold across
/// their axes.
fn on_base(p: &Piled, b: &Bent, load: &FootLoad, over: f64) -> OnBase {
    let heads: Vec<[Head; 2]> = b.piles.iter().map(|(_, h)| *h).collect();
    p.on_base(&b.shares, Some(&heads), load, over)
}

/// The ratio with a pad that carries nothing.
fn without_pad(
    p: &Piled,
    across: &Across,
    (at, load, above): (&Load, &FootLoad, f64),
    left: &[f64],
    r: &mut CaseResult,
) {
    let group = Group {
        bed: None,
        ..p.group().clone()
    };
    let mut most = 0.0;
    for way in &across.ways {
        match across.bent(&group, at, left, *way) {
            Ok(b) => {
                r.base.push(on_base(p, &b, load, above));
                most = f64::max(
                    most,
                    across.worst(&b, left, way.set).map_or(0.0, |w| w.ratio),
                );
            }
            Err(_) => {
                r.notes.push(
                    "NOT ON THE SAFE SIDE: without the ground under the pad the piles do not hold \
                     this load; ground that settles away or is washed out takes the footing with \
                     it; safe with piles that hold the load alone"
                        .into(),
                );
                return;
            }
        }
    }
    r.values
        .push(value("ratio with a pad that carries nothing", "", most, ""));
}

/// A way in words.
fn said(way: Way, across: &Across) -> String {
    let mut out = Vec::new();
    if across.fixed.iter().any(Option::is_none) {
        out.push(if way.hinged {
            "heads that turn freely in the pad"
        } else {
            "heads that cannot turn in the pad"
        });
    }
    if across.ways.iter().any(|w| w.whole) {
        out.push(if way.whole {
            "the whole grout stiff"
        } else {
            "the steel alone stiff"
        });
    }
    let set = &across.sets[way.set];
    let falls;
    if across.sets.len() > 1 {
        out.push(match (set.along, set.falls) {
            (false, _) => "the ground as below the foot's middle",
            (_, None) => "the ground along each pile's own axis",
            (_, Some(way)) => {
                falls = format!(
                    "the ground along each pile's own axis, falling to {:.1}° from ahead to the right",
                    way.to_degrees()
                );
                &falls
            }
        });
    }
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use ohl_foundation_model::foundation::FoundationType;

    use super::*;
    use crate::beam::Stretch;
    use crate::group::{Bed, Pile};

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} is not {b}");
    }

    /// Three rows of three, 3 diameters apart; two far apart.
    #[test]
    fn piles_stand_in_the_shadow_of_those_ahead() {
        let plan = |step: f64| -> Vec<([f64; 2], f64)> {
            (0..9_i32)
                .map(|k| ([f64::from(k / 3) * step, f64::from(k % 3) * step], 0.2))
                .collect()
        };
        let [first, second, third] = LEFT;
        let rows = [
            third, third, third, second, second, second, first, first, first,
        ];
        assert_eq!(shadows(&plan(0.6), [1.0, 0.0]), rows);
        let mut back = rows;
        back.reverse();
        assert_eq!(shadows(&plan(0.6), [-3.0, 0.0]), back);
        let across = shadows(&plan(0.6), [0.0, 2.0]);
        assert_eq!(across[..3], [third, second, first]);
        // Seven diameters and more in line, three across: each for itself.
        assert_eq!(shadows(&plan(1.5), [1.0, 0.0]), [1.0; 9]);
        // Beside each other, close: the first row's.
        let two = [([0.0, 0.0], 0.2), ([0.0, 0.5], 0.2)];
        assert_eq!(shadows(&two, [1.0, 0.0]), [first; 2]);
        // Any way: two others stand ahead of each, of the middle one aslant;
        // of two alone one of them.
        assert_eq!(any_way(&plan(0.6)), [third; 9]);
        assert_eq!(any_way(&two), [second; 2]);
        assert_eq!(any_way(&plan(1.5)), [1.0; 9]);
    }

    /// The parts of a pile with this casing and next to no bar.
    fn cased(casing: &str) -> Vec<Part> {
        let text = format!(
            r#"
            id = "f"
            [footing]
            length = "2 m"
            width = "2 m"
            pad_height = "0.6 m"
            chimney_width = "0.6 m"
            depth = "1.6 m"
            [[footing.pile]]
            at = [["0 m", "0 m"]]
            length = "9 m"
            bond_length = "6 m"
            diameter = "260 mm"
            bar_diameter = "1 mm"
            bar_yield = "552 MPa"
            casing = {{ length = "3 m", yield = "552 MPa", {casing} }}
            elasticity = "200 GPa"
            grout_strength = "27.6 MPa"
            [concrete]
            density = "2400 kg/m3"
        "#
        );
        let f = FoundationType::parse(&text).unwrap();
        parts(&f.footing.unwrap().piles[0]).unwrap()
    }

    /// The casing of sample problem 2 (pages E-1 and E-4): I, W, and W at a
    /// thread.
    #[test]
    fn the_casing_of_the_manuals_sample_problem() {
        let of = |threaded: &str| {
            cased(&format!(
                "diameter = \"196.9 mm\", wall = \"15.1 mm\"{threaded}"
            ))
        };
        let whole = of("");
        assert_eq!(whole.len(), 2);
        near(whole[0].bending[0] / 200e9, 3.587e-5, 2e-8);
        near(whole[0].moment / 552e6, 3.64e-4, 1e-6);
        near(whole[0].along[0] / 552e6, 8.63e-3, 1e-5);
        near(of(", threaded = true")[0].moment / 552e6, 1.73e-4, 1e-6);
        assert_eq!(of(", threaded = false"), whole);
    }

    /// Figure 5-23: the softest ground (lb/in²) in which casings of 80 ksi
    /// (5.5 × 0.36 in, 7 × 0.5 in, 7 × 0.73 in, 9.625 × 0.47 in) reach their
    /// yield before they buckle.
    #[test]
    fn casings_buckle_at_the_manuals_limits() {
        for (outer, wall, limit) in [
            (139.7, 9.144, 97.0),
            (177.8, 12.7, 105.0),
            (177.8, 18.542, 159.0),
            (244.475, 11.938, 71.0),
        ] {
            let part = cased(&format!("diameter = \"{outer} mm\", wall = \"{wall} mm\""))[0];
            let mut ground = beam();
            ground.stretches[0].springs = [limit * 6894.76; 2];
            let reaches = part.along[0] / part.buckles_at(&ground, 1.0);
            near(
                part.buckles_at(&ground, 0.3) / part.buckles_at(&ground, 1.0),
                0.3f64.sqrt(),
                1e-9,
            );
            assert!((reaches - 1.0).abs() < 0.01, "{outer} {wall}: {reaches}");
            // The column curve there: a quarter less.
            let whole = Part {
                along: [part.along[0]; 2],
                ..part
            };
            near(whole.buckled(&ground, 1.0) / part.along[0], 0.75, 0.003);
        }
        // Threaded: half the wall all along; pulled the same.
        let of = |more: &str| {
            cased(&format!(
                "diameter = \"177.8 mm\", wall = \"12.7 mm\"{more}"
            ))[0]
        };
        let (plain, thread) = (of(""), of(", threaded = true"));
        assert!(thread.buckles_at(&beam(), 1.0) < 0.75 * plain.buckles_at(&beam(), 1.0));
        assert_eq!(plain.along, thread.along);
        // The two halves of the curve meet.
        let at = |k: f64| {
            let whole = k * plain.buckles_at(&beam(), 1.0);
            Part {
                along: [whole; 2],
                ..plain
            }
            .buckled(&beam(), 1.0)
                / whole
        };
        near(at(2.0 - 1e-9), 0.5, 1e-6);
        near(at(2.0 + 1e-9), 0.5, 1e-6);
        near(at(4.0), 0.25, 1e-9);
    }

    fn pile(head: [f64; 2], axis: [f64; 3]) -> Pile {
        Pile {
            head,
            axis,
            stiffness: [6e7, 9e7],
            across: None,
        }
    }

    /// 9 m in ground that yields: 2 MN/m² all through, at most 60 kN/m.
    fn beam() -> Beam {
        Beam {
            stretches: vec![Stretch {
                from: 0.0,
                to: 9.0,
                bending: [1e6; 2],
                springs: [2e6; 2],
                limits: Some([5e3, 60e3]),
            }],
            down: 0.0,
        }
    }

    /// What the heads get, put back into the pad: the load, all six of it,
    /// with raked piles, a bed, yielded ground, heads held or not.
    #[test]
    fn the_heads_hold_the_load() {
        let (sin, cos) = 15f64.to_radians().sin_cos();
        let piles = vec![
            pile([0.8, 0.8], [sin, 0.0, cos]),
            pile([-0.8, 0.8], [0.0, sin, cos]),
            pile([-0.8, -0.8], [0.0, 0.0, 1.0]),
            pile([0.8, -0.8], [0.6 * sin, -0.8 * sin, cos]),
        ];
        let beams = vec![(beam(), 6.0); 4];
        let load = Load {
            force: [60e3, -35e3],
            down: 500e3,
            moment: [70e3, 90e3, 12e3],
        };
        for bed in [
            None,
            Some(Bed {
                outline: vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
                modulus: 5e6,
            }),
        ] {
            let group = Group {
                piles: piles.clone(),
                bed,
            };
            for hinged in [[false; 4], [true; 4], [true, false, true, false]] {
                let Ok(b) = bend(&group, &load, &beams, &hinged) else {
                    panic!("no equilibrium");
                };
                // Force and moment vectors in right, ahead, down.
                let cross = |a: [f64; 3], b: [f64; 3]| {
                    [
                        a[1] * b[2] - a[2] * b[1],
                        a[2] * b[0] - a[0] * b[2],
                        a[0] * b[1] - a[1] * b[0],
                    ]
                };
                let (mut force, mut turn) = ([0.0, 0.0, b.shares.pad], [0.0; 3]);
                let [ox, oy] = b.shares.pad_off;
                turn[0] += oy * b.shares.pad;
                turn[1] -= ox * b.shares.pad;
                for (k, p) in piles.iter().enumerate() {
                    let a = p.axis;
                    let level = a[0].hypot(a[2]);
                    let e = [a[2] / level, 0.0, -a[0] / level];
                    let ways = [e, cross(a, e)];
                    let heads = b.piles[k].1;
                    let mut f = a.map(|v| v * b.shares.piles[k]);
                    for (way, head) in ways.iter().zip(heads) {
                        // A lean that way is a turn about axis × way.
                        let about = cross(*way, a);
                        for i in 0..3 {
                            f[i] += head.force * way[i];
                            turn[i] += head.moment * about[i];
                        }
                        if hinged[k] {
                            assert_eq!(head.moment, 0.0);
                        }
                    }
                    let m = cross([p.head[0], p.head[1], 0.0], f);
                    for i in 0..3 {
                        force[i] += f[i];
                        turn[i] += m[i];
                    }
                }
                // (Moments that tip ahead and right, down counted downwards:
                // those about x and y the other way round.)
                let got = [force[0], force[1], force[2], -turn[0], -turn[1], turn[2]];
                let want = [
                    load.force[0],
                    load.force[1],
                    load.down,
                    load.moment[0],
                    load.moment[1],
                    load.moment[2],
                ];
                for (g, w) in got.iter().zip(want) {
                    near(*g, w, 50.0);
                }
                // The heads move as the pad does.
                for (p, (solved, heads)) in piles.iter().zip(&b.piles) {
                    let moved = p.moved(&b.shares.movement);
                    for (m, h) in moved.iter().zip(heads) {
                        near(solved.at(0.0, *h).shift, m[0], 2e-3 * m[0].abs().max(1e-4));
                    }
                }
            }
        }
        // Ten times the horizontal force: the ground beside gives way.
        let more = Load {
            force: [1200e3, 0.0],
            ..load
        };
        let group = Group { piles, bed: None };
        assert!(matches!(
            bend(&group, &more, &beams, &[true; 4]),
            Err(Falls::GivesWay)
        ));
    }
}
