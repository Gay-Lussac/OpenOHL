// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A base plate on anchor bolts.

use std::collections::HashMap;

use ohl_core::geometry::vec3::norm;
use ohl_core::units::Stress;
use ohl_foundation_model::inside::{Piece, Solid, What};
use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::plan::{P, area, circle, hull, to_the_edge};
use ohl_foundation_model::steel::{BasePlate, BoltEnd, ShearKey};

use super::stub::shank;
use super::{
    About, CONE, Cone, FACE, Lifts, NO_CONCRETE, NO_CONE, Of, PULL, PUSH, REACHES, SHEAR, found,
    mark, of_cones,
};
use crate::methods::{neutral, not_safe, not_safe_here, safe};
use crate::plane::{Bar, Load, Section, Stresses};
use crate::result::{CaseResult, Kind, MethodResult, PartForces, Value};
use crate::value;

const SOURCE: &str = "statics of a stiff plate: a plane section of the pressed concrete and the \
                      pulled bolts, elastic, as in a reinforced concrete section; ASCE/SEI 10-97 \
                      clause 7.5 looks at the same parts";
const TESTS: &str = "Hasselwander, Jirsa, Breen, Lo: Strength and behavior of anchor bolts \
                     embedded near edges of concrete piers. University of Texas at Austin, \
                     Center for Highway Research, report 29-2F, 1977, equation 7.2";

/// The area that carries in a bolt's thread over its shank's, where it is not
/// given: that of the circle at the root of a 60° thread, d₃ = d − 1.2269 P
/// (the triangle of height 0.866 P less a sixth of it at the root and an
/// eighth at the crest, on both sides), for a pitch P up to d/5.5: there it is
/// 0.604, at d/5.44 it is 0.6. Usual anchor bolts have finer threads, and the
/// area that carries is a little more than the root's: on the safe side for
/// them. A coil or trapezoidal thread can cut deeper: it needs its area given.
const ROOT_SHARE: f64 = 0.6;

/// Bolts are centred on the leg's axis up to here, m.
const CENTRED: f64 = 5e-4;

/// A bolt, from the middle of the plate.
struct Bolt<'a> {
    piece: &'a Piece,
    at: P,
    d: f64,
    end: Option<End>,
}

/// What holds it.
struct End {
    /// Where it is, in plan of the whole.
    plan: Vec<P>,
    /// What bears, m².
    area: f64,
    /// The face that bears, below the concrete's top, m.
    depth: f64,
}

struct Held<'a> {
    of: &'a Of<'a>,
    plate: Vec<P>,
    bolts: Vec<Bolt<'a>>,
    bars: Vec<Bar>,
    /// The steel's modulus over the concrete's (none: one is not given).
    ratio: Option<f64>,
    grout: f64,
    /// What carries in the bolts' thread, m², and whether it is given.
    thread: (f64, bool),
}

impl<'a> Held<'a> {
    fn new(of: &'a Of<'a>, p: &BasePlate) -> Result<Self, Vec<String>> {
        let from = |q: [f64; 3]| [q[0] - of.foot[0], q[1] - of.foot[1]];
        let plate = of.all(What::BasePlate).next().map(|b| match &b.shape {
            Solid::Rod {
                from: f, diameter, ..
            } => circle(from(*f), diameter / 2.0),
            Solid::Prism { outlines, .. } => {
                hull(outlines.iter().flatten().map(|q| from(*q)).collect())
            }
        });
        let bolts: Vec<Bolt> = of
            .all(What::AnchorBolt)
            .filter_map(|b| {
                let Solid::Rod { to, diameter, .. } = b.shape else {
                    return None;
                };
                let end = of.all(What::BoltEnd).find(|e| e.nr == b.nr);
                Some(Bolt {
                    piece: b,
                    at: from(to),
                    d: diameter,
                    end: end.and_then(|e| End::of(e, diameter, of.foot[2])),
                })
            })
            .collect();
        let (Some(plate), false) = (plate, bolts.is_empty()) else {
            return Err(of.lacks("base_plate"));
        };
        let steel = of.input.foundation.steel.as_ref();
        let concrete = of.input.foundation.concrete.as_ref();
        let given = p.bolts.as_ref().and_then(|b| b.thread_area);
        let thread = given.map_or((ROOT_SHARE * shank(bolts[0].d), false), |a| (a.si(), true));
        let moduli = (steel.and_then(|s| s.elasticity)).zip(concrete.and_then(|c| c.elasticity));
        Ok(Self {
            of,
            plate,
            bars: (bolts.iter())
                .map(|b| Bar {
                    at: b.at,
                    area: shank(b.d),
                })
                .collect(),
            bolts,
            ratio: moduli.map(|(s, c): (Stress, Stress)| s.si() / c.si()),
            grout: p.grout.map_or(0.0, |g| g.si()),
            thread,
        })
    }

