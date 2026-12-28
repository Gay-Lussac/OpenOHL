// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A chimney or a block under what its leg or pole puts on it.
//!
//! A chimney hangs on the pad and holds the leg up: at the depth z below its
//! top N, V = H and M = M₀ + H·z, both ways at once. A block is held by the
//! ground along its sides: its largest moment is the one the ground's methods
//! found.

mod ends;

use std::f64::consts::FRAC_PI_4;

use ohl_foundation_model::bodies::Part;
use ohl_foundation_model::inside::{What, plan_of};
use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::plan::{P, area, outline};

use super::{
    BLOCK, BLOCK_PRESSED, BLOCK_SHEAR, CHIMNEY, CHIMNEY_PRESSED, CHIMNEY_SHEAR, Cross, FootResult,
    NOT_HELD, Of, PLANE, Stress, TRUSS, si,
};
use crate::hold::{About, by_first, found, mark};
use crate::methods::{neutral, not_safe, safe};
use crate::plane::Load;
use crate::result::{CaseResult, MethodResult, SectionForces, Turned, Value};
use crate::value;

/// Said where a block's shear is not known.
const NO_SHEAR: &str = "how the ground presses along the block is not known for this load: it is \
                        above the ground's resistance, or neither the subgrade modulus nor the \
                        strengths of all its layers are given";

/// Above it a twist is one, N·m.
const TWISTED: f64 = 1.0;

/// The chimney or the block of one foot.
struct Upright<'a> {
    of: &'a Of<'a>,
    foot: usize,
    found: Option<&'a FootResult>,
    outline: Vec<P>,
    half: [f64; 2],
    round: bool,
    /// Its middle in plan and its underside.
    at: P,
    bottom: f64,
    /// Its height, m.
    high: f64,
    /// Its bars at its foot: the starter bars where they lap.
    bars: Vec<Cross<'a>>,
    /// Its uprights, halfway up.
    uprights: Vec<Cross<'a>>,
}

pub(super) fn methods(
    of: &Of,
    foot: usize,
    found: Option<&FootResult>,
    measures: &[Value],
) -> Vec<MethodResult> {
    let Some(body) = of.body(foot, &[Part::Chimney, Part::Block]) else {
        return Vec::new();
    };
    let ([x, y], half, round, bottom, top) = plan_of(&body.shape);
    let to = |p: [f64; 3]| [p[0] - x, p[1] - y];
    // (Through its foot, or halfway down a block, whose bars end above it.)
    let block = body.part == Part::Block;
    let half_way = f64::midpoint(bottom, top);
    let cut = if block { half_way } else { bottom };
    let starts = (of.inside.bars.iter()).any(|b| b.foot == Some(foot) && b.what == What::Starter);
    let lowest = if starts { What::Starter } else { What::Upright };
    let through = |what: What, z: f64| of.through(Some(foot), &[what], (2, z), to);
    let u = Upright {
        of,
        foot,
        found,
        outline: outline(&body.shape)
            .into_iter()
            .map(|p| to([p[0], p[1], 0.0]))
            .collect(),
        half,
        round,
        at: [x, y],
        bottom,
        high: top - bottom,
        bars: through(lowest, cut),
        uprights: through(What::Upright, half_way),
    };
    if block {
        // (The depth counted on starts below the surface.)
        let counted = (measures.iter())
            .find(|v| v.symbol == "L")
            .map_or(0.0, |v| v.value);
        return u.block(counted);
    }
    let mut out = u.bent(
        [CHIMNEY, CHIMNEY_PRESSED],
        &|load, _| Ok(load),
        &u.of_chimney(),
    );
    out.push(u.shear());
    out.extend(u.foot());
    out.extend(u.head(false));
    out
}

/// One section under one load.
#[derive(Clone, Copy)]
struct At {
    /// Below the top, m.
    z: f64,
    load: FootLoad,
    /// The moment about x and y there, N·m.
    moment: [f64; 2],
}

