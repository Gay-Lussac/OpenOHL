// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How far a structure's footings settle, rise and tilt under the loads, and
//! what that does to the structure standing on them: the plane through its
//! feet leans, and one foot leaves it.

use std::f64::consts::PI;

use ohl_foundation_model::loads::{FootLoad, SupportLoads};
use ohl_foundation_model::origin::Missing;

use crate::footings::{Held, LOW_WATER, SAME};
use crate::group::{Base, Bed, Group, Load};
use crate::methods::{Method, against_ground, cases, neutral, not_safe, safe};
use crate::piled::{self, Piled};
use crate::result::{Assumption, CaseResult, Demand, FootResult, Kind, MethodResult, Value};
use crate::site::Site;
use crate::springs::{Body, Load as Push, Side};
use crate::{Input, value};

/// The method of one footing.
pub const FOOTING: &str = "footing-movement";
/// That of the structure on its feet.
pub const STRUCTURE: &str = "structure-movement";

/// The ground under a footing as an elastic body that goes on for ever, by
/// its shear and its bulk modulus, Pa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfSpace {
    /// The shear modulus.
    pub shear: f64,
    /// The bulk modulus.
    pub bulk: f64,
}

/// The shape factor of a rigid rectangle by its long side over its short one
/// (EPRI EL-2870, table 10-1).
const SHAPE: [(f64, f64); 5] = [
    (1.0, 1.08),
    (2.0, 1.10),
    (3.0, 1.15),
    (5.0, 1.24),
    (10.0, 1.41),
];

impl HalfSpace {
    /// From the modulus in one-dimensional compression, Pa, and Poisson's
    /// ratio: G = M (1 − 2ν) / (2 (1 − ν)), K = M (1 + ν) / (3 (1 − ν)).
    pub fn new(compression: f64, poisson: f64) -> Self {
        let m = compression / (1.0 - poisson);
        Self {
            shear: m * (1.0 - 2.0 * poisson) / 2.0,
            bulk: m * (1.0 + poisson) / 3.0,
        }
    }

    /// The lower of both moduli.
    #[must_use]
    pub fn softer(self, other: Self) -> Self {
        Self {
            shear: self.shear.min(other.shear),
            bulk: self.bulk.min(other.bulk),
        }
    }

    /// E / (1 − ν²), Pa.
    pub fn plane(&self) -> f64 {
        let (g, k) = (self.shear, 3.0 * self.bulk);
        4.0 * g * (k + g) / (k + 4.0 * g)
    }

    /// The load per settlement of a stiff rectangle with these sides, N/m
    /// (EPRI EL-2870, equation 10-2; the factor straight between the values
    /// of its table, beyond them the last one: a longer one is stiffer).
    pub fn upright(&self, sides: [f64; 2]) -> f64 {
        let long = sides[0].max(sides[1]) / sides[0].min(sides[1]);
        let shape = (SHAPE.windows(2))
            .find(|w| long <= w[1].0)
            .map_or(SHAPE[4].1, |w| {
                let ((a, x), (b, y)) = (w[0], w[1]);
                x + (y - x) * (long - a) / (b - a)
            });
        self.plane() * (sides[0] * sides[1]).sqrt() * shape
    }

    /// The moment per rotation of a stiff rectangle that tips along its
    /// first and along its second side, N·m (NIST GCR 12-917-21, table 2-2a,
    /// after Pais and Kausel 1988: G / (1 − ν) there is half of
    /// E / (1 − ν²)).
    pub fn turning(&self, sides: [f64; 2]) -> [f64; 2] {
        let short = sides[0].min(sides[1]) / 2.0;
        let r = sides[0].max(sides[1]) / 2.0 / short;
        let by = self.plane() / 2.0 * short.powi(3);
        let over_short = by * (3.2 * r + 0.8);
        let over_long = by * (3.73 * r.powf(2.4) + 0.27);
        if sides[0] <= sides[1] {
            [over_short, over_long]
        } else {
            [over_long, over_short]
        }
    }

    /// How far the surface goes down `away` m from a load, m (Boussinesq).
    pub fn beside(&self, load: f64, away: f64) -> f64 {
        load / (PI * self.plane() * away)
    }
}