    /// The stresses under `load`; the error: why there is no answer.
    fn stresses(&self, load: &FootLoad) -> Result<Stresses, &'static str> {
        let [x, y] = load.moment_at(0.0);
        let of = |ratio: f64| {
            Section {
                concrete: &self.plate,
                bars: &self.bars,
                ratio,
                steel_pushes: false,
            }
            .under(Load {
                push: -load.force[2],
                // (A pressure p down at (x, y) gives −y·p about x, x·p
                // about y.)
                first: [y, -x],
            })
            .ok_or("no equilibrium found: bolts in one line hold no moment about it")
        };
        if let Some(ratio) = self.ratio {
            return of(ratio);
        }
        // Wholly pressed or wholly off the concrete the moduli do not matter.
        let any = of(10.0)?;
        if any.least > 0.0 || any.pressed.is_empty() {
            Ok(any)
        } else {
            Err(
                "the base plate opens on one side: how its load is shared between bolts and \
                 concrete needs the modulus of elasticity of the steel (page Measures, *Steel*: \
                 `[steel] elasticity`) and of the concrete (page Measures, *Concrete*: `[concrete] \
                 elasticity`)",
            )
        }
    }

    /// The bolts' own middle, from that of the plate (all are alike).
    fn middle(&self) -> P {
        let n = self.bolts.len() as f64;
        [0, 1].map(|i| self.bolts.iter().map(|b| b.at[i]).sum::<f64>() / n)
    }

    /// How far that is off the leg's axis, m.
    fn beside(&self) -> f64 {
        let [x, y] = self.middle();
        x.hypot(y)
    }

    fn is_beside(&self) -> bool {
        self.beside() > CENTRED
    }

    fn pulls(&self, s: &Stresses) -> Vec<f64> {
        s.steel
            .iter()
            .zip(&self.bars)
            .map(|(s, b)| s * b.area)
            .collect()
    }

    fn part(&self, k: usize, pull: f64, shear: f64) -> PartForces {
        PartForces {
            what: What::AnchorBolt,
            number: self.bolts[k].piece.nr,
            pull,
            shear,
            pressure: (self.bolts[k].end.as_ref())
                .filter(|_| pull > 0.0)
                .map(|e| pull / e.area),
            governs: false,
        }
    }
}

impl End {
    fn of(e: &Piece, d: f64, top: f64) -> Option<Self> {
        let flat = |p: &[f64; 3]| [p[0], p[1]];
        Some(match &e.shape {
            // A nut or a plate, drawn from its underside up.
            Solid::Prism {
                outlines, through, ..
            } => {
                let ring = outlines.first()?;
                let plan = hull(ring.iter().map(flat).collect());
                Self {
                    area: area(&plan) - shank(d),
                    plan,
                    depth: top - ring[0][2] - through[2],
                }
            }
            // A hook, bearing by its width.
            Solid::Rod { from, to, .. } => Self {
                area: d * norm([to[0] - from[0], to[1] - from[1], 0.0]),
                plan: hull([circle(flat(from), d / 2.0), circle(flat(to), d / 2.0)].concat()),
                depth: top - from[2],
            },
        })
        .filter(|e| e.area > 0.0)
    }
}