impl Upright<'_> {
    fn of_chimney(&self) -> Vec<crate::result::Assumption> {
        let mut out = vec![
            safe(
                "the bars hold the whole load at the chimney's foot and at its top; what the stub \
                 or the ground beside takes of it is not counted",
            ),
            safe(
                "the chimney's own weight presses on the concrete, and is not counted where it \
                 would hold the leg down",
            ),
            not_safe(
                "what the chimney's own bending adds to its moment is not in it; it is small in a \
                 stocky one with ground beside it; safe once a slender one is calculated so",
            ),
        ];
        if self.of.input.foundation.frame.is_some() {
            out.push(safe(
                "with the leg's own load and with the footing's share in every state of the frame, \
                 each over the whole height; the worst counts",
            ));
        }
        out
    }

    /// The loads the chimney has in the load case `k`: the leg's, and the
    /// footing's share in a frame.
    fn loads(&self, k: usize, leg: &FootLoad) -> Vec<FootLoad> {
        let mut out = vec![*leg];
        out.extend((self.of.on_a_slab.iter()).map(|p| p.on_a_chimney(leg, k, self.high)));
        let base = (self.found.iter())
            .flat_map(|f| &f.methods)
            .filter_map(|m| m.cases.get(k))
            .flat_map(|c| &c.base);
        for b in base {
            // (The push of the ground uphill as it is on the chimney too.)
            let mut leans = b.load;
            leans.moment[0] += b.leans[0];
            leans.moment[1] += b.leans[1];
            for l in [b.load, leans] {
                if !out.contains(&l) {
                    out.push(l);
                }
            }
        }
        out
    }

    /// The push on a section and where it acts; with the weight above it.
    fn on(&self, a: &At, weight: bool) -> Load {
        let above = if weight {
            self.of.heavy() * area(&self.outline) * a.z
        } else {
            0.0
        };
        Load {
            push: above - a.load.force[2],
            first: [a.moment[1], -a.moment[0]],
        }
    }

    /// The stresses at `a` with its weight and without: the larger pull of
    /// the one, the larger pressure of the other.
    fn both(&self, a: &At) -> [Stress; 2] {
        [false, true].map(|w| (self.of).stresses(&self.outline, &self.bars, self.on(a, w)))
    }

    fn forces(&self, a: &At) -> SectionForces {
        SectionForces {
            at: a.z,
            axial: a.load.force[2],
            shear: a.load.horizontal(),
            moment: a.moment[0].hypot(a.moment[1]),
        }
    }

    /// The pull of its bars and the pressure on its concrete, in the sections
    /// `at` gives for a load.
    fn bent(
        &self,
        ids: [&'static str; 2],
        checked: &dyn Fn(Vec<At>, usize) -> Result<Vec<At>, String>,
        assumed: &[crate::result::Assumption],
    ) -> Vec<MethodResult> {
        [false, true]
            .map(|pressed| {
                let cases = self.of.cases(self.foot, |r, k, leg| {
                    let loads = self.loads(k, leg);
                    let ends = |l: &FootLoad| {
                        [0.0, self.high].map(|z| At {
                            z,
                            load: *l,
                            moment: l.moment_at(z),
                        })
                    };
                    let at = match checked(loads.iter().flat_map(ends).collect(), k) {
                        Ok(at) => at,
                        Err(why) => {
                            r.open = Some(why);
                            return;
                        }
                    };
                    self.worst(r, &at, pressed);
                });
                let mut assumptions = self.of.shared(!self.bars.is_empty());
                assumptions.extend(assumed.iter().cloned());
                let title = match ids[usize::from(pressed)] {
                    CHIMNEY => "Inside the concrete, chimney: its upright bars",
                    CHIMNEY_PRESSED => "Inside the concrete, chimney: pressed",
                    BLOCK => "Inside the concrete, block: its upright bars",
                    _ => "Inside the concrete, block: pressed",
                };
                let about = About {
                    id: ids[usize::from(pressed)],
                    title,
                    source: PLANE,
                    assumptions,
                };
                found(about, Ok((self.inputs(), cases)))
            })
            .into()
    }

    fn worst(&self, r: &mut CaseResult, at: &[At], pressed: bool) {
        let by = |s: &Stress| if pressed { s.most() } else { s.pull() };
        let turned = |a: &At| a.moment[0].hypot(a.moment[1]);
        let mut worst: Option<(At, Stress)> = None;
        for a in at {
            let [light, heavy] = self.both(a);
            if matches!(light, Stress::Not) || matches!(heavy, Stress::Not) {
                r.open = Some(NOT_HELD.into());
                return;
            }
            let s = if pressed { heavy } else { light };
            let more = worst.as_ref().is_none_or(|(b, was)| {
                by(&s) > by(was) || (by(&s) == by(was) && turned(a) > turned(b))
            });
            if more {
                worst = Some((*a, s));
            }
        }
        let Some((a, s)) = worst else { return };
        let f = self.forces(&a);
        if pressed {
            r.values.extend(s.most_value());
        } else {
            r.values.extend(s.pull_value("an upright bar"));
        }
        r.values.extend([
            value("bending moment", "M", f.moment, "N·m"),
            value("axial force, pulled above 0", "N", f.axial, "N"),
            value("below its top", "z", f.at, "m"),
        ]);
        r.along = (at.iter())
            .filter(|b| b.load == a.load)
            .map(|b| self.forces(b))
            .collect();
        if !pressed {
            r.parts = s.parts(&self.bars);
            mark(r, |p| p.pull);
        }
    }

    fn inputs(&self) -> Vec<Value> {
        let mut out = if self.round {
            vec![value("diameter", "", 2.0 * self.half[0], "m")]
        } else {
            vec![
                value("side across the line", "", 2.0 * self.half[0], "m"),
                value("side along the line", "", 2.0 * self.half[1], "m"),
            ]
        };
        out.push(value("height", "", self.high, "m"));
        if let Some(b) = self.bars.first() {
            let all: f64 = self.bars.iter().map(Cross::area).sum();
            out.extend([
                value("upright bars", "", self.bars.len() as f64, ""),
                value("diameter of a bar", "", b.bar.diameter, "m"),
                value(
                    "steel over the concrete's section",
                    "",
                    all / area(&self.outline),
                    "",
                ),
            ]);
            if let Some(n) = self.of.ratio {
                out.push(value("steel's elasticity over the concrete's", "n", n, ""));
            }
        }
        out
    }

    /// From the outermost of its bars on one side to those on the other, m.
    fn arm(&self) -> [f64; 2] {
        [0, 1].map(|i| {
            let of = self.bars.iter().map(|b| b.at[i]);
            of.clone().fold(f64::MIN, f64::max) - of.fold(f64::MAX, f64::min)
        })
    }

    /// The diameter and the spacing of links that go round bars, m.
    fn links(&self) -> Option<(f64, f64)> {
        (self.of.input.foundation.inside_parts().cage)
            .and_then(|c| c.links.as_ref())
            .and_then(|l| Some((si(l.diameter)?, si(l.spacing)?)))
            .filter(|_| self.arm().iter().all(|a| *a > 0.0))
    }

    /// The chimney's shear, and what its links take of it.
    fn shear(&self) -> MethodResult {
        let whole = area(&self.outline);
        let mut twisted = false;
        let cases = self.of.cases(self.foot, |r, k, leg| {
            let most = (self.loads(k, leg).into_iter())
                .max_by(|a, b| a.horizontal().total_cmp(&b.horizontal()));
            let Some(l) = most else { return };
            twisted |= l.moment[2].abs() > TWISTED;
            let v = l.horizontal();
            r.values.extend(self.of_a_link([l.force[0], l.force[1]]));
            r.values.extend([
                value("shear over the section", "τ", v / whole, "Pa"),
                value("shear force", "V", v, "N"),
            ]);
        });
        let mut assumptions = vec![safe(
            "the whole horizontal force goes down the chimney; what the ground beside it takes is \
             not counted",
        )];
        assumptions.extend(self.by_links(twisted));
        let about = About {
            id: CHIMNEY_SHEAR,
            title: "Inside the concrete, chimney: shear",
            source: TRUSS,
            assumptions,
        };
        found(about, Ok((self.inputs(), cases)))
    }

    /// The pull of a link that takes all of the shear `v`, each way by its two
    /// legs that way; none without links.
    fn of_a_link(&self, v: [f64; 2]) -> Option<Value> {
        let ((d, s), arm) = (self.links()?, self.arm());
        let legs = 2.0 * FRAC_PI_4 * d * d;
        let pull = if self.round {
            v[0].hypot(v[1]) * s / (legs * FRAC_PI_4 * arm[0].min(arm[1]))
        } else {
            (0..2)
                .map(|i| v[i].abs() * s / (legs * arm[i]))
                .fold(0.0, f64::max)
        };
        let what = "pull of a link that takes all of it";
        Some(value(what, "σ_w", pull, "Pa"))
    }

    /// What is said of links that take the shear, or of none.
    fn by_links(&self, twisted: bool) -> Vec<crate::result::Assumption> {
        let mut assumptions = Vec::new();
        if self.links().is_some() {
            assumptions.push(safe(
                "the links take all the shear, the concrete nothing; the struts between the \
                 outermost uprights rise at 45°, and flatter ones would need fewer links",
            ));
            if self.round {
                assumptions.push(neutral(
                    "round links pull along the force with π/4 of what straight ones would",
                ));
            }
        } else {
            assumptions.push(not_safe(
                "no links, or no uprights they go round, are given: the shear is the concrete's \
                 alone; safe with links, or once a design code allows it",
            ));
        }
        if twisted {
            assumptions.push(not_safe(
                "the foot is twisted about its upright axis too, and that is not in the shear; \
                 safe once it is added",
            ));
        }
        assumptions
    }

    /// A depth of a block below the depth `counted` from, from its top, m.
    fn below_top(&self, counted: f64, z: f64) -> f64 {
        (self.high - counted + z).clamp(0.0, self.high)
    }

    /// The section of a block at `t`, turned the way it is at the surface.
    fn turned_at(&self, counted: f64, t: &Turned) -> At {
        let way = t.load.moment_at(self.high - counted);
        let size = way[0].hypot(way[1]);
        let way = if size > 0.0 {
            way.map(|m| m / size)
        } else {
            [1.0, 0.0]
        };
        At {
            z: self.below_top(counted, t.z),
            load: t.load,
            moment: way.map(|w| w * t.moment),
        }
    }

    /// What a block has in it along its depth in the load case `k`.
    fn slices(&self, k: usize) -> impl Iterator<Item = &Turned> {
        (self.found.iter().flat_map(|f| &f.methods))
            .filter_map(move |m| m.cases.get(k))
            .flat_map(|c| &c.turned)
    }

    /// A block's shear, by both ways the ground can press.
    fn sheared(&self, counted: f64) -> MethodResult {
        let whole = area(&self.outline);
        let mut twisted = false;
        let cases = self.of.cases(self.foot, |r, k, leg| {
            twisted |= leg.moment[2].abs() > TWISTED;
            let most = self.slices(k).max_by(|a, b| a.shear.total_cmp(&b.shear));
            // (Only where the largest moment stands there is none.)
            let Some(s) = most.filter(|_| self.slices(k).any(|s| s.shear > 0.0)) else {
                if leg.horizontal() > 0.0 || leg.moment[0].hypot(leg.moment[1]) > 0.0 {
                    r.open = Some(NO_SHEAR.into());
                }
                return;
            };
            // (Whichever way it goes: by the shorter arm.)
            let arm = self.arm();
            let way = if arm[0] < arm[1] {
                [s.shear, 0.0]
            } else {
                [0.0, s.shear]
            };
            r.values.extend(self.of_a_link(way));
            r.values.extend([
                value("shear over the section", "τ", s.shear / whole, "Pa"),
                value("largest shear force in it", "V", s.shear, "N"),
                value("below its top", "z", self.below_top(counted, s.z), "m"),
                value("horizontal force at its top", "H", s.load.horizontal(), "N"),
            ]);
        });
        let mut assumptions = vec![
            safe(
                "the ground presses in two ways, and the larger shear counts: as springs that never \
                 yield, and with all it carries down to the depth the block turns about and back \
                 below, in the proportion of the load; friction on the sides and the base's hold \
                 against sliding are left out",
            ),
            not_safe(
                "that the real pressures lie between the two is not proved; ground much stiffer at \
                 the top and the toe than between gives more; safe with a load test or a factor that \
                 covers it",
            ),
        ];
        assumptions.extend(self.by_links(twisted));
        let about = About {
            id: BLOCK_SHEAR,
            title: "Inside the concrete, block: shear",
            source: TRUSS,
            assumptions,
        };
        found(about, Ok((self.inputs(), cases)))
    }

    /// A block where the ground's methods found its largest moment.
    fn block(&self, counted: f64) -> Vec<MethodResult> {
        let methods = self.found.map_or(&[][..], |f| &f.methods);
        let largest = |k: usize| {
            (methods.iter())
                .filter_map(|m| {
                    let c = m.cases.get(k)?;
                    Some((c.value("M_max")?, c.value("z_M")?))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
        };
        let there = |at: Vec<At>, k: usize| {
            // (With the push of the ground uphill only by those noted with it.)
            let largest = largest(k).filter(|_| !self.of.pushed);
            let largest = largest.map(|(moment, z)| Turned {
                load: at[0].load,
                moment,
                z,
                shear: 0.0,
            });
            let all: Vec<At> = (self.slices(k).copied().chain(largest))
                .map(|t| self.turned_at(counted, &t))
                .collect();
            if all.is_empty() {
                return Err(
                    "no method of the ground gives a largest moment for this load: it is \
                     above the ground's resistance, or a value of the ground is missing"
                        .to_owned(),
                );
            }
            Ok(all)
        };
        let mut assumed = vec![
            safe(
                "the largest moment by any of the ground's methods, and by the two ways the ground \
                 can press that its shear is found with",
            ),
            safe(
                "its own weight above the section presses on the concrete, and is not counted \
                 where it would hold the bars",
            ),
        ];
        let socket = self
            .of
            .input
            .foundation
            .block
            .as_ref()
            .is_some_and(|b| b.socket.is_some());
        if socket {
            assumed.push(not_safe(
                "the hole the pole stands in counts as concrete, and what the pole presses on its \
                 rim is not looked at; safe where the largest moment lies below the hole and its \
                 rim is designed",
            ));
        }
        let mut out = self.bent([BLOCK, BLOCK_PRESSED], &there, &assumed);
        out.iter_mut().for_each(by_first);
        out.push(self.sheared(counted));
        out.extend(self.deeper(counted));
        out.extend(self.lapped(counted));
        out.extend(self.head(true));
        out
    }
}