/// How many times as far a rectangle with these sides tips along each when
/// its base cannot pull, for a push `off` its middle, m: on a bed of springs,
/// over the same without a gap. None: the push acts outside it.
pub fn gaping(sides: [f64; 2], off: [f64; 2]) -> Option<[f64; 2]> {
    let e = [0, 1].map(|i| off[i].abs() / sides[i]);
    if e[0] + e[1] <= 1.0 / 6.0 {
        return Some([1.0; 2]);
    }
    if e[0].max(e[1]) >= 0.5 {
        return None;
    }
    let [x, y] = sides.map(|s| s / 2.0);
    let group = Group {
        piles: Vec::new(),
        bed: Some(Bed {
            outline: vec![[-x, -y], [x, -y], [x, y], [-x, y]],
            modulus: 1.0,
        }),
    };
    let load = Load {
        down: 1.0,
        moment: [-off[1], off[0], 0.0],
        ..Load::default()
    };
    let moved = group.solve(&load, Base::Holds).ok()?.movement;
    let tips = [moved[4], -moved[3]];
    let area = sides[0] * sides[1];
    Some([0, 1].map(|i| {
        if e[i] < 1e-9 {
            1.0
        } else {
            let straight = 12.0 * off[i] / (area * sides[i].powi(2));
            (tips[i] / straight).max(1.0)
        }
    }))
}

/// The most a footing pulled rises, over its depth, by the share of its
/// resistance the pull takes: Q/Q_u = (z/D) / (a + b z/D) (EPRI EL-6965,
/// equation 6-4, with the constants of its table 6-11, "revised design
/// recommendation"). None: more than it holds.
pub fn rise(share: f64) -> Option<f64> {
    const A: f64 = 0.012;
    const B: f64 = 0.8;
    (share <= 1.0).then(|| A * share / (1.0 - B * share))
}

/// The symbol of the part of a settlement the other feet's loads make.
const BY_OTHERS: &str = "s_n";

/// The depth over the width up to which that was measured.
const RISES_TO: f64 = 3.0;

/// How a footing moves in one load case.
#[derive(Default)]
struct Moves {
    /// How far its middle settles, m (a rise: below 0).
    settles: Option<f64>,
    /// The tangent of its tilt.
    tilts: Option<f64>,
    /// Why one of them has no answer.
    open: Option<String>,
    values: Vec<Value>,
    notes: Vec<String>,
}

/// A footing without piles, with one state of the groundwater.
struct Pad<'s, 'a> {
    site: &'s Site<'a>,
    ground: HalfSpace,
    weight: f64,
    holds: f64,
}

impl Pad<'_, '_> {
    /// Under the load on its own foot; `more`: how far the other feet's
    /// loads settle it, m.
    fn moves(&self, r: &CaseResult, load: &FootLoad, more: f64) -> Moves {
        let (site, sides) = (self.site, self.site.plan);
        let mut out = Moves::default();
        let pull = load.uplift();
        if pull > 0.0 {
            match rise(pull / self.holds) {
                Some(z) => out.settles = Some(-z * (site.top + site.depth)),
                None => out.open = Some(PULLED_OUT.into()),
            }
        } else {
            out.settles = Some(load.compression() / self.ground.upright(sides) + more);
            if more > 0.0 {
                out.values.push(value(
                    "of it by the other pressed feet",
                    BY_OTHERS,
                    more,
                    "m",
                ));
            }
        }
        // The moment that tips it right of the line and along it.
        let [x, y] = site.moment_at(load, site.depth);
        let (moment, down) = ([y, -x], load.compression() - pull + self.weight);
        if moment == [0.0; 2] {
            out.tilts = Some(0.0);
            return out;
        }
        let gapes = (down > 0.0)
            .then(|| gaping(sides, moment.map(|m| m / down)))
            .flatten();
        if let Some(more) = gapes {
            let k = self.ground.turning(sides);
            let tips = [0, 1].map(|i| moment[i] / k[i] * more[i]);
            out.tilts = Some(tips[0].hypot(tips[1]));
            let most = more[0].max(more[1]);
            if most > 1.0 {
                let what = "its base gapes, and it tilts so many times as far";
                out.values.push(value(what, "", most, ""));
            }
        } else {
            self.beside(r, load, &mut out);
        }
        out
    }