/// What pulls the concrete up: the bolts' ends, or where bolts end that have
/// none.
pub(super) fn lifts(of: &Of, p: &BasePlate) -> Vec<Lifts> {
    let Ok(h) = Held::new(of, p) else {
        return Vec::new();
    };
    let at = |b: &Bolt| match (&b.end, &b.piece.shape) {
        (Some(e), _) => (e.depth, e.plan.clone()),
        (None, Solid::Rod { to, .. }) => (of.foot[2] - to[2], circle([to[0], to[1]], b.d / 2.0)),
        (None, Solid::Prism { .. }) => (0.0, Vec::new()),
    };
    let all: Vec<(f64, Vec<P>)> = h.bolts.iter().map(at).collect();
    vec![Lifts {
        depth: all.iter().map(|a| a.0).fold(f64::INFINITY, f64::min),
        plan: hull(all.into_iter().flat_map(|a| a.1).collect()),
        share: 1.0,
    }]
}

/// The largest of `v` with where it is.
fn largest(v: &[f64]) -> (usize, f64) {
    (v.iter().copied().enumerate())
        .reduce(|a, b| if b.1 > a.1 * (1.0 + 1e-9) { b } else { a })
        .unwrap_or((0, 0.0))
}

fn pulled(h: &Held, r: &mut CaseResult, load: &FootLoad) {
    let s = match h.stresses(load) {
        Ok(s) => s,
        Err(why) => return r.open = Some(why.into()),
    };
    let pulls = h.pulls(&s);
    let (k, most) = largest(&pulls);
    if most <= 0.0 {
        return;
    }
    r.values.extend([
        value("largest pull in a bolt", "T", most, "N"),
        value(
            "mean stress of its shank",
            "\u{3c3}",
            most / shank(h.bolts[k].d),
            "Pa",
        ),
        value(
            "mean stress of its thread",
            "\u{3c3}_s",
            most / h.thread.0,
            "Pa",
        ),
        value("pull in all bolts", "\u{3a3}T", pulls.iter().sum(), "N"),
    ]);
    if let Some(e) = &h.bolts[k].end {
        r.values.push(value(
            "pressure on the concrete at its end",
            "p",
            most / e.area,
            "Pa",
        ));
    }
    (r.parts).extend(pulls.iter().enumerate().map(|(k, t)| h.part(k, *t, 0.0)));
    mark(r, |p| p.pull);
}

fn pushed(h: &Held, r: &mut CaseResult, load: &FootLoad) {
    let s = match h.stresses(load) {
        Ok(s) => s,
        Err(why) => return r.open = Some(why.into()),
    };
    if s.most <= 0.0 {
        return;
    }
    r.values.extend([
        value("largest pressure under the plate", "p", s.most, "Pa"),
        value(
            "part of the plate that presses",
            "A",
            area(&s.pressed),
            "m²",
        ),
        value(
            "push on it",
            "N",
            -load.force[2] + h.pulls(&s).iter().sum::<f64>(),
            "N",
        ),
    ]);
    r.parts.push(PartForces {
        what: What::BasePlate,
        number: 1,
        pull: load.force[2],
        shear: 0.0,
        pressure: Some(s.most),
        governs: true,
    });
}