    /// The tilt where the base cannot hold the moment: the ground beside
    /// alone does, by its subgrade modulus.
    fn beside(&self, r: &CaseResult, load: &FootLoad, out: &mut Moves) {
        let site = self.site;
        let push = Push {
            force: [load.force[0], load.force[1]],
            down: 0.0,
            moment: site.moment_at(load, site.depth),
        };
        let solved = site.dug_away().and_then(|gone| {
            let body = sides(site, gone).map_err(|m| m.to_string())?;
            body.solve(&push).map(|s| (gone, body, s))
        });
        let (gone, body, state) = match solved {
            Ok(s) => s,
            Err(why) => {
                out.open.get_or_insert(format!(
                    "NOT ON THE SAFE SIDE: {BASE_GONE} The ground beside then holds it, and how \
                     far the footing tilts there is not calculated ({why}); safe once it is"
                ));
                return;
            }
        };
        out.tilts = Some(state.rotation());
        out.notes.push(format!("{BASE_GONE} {BY_THE_SIDES}"));
        // What the ground there bears of it, said as for a block.
        let mut said = r.clone();
        (said.values, said.notes) = (Vec::new(), Vec::new());
        let pressure = |z: f64| {
            if z < gone {
                return 0.0;
            }
            let [x, y] = state.shift(z);
            body.modulus_at(z) / narrower(site, z) * x.hypot(y)
        };
        against_ground(site, &mut said, pressure, &[]);
        out.values.extend(said.values);
        out.notes.extend(said.notes);
    }
}

/// Said where a footing is pulled out.
const PULLED_OUT: &str = "the pull is above what the footing holds: it comes out, and there is no \
                          rise to give";

/// Said where the base does not hold the moment.
const BASE_GONE: &str = "nothing presses on the base, or what presses acts outside the pad: the \
                         base holds no moment.";

/// How the tilt is found there.
const BY_THE_SIDES: &str = "The tilt is the one of chimney and pad between the ground beside \
                            them, on springs";

/// The width at the depth `z` over the pad's.
fn narrower(site: &Site, z: f64) -> f64 {
    let (top, chimney) = site.chimney();
    if z < top {
        chimney / site.plan[0].max(site.plan[1])
    } else {
        1.0
    }
}

/// The chimney and the pad between the springs of the ground beside them,
/// without a base: none down to the depth `gone`, and the modulus beside
/// the chimney less by its width over the pad's.
fn sides(site: &Site, gone: f64) -> Result<Body, Missing> {
    let (top, _) = site.chimney();
    let mut sides = Vec::new();
    for s in site.springs()? {
        let from = s.from.max(gone).min(s.to);
        let cut = top.clamp(from, s.to);
        for (from, to) in [(from, cut), (cut, s.to)] {
            if to - from > 1e-9 {
                let share = narrower(site, 0.5 * (from + to));
                sides.push(Side {
                    from,
                    to,
                    constant: s.constant * share,
                    growth: s.growth * share,
                });
            }
        }
    }
    Ok(Body {
        depth: site.depth,
        push_width: site.push_width(),
        sides,
        base: Vec::new(),
        base_modulus: 0.0,
    })
}

/// A footing on piles, with one state of the groundwater: against where it
/// stands under its own weight.
fn on_piles(site: &Site, p: &Piled, holds: f64, load: &FootLoad) -> Moves {
    let mut out = Moves::default();
    if load.uplift() > holds {
        out.open = Some(PULLED_OUT.into());
        return out;
    }
    let none = FootLoad::default();
    for base in [Base::Slides, Base::Holds] {
        let moved = |l: &FootLoad| p.shares(site, l, base);
        let (with, before) = match (moved(load), moved(&none)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(why), _) | (_, Err(why)) => {
                return Moves {
                    open: Some(piled::not_held(&why)),
                    ..Moves::default()
                };
            }
        };
        // (Raked piles that slide away tell nothing of how it settles.)
        if with.settles.is_none() || before.settles.is_none() {
            continue;
        }
        let by = [2, 3, 4].map(|i| with.movement[i] - before.movement[i]);
        if out.settles.is_none_or(|s| by[0].abs() > s.abs()) {
            out.settles = Some(by[0]);
        }
        let tilt = by[1].hypot(by[2]);
        if out.tilts.is_none_or(|t| tilt > t) {
            out.tilts = Some(tilt);
        }
    }
    out
}

/// The worse of the states of the groundwater, into `r`.
fn worst(states: Vec<Moves>, input: &Input, r: &mut CaseResult) {
    // One without an answer leaves it without one, whatever the other says.
    let settles = states.iter().all(|m| m.settles.is_some());
    let tilts = states.iter().all(|m| m.tilts.is_some());
    let mut out = Moves::default();
    for (k, m) in states.into_iter().enumerate() {
        out.open = out.open.or(m.open);
        if m.settles.map(f64::abs) > out.settles.map(|s| s.abs() * SAME) {
            out.settles = m.settles;
        }
        if m.tilts > out.tilts.map(|t| t * SAME) {
            (out.tilts, out.values, out.notes) = (m.tilts, m.values, m.notes);
            if k > 0 {
                out.notes.push(LOW_WATER.into());
            }
        }
    }
    r.resistance = None;
    out.settles = out.settles.filter(|_| settles);
    out.tilts = out.tilts.filter(|_| tilts);
    if let Some(s) = out.settles {
        let what = "how far its middle settles (rises: below 0)";
        r.values.push(value(what, "s", s, "m"));
    }
    let (others, rest): (Vec<Value>, Vec<Value>) =
        (out.values.into_iter()).partition(|v| v.symbol == BY_OTHERS);
    r.values.extend(others);
    if let Some(t) = out.tilts {
        r.values.push(value("its tilt", "tan α", t, ""));
        if let Some(l) = input.rotation_limit
            && out.open.is_none()
        {
            r.ratio = Some(t / l.tan);
        }
    }
    r.values.extend(rest);
    r.notes.extend(out.notes);
    r.open = out.open;
}

/// The tilt, for ranking load cases without a ratio.
fn tilt(c: &CaseResult) -> f64 {
    c.tilt().unwrap_or(0.0)
}

/// How a ratio is meant, for both methods.
fn limit(input: &Input) -> Assumption {
    neutral(&input.rotation_limit.map_or(
        "no largest tilt given: the movements are said, no ratio".to_owned(),
        |l| {
            format!(
                "the ratio is the tilt over the largest one given, tan α = {} ({}); a settlement \
                 has none",
                l.tan, l.source
            )
        },
    ))
}

/// How far one footing settles or rises, and how it tilts.
pub(crate) fn of_footing(site: &Site, input: &Input) -> MethodResult {
    if site.piles().is_empty() {
        of_pad(site, input)
    } else {
        of_piled(site, input)
    }
}

const TITLE: &str = "Settlement, rise and tilt of the footing";

/// What the movement of a pad takes for granted; `pulls`: a load case pulls
/// it.
fn assumed(site: &Site, input: &Input, pulls: bool) -> Vec<Assumption> {
    let mut out = vec![
        neutral(
            "a stiff pad on an elastic body that goes on for ever, without friction between them; \
             the ground's stiffness and Poisson's ratio are taken as those of the drained ground: \
             the settlement is the one when the water is pressed out, how long that takes is not \
             said",
        ),
        safe(
            "the ground under the base has the lowest shear and the lowest bulk modulus of all its \
             layers there: a body that is softer anywhere gives more under the same load. One soft \
             layer far down makes the result far too large",
        ),
        safe(
            "calculated as if the pad lay on the surface: its depth and the ground beside it make \
             it stiffer, and are left out",
        ),
        neutral(
            "the other pressed feet settle this one too, each by what a point load does to the \
             surface beside it; that feet pulled up would lift it is left out",
        ),
        not_safe(
            "the stiffness is one number, and ground gets softer the more of its strength is used; \
             safe with a stiffness for the pressure these loads bring, or a lower one",
        ),
        not_safe(
            "ground creeps under a lasting load, and loads that come back settle it a little more \
             each time; not calculated; safe with a stiffness lowered for that",
        ),
        not_safe(
            "counted from where the footing stands under its own weight and the ground on it; in \
             clay a part of what these settle it by comes when the structure stands already; it is \
             the same under every foot, and safe where it is added: it is among the values taken",
        ),
        safe(
            "a base that gapes tilts more, by as many times as on a bed of springs that cannot \
             pull; on the elastic body itself it was less at every place of the load tried. Near \
             the pad's edge it grows without limit, though the ground beside would hold it \
             before",
        ),
        safe("that the leg holds the footing against turning is not counted"),
        limit(input),
    ];
    if !pulls {
        return out;
    }
    out.extend([
        safe(
            "a footing that is pulled rises by a limit from 27 load tests on grillages in granular \
             ground (95 % confidence), at the share the pull takes of the resistance calculated \
             here",
        ),
        not_safe(
            "those grillages were pulled once and for a short time: in clay, under a lasting pull \
             or one that comes back a footing can rise more, and one of them, in ground of flat \
             boulders, did; safe with a test at the site",
        ),
        not_safe(
            "where the base holds no moment, chimney and pad tilt between springs beside them, as \
             a block does; the ground there counts below `dug_away_to`; that the pull \
             loosens it is not in it, and its subgrade modulus stands for the pit's fill too; safe with the modulus of the fill, or \
             with a footing heavy enough to press",
        ),
    ]);
    let deep = (site.top + site.depth) / site.width;
    if deep > RISES_TO {
        out.push(not_safe(&format!(
            "the rise was measured for depths up to {RISES_TO} times the width, and this footing \
             is {deep:.1} times as deep as wide; safe with a test at the site"
        )));
    }
    out
}