/// The cones of the pulled bolts: of the most pulled one, of the two most
/// pulled, and so on to all of them. The worst mean pull counts, so that bolts
/// that take little do not hide those that take much.
fn cones(h: &Held) -> Vec<CaseResult> {
    let ends: Vec<&End> = h.bolts.iter().filter_map(|b| b.end.as_ref()).collect();
    let depth = ends.iter().map(|e| e.depth).fold(f64::INFINITY, f64::min);
    let of = |which: &[usize]| {
        let all: Vec<Vec<P>> = which.iter().map(|k| ends[*k].plan.clone()).collect();
        h.of.cone(&all, depth)
    };
    // By which bolts pull: the same ones in many load cases.
    let mut known: HashMap<Vec<usize>, Cone> = HashMap::new();
    h.of.cases(|r, load| {
        let s = match h.stresses(load) {
            Ok(s) => s,
            Err(why) => return r.open = Some(why.into()),
        };
        let pulls = h.pulls(&s);
        let (_, most) = largest(&pulls);
        if most <= 0.0 {
            return;
        }
        // The most pulled bolt, the two most pulled, … all of them.
        let mut order: Vec<usize> = (0..pulls.len())
            .filter(|k| pulls[*k] > 1e-6 * most)
            .collect();
        order.sort_by(|a, b| pulls[*b].total_cmp(&pulls[*a]));
        let mut force = 0.0;
        // (Its mean pull, how many bolts, their force, their cones.)
        let mut worst: Option<(f64, usize, f64, Cone)> = None;
        for n in 1..=order.len() {
            force += pulls[order[n - 1]];
            let mut which = order[..n].to_vec();
            which.sort_unstable();
            let cone = *known.entry(which).or_insert_with_key(|w| of(w));
            if cone.area < NO_CONE {
                return r.open = Some(NO_CONCRETE.into());
            }
            let mean = force / cone.area;
            if worst.is_none_or(|w| mean > w.0 * (1.0 + 1e-9)) {
                worst = Some((mean, n, force, cone));
            }
        }
        let Some((mean, n, force, cone)) = worst else {
            return;
        };
        r.values.extend([
            value("pull of the concrete over the cone", "s", mean, "Pa"),
            value("bolts that pull it together", "n", n as f64, ""),
            value("force on the cone", "F", force, "N"),
            value(
                "their cones' area in plan, once where they cross",
                "A",
                cone.area,
                "m²",
            ),
            value("depth of the cones", "d", depth, "m"),
        ]);
        if cone.reaches {
            r.notes.push(REACHES.into());
        }
        r.parts.extend(order.iter().enumerate().map(|(j, k)| {
            let mut p = h.part(*k, pulls[*k], 0.0);
            p.governs = j < n;
            p
        }));
    })
}

/// A twist that is only rounding, N·m.
const NO_TWIST: f64 = 1.0;
const ONE_BOLT: &str = "one bolt holds no twist, and the leg's twist, or its force across beside the \
                        bolt, turns the plate about it: at least two bolts are needed";

fn sideways(h: &Held, key: Option<&(f64, f64, f64)>, r: &mut CaseResult, load: &FootLoad) {
    let [vx, vy, _] = load.force;
    // (A key stands in the middle and takes all of the force there.)
    let [fx, fy] = if key.is_some() { [0.0; 2] } else { [vx, vy] };
    // About the bolts' own middle, where the force does nothing but push them.
    let middle = h.middle();
    let twist = load.moment[2] - (middle[0] * fy - middle[1] * fx);
    if h.bolts.len() == 1 && twist.abs() > NO_TWIST {
        return r.open = Some(ONE_BOLT.into());
    }
    let from = |b: &Bolt| [0, 1].map(|i| b.at[i] - middle[i]);
    let polar: f64 = (h.bolts.iter().map(from))
        .map(|p| p[0].powi(2) + p[1].powi(2))
        .sum();
    let n = h.bolts.len() as f64;
    let by = if polar > 0.0 { twist / polar } else { 0.0 };
    let each: Vec<f64> = (h.bolts.iter().map(from))
        .map(|p| (fx / n - by * p[1]).hypot(fy / n + by * p[0]))
        .collect();
    let (_, most) = largest(&each);
    if let Some((along, across, deep)) = key {
        // In its corner both ways add up.
        let p = vx.abs() / (along * deep) + vy.abs() / (across * deep);
        let arm = h.grout + deep / 2.0;
        r.values.extend([
            value("pressure of the shear key", "p", p, "Pa"),
            value("shear on the key", "V", load.horizontal(), "N"),
            value(
                "moment where it meets the plate",
                "M",
                load.horizontal() * arm,
                "N\u{b7}m",
            ),
        ]);
        r.parts.push(PartForces {
            what: What::ShearKey,
            number: 1,
            pull: 0.0,
            shear: load.horizontal(),
            pressure: Some(p),
            governs: true,
        });
    }
    if most > 0.0 {
        r.values
            .push(value("largest shear of a bolt", "Vb", most, "N"));
        if h.grout > 0.0 {
            let m = most * h.grout;
            r.values
                .push(value("moment in it over the grout", "Mb", m, "N\u{b7}m"));
        }
        if key.is_none() {
            r.values
                .push(value("shear in all", "V", load.horizontal(), "N"));
            if h.is_beside() {
                let what = "what turns them about their own middle";
                r.values.push(value(what, "Mt", twist.abs(), "N\u{b7}m"));
            }
        }
        (r.parts).extend(each.iter().enumerate().map(|(k, v)| h.part(k, 0.0, *v)));
        if key.is_none() {
            mark(r, |p| p.shear);
        }
    }
}