fn of_pad(site: &Site, input: &Input) -> MethodResult {
    let loads = input.loads;
    let pulls = (loads.cases.iter()).any(|c| c.feet[site.index].uplift() > 0.0);
    Method {
        id: FOOTING,
        title: TITLE,
        source: "settlement: EPRI EL-2870 (1983), equation 10-2 and table 10-1; tilt: Pais and \
                 Kausel 1988 in NIST GCR 12-917-21 (2012), table 2-2a; beside the other feet: \
                 Boussinesq in J. Pistrol (TU Wien, 2012), equation 2.56; rise: EPRI EL-6965 \
                 (1990), equation 6-4 and table 6-11",
        kind: Kind::Rotation,
        assumptions: assumed(site, input, pulls),
    }
    .run(tilt, || {
        let (ground, softest) = site.half_space()?;
        let states: Vec<Pad> = (site.waters())
            .map(|site| {
                let held = Held::of(site)?;
                Ok(Pad {
                    site,
                    ground,
                    weight: held.weight(),
                    holds: held.uplift(),
                })
            })
            .collect::<Result<_, Missing>>()?;
        let [x, y] = ground.turning(site.plan);
        let down = ground.upright(site.plan);
        let before = states.iter().map(|s| s.weight).fold(0.0, f64::max) / down;
        let mut inputs = vec![
            value("pad across the line", "", site.plan[0], "m"),
            value("pad along the line", "", site.plan[1], "m"),
            value(
                &format!("E / (1 − ν²) of the ground, softest in {softest},"),
                "",
                ground.plane(),
                "Pa",
            ),
            value("load per settlement", "K_z", down, "N/m"),
            value("moment per tilt across the line", "K_x", x, "N·m"),
            value("moment per tilt along the line", "K_y", y, "N·m"),
            value(
                "settled by its own weight and the ground on it, not counted below",
                "s_0",
                before,
                "m",
            ),
        ];
        if pulls {
            let what = "what it holds against a pull";
            inputs.push(value(what, "Q_u", states[0].holds, "N"));
        }
        let own = loads.feet[site.index].position;
        let cases = cases(site, input, |r, _, load| {
            let feet = loads.cases[r.case].feet.iter().zip(&loads.feet).enumerate();
            let more: f64 = feet
                .filter(|(k, _)| *k != site.index)
                .map(|(_, (l, at))| {
                    let away = (at.position[0] - own[0]).hypot(at.position[1] - own[1]);
                    ground.beside(l.compression(), away)
                })
                .sum();
            let moves = states.iter().map(|s| s.moves(r, load, more)).collect();
            worst(moves, input, r);
            Ok(())
        })?;
        Ok((inputs, cases))
    })
}