/// The pull at which one bolt by a face breaks the concrete beside its end
/// out, N, as the tests had it in the mean: `d` its diameter, `wide` that of
/// its end, `cover` the concrete over the bolt, m; `strength` of the concrete
/// on cylinders, Pa.
pub(super) fn by_tests(d: f64, wide: f64, cover: f64, strength: f64) -> f64 {
    const INCH: f64 = 0.0254;
    const POUND: f64 = 4.448_221_615_260_5;
    let [d, wide, cover] = [d, wide, cover].map(|v| v / INCH);
    let psi = strength / (POUND / INCH / INCH);
    let bears = shank(wide) - shank(d);
    // (The net area counted is at most 4 D².)
    let bears = bears.min(4.0 * d * d);
    140.0 * bears * psi.sqrt() * (0.7 + (2.0 * cover / (wide - d)).ln()) * POUND
}

/// Each bolt held against the published tests of one by a face.
fn against_tests(h: &Held, end: Option<BoltEnd>, wide: Option<f64>) -> MethodResult {
    let strength = (h.of.input.foundation.concrete.as_ref()).and_then(|c| c.strength);
    let mut missing = Vec::new();
    if strength.is_none() {
        missing.push(
            "the concrete's compressive strength (page Measures, *Concrete*: `[concrete] \
                   strength`) is not given"
                .into(),
        );
    }
    if end == Some(BoltEnd::Hook) || h.bolts.iter().any(|b| b.end.is_none()) {
        missing.push("the tests had a washer or a nut at the bolts' ends".to_owned());
    }
    let mut cover = f64::INFINITY;
    let mut holds = f64::INFINITY;
    if let (true, Some(s), Some(wide)) = (missing.is_empty(), strength, wide) {
        for b in &h.bolts {
            let at = [b.at[0] + h.of.foot[0], b.at[1] + h.of.foot[1]];
            let c = to_the_edge(&[at], &h.of.plan) - b.d / 2.0;
            cover = cover.min(c);
            holds = holds.min(by_tests(b.d, wide, c, s.si()));
            if h.bolts[0]
                .end
                .as_ref()
                .is_some_and(|e| e.depth < 12.0 * (wide - b.d))
            {
                missing = vec![
                    "the bolts are shorter in the concrete than 12 times what their end stands \
                     out, which the equation is for"
                        .into(),
                ];
            }
        }
    }
    if missing.is_empty() && holds <= 0.0 {
        missing.push("the bolts are nearer to a face than the equation goes".into());
    }
    let about = About {
        id: FACE,
        title: "Anchor bolt by a face: against published tests",
        source: TESTS,
        assumptions: vec![
            not_safe(
                "the mean of tests on single bolts, not a value nearly all of them reach: 29 \
                 tests gave 1.03 times it in the mean, with a scatter of 0.16; safe with a factor \
                 for the scatter",
            ),
            not_safe(
                "one bolt by itself, only pulled: the report found several beside each other, \
                 and one with a shear, to hold considerably less, and gives no rule for it; safe \
                 once shown another way",
            ),
            neutral(
                "the bolt nearest to a face, with the largest pull of any bolt; the tests had \
                 bolts close to a face, and far from one the equation goes beyond them",
            ),
            safe("a square end counts as a round one within it"),
        ],
    };
    let cases = if missing.is_empty() {
        Ok((
            vec![
                value("concrete over the bolt, at least", "C'", cover, "m"),
                value("pull it breaks out at, by the tests", "Tn", holds, "N"),
            ],
            h.of.cases(|r, load| match h.stresses(load) {
                Ok(s) => {
                    let (_, most) = largest(&h.pulls(&s));
                    r.values
                        .push(value("largest pull in a bolt", "T", most, "N"));
                    r.ratio = Some(most / holds);
                }
                Err(why) => r.open = Some(why.into()),
            }),
        ))
    } else {
        Err(missing)
    };
    let mut out = found(about, cases);
    out.kind = Kind::Comparison;
    out
}