fn of_piled(site: &Site, input: &Input) -> MethodResult {
    let piled = Piled::waters(site);
    let first = piled.as_ref().ok().and_then(|p| p.first());
    let mut assumptions = piled::shared(site, first.map(|(_, p)| p));
    assumptions.extend([
        piled::sideways(),
        neutral(
            "counted from where the footing stands under its own weight and the ground on it, \
             before the structure is on it",
        ),
        not_safe(
            "the ground the piles stand in settles too when the group presses on it, the other \
             feet add to that, and ground creeps; not calculated: a group moves more than its \
             piles give; safe with that settlement added, or on rock",
        ),
        limit(input),
    ]);
    Method {
        id: FOOTING,
        title: TITLE,
        source: "the pad on its piles and the ground under it as springs; the piles: FHWA \
                 NHI-05-039, Micropile Design and Construction (2005), equations 5-19 to 5-22",
        kind: Kind::Rotation,
        assumptions,
    }
    .run(tilt, || {
        let states = (piled?.into_iter())
            .map(|(site, p)| {
                let (holds, _) = p.uplift(site)?;
                Ok((site, p, holds))
            })
            .collect::<Result<Vec<_>, Missing>>()?;
        let cases = cases(site, input, |r, _, load| {
            let moves = (states.iter())
                .map(|(site, p, holds)| on_piles(site, p, *holds, load))
                .collect();
            worst(moves, input, r);
            Ok(())
        })?;
        let inputs = states.into_iter().next().map(|(_, p, _)| p.into_inputs());
        Ok((inputs.unwrap_or_default(), cases))
    })
}

/// The slope of the plane nearest to the feet's `down`, m, in x and y; feet
/// in one line: along it.
pub fn plane(at: &[[f64; 2]], down: &[f64]) -> [f64; 2] {
    #[allow(clippy::cast_precision_loss)]
    let n = at.len() as f64;
    let middle = [0, 1].map(|i| at.iter().map(|p| p[i]).sum::<f64>() / n);
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, z) in at.iter().zip(down) {
        let (x, y) = (p[0] - middle[0], p[1] - middle[1]);
        xx += x * x;
        xy += x * y;
        yy += y * y;
        xz += x * z;
        yz += y * z;
    }
    let (det, all) = (xx * yy - xy * xy, xx + yy);
    if det > 1e-9 * all * all {
        [(xz * yy - yz * xy) / det, (yz * xx - xz * xy) / det]
    } else {
        // (All in one line: the matrix has that direction alone.)
        [xz / all, yz / all]
    }
}

/// How far one of four feet is from the plane through the other three, the
/// largest, m.
fn out_of_plane(at: &[[f64; 2]], down: &[f64]) -> f64 {
    (0..4)
        .map(|k| {
            let others: Vec<usize> = (0..4).filter(|i| *i != k).collect();
            let feet: Vec<[f64; 2]> = others.iter().map(|i| at[*i]).collect();
            let z: Vec<f64> = others.iter().map(|i| down[*i]).collect();
            let g = plane(&feet, &z);
            let to = [0, 1].map(|i| at[k][i] - feet[0][i]);
            (down[k] - z[0] - g[0] * to[0] - g[1] * to[1]).abs()
        })
        .fold(0.0, f64::max)
}

/// The structure on its feet, from how each of them settles or rises;
/// `feet`: the results of [`of_footing`] among the others.
pub(crate) fn of_structure(input: &Input, feet: &[FootResult]) -> Option<MethodResult> {
    if feet.len() < 2 {
        return None;
    }
    let of: Vec<&MethodResult> = (feet.iter())
        .map(|f| f.methods.iter().find(|m| m.id == FOOTING))
        .collect::<Option<_>>()?;
    let method = Method {
        id: STRUCTURE,
        title: "Tilt of the structure, and its feet against each other",
        source: "the movements of the feet as a rotation of the whole structure and the movement \
                 of one foot against the others: EPRI EL-2870 (1983), section 15; the plane by \
                 least squares",
        kind: Kind::Rotation,
        assumptions: vec![
            neutral(
                "the plane nearest to all feet leans, and the structure with it; what is left \
                 bends the structure: of four feet the distance of one from the plane through the \
                 other three",
            ),
            safe(
                "what the feet settle each other by evens them out, less so where firm ground lies \
                 not far below: calculated with it and without, the larger of each value counts",
            ),
            safe(
                "that the structure holds its feet together is not counted: a stiff one moves load \
                 to the feet that settle less",
            ),
            not_safe(
                "the feet's movements are not in the structure's own calculation: one foot out of \
                 the plane of the others puts load on its members, and a structure that leans gets \
                 more from its own weight; safe once it is calculated with these movements",
            ),
            not_safe(
                "the same ground is taken under every foot: ground that differs settles them \
                 differently under the same load; safe with the softest ground found under one \
                 foot and the stiffest under the others calculated too",
            ),
            limit(input),
        ],
    };
    let missing = of.iter().find(|m| !m.missing.is_empty());
    let mut out = method.run(tilt, || {
        let cases = if missing.is_some() {
            Vec::new()
        } else {
            (0..input.loads.cases.len())
                .map(|k| leans(input.loads, k, &of, input))
                .collect()
        };
        Ok((Vec::new(), cases))
    });
    if let Some(m) = missing {
        out.missing.clone_from(&m.missing);
    }
    Some(out)
}

/// One load case of the structure.
fn leans(loads: &SupportLoads, k: usize, of: &[&MethodResult], input: &Input) -> CaseResult {
    let c = &loads.cases[k];
    let sum = c.sum();
    // About the middle of the feet, at their height.
    #[allow(clippy::cast_precision_loss)]
    let n = loads.feet.len() as f64;
    let middle = [0, 1, 2].map(|i| loads.feet.iter().map(|f| f.position[i]).sum::<f64>() / n);
    let mut about = [0.0; 2];
    for (foot, f) in loads.feet.iter().zip(&c.feet) {
        let [x, y, z] = [0, 1, 2].map(|i| foot.position[i] - middle[i]);
        about[0] += y * f.force[2] - z * f.force[1] + f.moment[0];
        about[1] += z * f.force[0] - x * f.force[2] + f.moment[1];
    }
    let mut r = CaseResult::new(
        k,
        c,
        Demand {
            horizontal: sum[0].hypot(sum[1]),
            moment: about[0].hypot(about[1]),
            vertical: -sum[2],
        },
    );
    // How far each foot settles by its own load, and with the others'.
    let (mut own, mut all) = (Vec::new(), Vec::new());
    for (m, foot) in of.iter().zip(&loads.feet) {
        let c = &m.cases[k];
        let Some(s) = c.value("s") else {
            let why = c.open.as_deref().unwrap_or("no settlement");
            r.open = Some(format!("foot {}: {why}", foot.id));
            return r;
        };
        all.push(s);
        own.push(s - c.value(BY_OTHERS).unwrap_or(0.0));
    }
    let at: Vec<[f64; 2]> = (loads.feet.iter())
        .map(|f| [f.position[0], f.position[1]])
        .collect();
    // The larger of both, each value for itself.
    let most = |f: &dyn Fn(&[f64]) -> f64| f(&own).max(f(&all));
    let lean = most(&|down| {
        let [x, y] = plane(&at, down);
        x.hypot(y)
    });
    r.values
        .push(value("tilt of the whole structure", "tan ω", lean, ""));
    let pairs: Vec<(usize, usize)> = (0..at.len())
        .flat_map(|a| (0..a).map(move |b| (b, a)))
        .collect();
    let apart = |(a, b): (usize, usize)| most(&|down| (down[a] - down[b]).abs());
    let slope =
        |(a, b): (usize, usize)| apart((a, b)) / (at[a][0] - at[b][0]).hypot(at[a][1] - at[b][1]);
    let largest = pairs.iter().map(|p| (apart(*p), *p));
    if let Some((d, (a, b))) = largest.reduce(|x, y| if y.0 > x.0 { y } else { x }) {
        let [one, other] = [a, b].map(|i| loads.feet[i].id.as_str());
        let name = format!("largest difference between two feet, {one} and {other}");
        let over = "largest difference over the distance between two feet";
        let steepest = pairs.iter().map(|p| slope(*p)).fold(0.0, f64::max);
        r.values.extend([
            value(&name, "Δs", d, "m"),
            value(over, "Δs/l", steepest, ""),
        ]);
    }
    if at.len() == 4 {
        let what = "one foot out of the plane through the others";
        let out = most(&|down| out_of_plane(&at, down));
        r.values.push(value(what, "Δt", out, "m"));
    }
    r.ratio = input.rotation_limit.map(|l| lean / l.tan);
    r
}