/// The methods of a base plate.
pub(super) fn methods(of: &Of, p: &BasePlate) -> Vec<MethodResult> {
    let held = Held::new(of, p);
    let about = |id, title, assumptions| About {
        id,
        title,
        source: SOURCE,
        assumptions,
    };
    let run = |f: &dyn Fn(&Held) -> Vec<CaseResult>| match &held {
        Ok(h) => Ok((inputs(h), f(h))),
        Err(why) => Err(why.clone()),
    };
    let key = |k: &ShearKey| Some((k.length?.si(), k.width?.si(), k.depth?.si()));
    let end = p.bolts.as_ref().and_then(|b| b.end);
    let stiff = not_safe(
        "the plate is taken as stiff; one that bends presses more under the pole's wall or the \
         leg and pries its bolts, which are pulled more; safe where it is thick enough not to \
         bend, or stiffened",
    );
    let thread = match held.as_ref().map(|h| h.thread.1) {
        Ok(true) => neutral(
            "in its thread a bolt has the area given for it, and the pull there is taken as even \
             over it",
        ),
        _ => safe(
            "the area in the thread is not given: 0.6 of the shank's is taken. That is on the \
             safe side for a thread with flanks at 60\u{b0} and a pitch up to d/5.5, as usual \
             anchor bolts have: the circle at its root is larger. Another one, a coil or a \
             trapezoidal thread, can have less: give its area, the one of its data sheet",
        ),
    };
    let shares = neutral(
        "plate, concrete and bolts are elastic and bolt and concrete strain alike at the plate, \
         as a bar in concrete does; a bolt free to stretch over its length takes a little less \
         and the concrete presses more. Bolts take no push, and their tightening is not counted",
    );
    let of_end = || match end {
        Some(BoltEnd::Hook) => not_safe_here(
            "a hook can straighten and slip out before the concrete gives; safe with a nut or a \
             plate at the end instead",
        ),
        _ => not_safe(
            "the end is taken as stiff: a thin plate bends and presses more beside the bolt; \
             safe where it is thick enough not to",
        ),
    };
    let ends = || match &held {
        Ok(h) if h.bolts.iter().any(|b| b.end.is_none()) => Err(vec![
            "what holds the anchor bolts at their end is not given".to_owned(),
        ]),
        _ => run(&|h| cones(h)),
    };
    let mut out = vec![
        found(
            about(
                PULL,
                "Hold in the concrete, pulled: the anchor bolts",
                vec![stiff.clone(), shares.clone(), thread, of_end()],
            ),
            run(&|h| of.cases(|r, l| pulled(h, r, l))),
        ),
        found(
            about(
                CONE,
                "Hold in the concrete, pulled: the concrete over it",
                [
                    of_cones("the bolts"),
                    vec![safe(
                        "the most pulled bolt by itself, the two most pulled together, and so on \
                         to all of them, over what their cones cover, once where they cross: the \
                         largest mean pull counts",
                    )],
                ]
                .concat(),
            ),
            ends(),
        ),
        found(
            about(
                PUSH,
                "Hold in the concrete, pushed: under the base plate",
                vec![stiff, shares],
            ),
            run(&|h| of.cases(|r, l| pushed(h, r, l))),
        ),
    ];
    let given = p
        .shear_key
        .as_ref()
        .map(|k| (key(k), of.lacks("base_plate.shear_key")));
    let (title, mut assumes) = match &given {
        None => (
            "Hold in the concrete, across: the anchor bolts",
            vec![not_safe(
                "all bolts share the shear alike; where their holes have play the first to touch \
                 take more; safe with washers welded to the plate, or a shear key",
            )],
        ),
        Some(_) => (
            "Hold in the concrete, across: the shear key",
            vec![neutral(
                "the key takes all of the shear, pressing alike over its depth in the concrete, \
                 and the bolts a twist",
            )],
        ),
    };
    assumes.extend([
        safe("the friction under the plate is not counted"),
        safe(
            "over the grout a bolt bends like one held in the concrete and free at the plate; \
             the grout does not support it",
        ),
        not_safe(
            "how bolts or key press the concrete towards the nearest face, and break it out \
             there, is not followed; safe once designed",
        ),
    ]);
    out.push(found(
        about(SHEAR, title, assumes),
        match &given {
            Some((None, why)) => Err(why.clone()),
            Some((Some(k), _)) => run(&|h| of.cases(|r, l| sideways(h, Some(k), r, l))),
            None => run(&|h| of.cases(|r, l| sideways(h, None, r, l))),
        },
    ));
    if let Some(h) = held.as_ref().ok().filter(|h| h.is_beside()) {
        let off = 1e3 * h.beside();
        for m in &mut out {
            let what = match (m.id, &given) {
                (PULL | PUSH, _) => "the pull or push and its moment are held",
                (SHEAR, None) => "a force across turns the plate about it, and they are sheared",
                _ => continue,
            };
            m.assumptions.push(neutral(&format!(
                "the bolts' middle lies {off:.0} mm off the leg's axis: {what} by each bolt where \
                 it is"
            )));
        }
    }
    if let Ok(h) = &held {
        let wide = p.bolts.as_ref().and_then(|b| b.end_size).map(|s| s.si());
        out.push(against_tests(h, end, wide));
    }
    out
}

fn inputs(h: &Held) -> Vec<Value> {
    let mut out = vec![
        value("bolts", "n", h.bolts.len() as f64, ""),
        value("area of the plate", "Ap", area(&h.plate), "m²"),
    ];
    out.push(value("area in a bolt's thread", "As", h.thread.0, "m²"));
    if let Some(n) = h.ratio {
        out.push(value(
            "steel's elasticity over the concrete's",
            "n_E",
            n,
            "",
        ));
    }
    if let Some(e) = h.bolts.iter().find_map(|b| b.end.as_ref()) {
        out.push(value("area a bolt's end bears with", "Ab", e.area, "m²"));
    }
    let beside = |p: &[P]| to_the_edge(p, &h.of.plan);
    let least = (h.bolts.iter())
        .map(|b| {
            b.end.as_ref().map_or_else(
                || {
                    let at = [b.at[0] + h.of.foot[0], b.at[1] + h.of.foot[1]];
                    beside(&circle(at, b.d / 2.0))
                },
                |e| beside(&e.plan),
            )
        })
        .fold(f64::INFINITY, f64::min);
    out.push(value("concrete beside them, at least", "c", least, "m"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test of report 29-2F: a bolt of 1.75 in with a washer of 4 in,
    /// 2.5 in of cover, concrete of 3950 psi. The report prints 133.9 kip;
    /// the bolt held 139.8 kip.
    #[test]
    fn a_published_test_is_met() {
        let inch = 0.0254;
        let psi = 6894.757;
        let kip = 4448.222;
        let t = by_tests(1.75 * inch, 4.0 * inch, 2.5 * inch, 3950.0 * psi) / kip;
        assert!((t - 133.9).abs() < 0.2, "{t}");
        assert!((139.8 / t - 1.04).abs() < 0.01);
    }
}
