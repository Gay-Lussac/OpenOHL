// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The beams of a frame under the forces the frame's own calculation finds in
//! them, in every one of its states.
//!
//! A twist T goes round as in a thin tube (R. Bredt): a shear T/(2·A) per
//! metre round the area A within the links; with struts at 45° it pulls the
//! links by as much per metre, and all bars along the beam by T·u/(2·A), u
//! being the way round.

use std::f64::consts::FRAC_PI_4;

use ohl_foundation_model::bends::beyond;
use ohl_foundation_model::bodies::Part;
use ohl_foundation_model::inside::{What, plan_of};
use ohl_foundation_model::laps::Laps;

use super::ends::{
    Needed, SOURCE, along_laps, assumed, assumed_of_laps, in_pieces, longest, sheared,
};
use super::{BEAM, BEAM_ENDS, BEAM_LAPS, Cross, NOT_HELD, Of, PLANE, Stress, rectangle, si};
use crate::framed::FORCES;
use crate::hold::{About, by_first, found, mark};
use crate::methods::{not_safe, not_safe_here, safe};
use crate::plane::Load;
use crate::result::{BeamBent, CaseResult, MethodResult, Results, Value};
use crate::value;

const SHEAR: &str = "section-beam-shear";

/// Said of the beams in place of their strength.
const NOT_COMPARED: &str = "NOT ON THE SAFE SIDE: the stresses in the frame's beams are given and \
     compared with nothing, and so is the bond their bars need in the footings; how those hand it \
     on is not looked at: they can fail before the ground does, and the \
     calculation hands them all they are stiff enough for; safe once a design code's strengths and \
     rules are held against them";
/// The same where the footings have bars too: once of both, in the place of
/// [`super::NOT_COMPARED`].
const NONE_COMPARED: &str = "NOT ON THE SAFE SIDE: the forces and stresses in the concrete and its \
     bars, the frame's beams' too, and the bond the bars need at their ends, are given and compared \
     with nothing; how the footings hand on what the beams' bars pull, cracks, and loads that come \
     and go are not looked at: steel or concrete can fail before the ground does, and the beams get \
     all they are stiff enough for; safe once a design code's strengths and rules are held against \
     them";
const INSTEAD_OF: &str = "NOT ON THE SAFE SIDE: the strength of the frame's beams";

struct Beams<'a> {
    of: &'a Of<'a>,
    /// Half the width and the height, m.
    half: [f64; 2],
    /// The bars along those that run along x and along y, below and above.
    bars: [Vec<Cross<'a>>; 2],
    /// The middle of the beam each of them is of along it, and half its
    /// length, m.
    middle: [f64; 2],
    long: [f64; 2],
    /// The links' diameter and spacing, m.
    links: Option<[f64; 2]>,
    /// Half the width and the height within the links' middle, m.
    within: [f64; 2],
}

impl Beams<'_> {
    /// The way round within the links, m, and the area there, m².
    fn tube(&self) -> [f64; 2] {
        let [a, b] = self.within;
        [4.0 * (a + b), 4.0 * a * b]
    }

    /// The pull along the beam by its twist, N.
    fn by_twist(&self, b: &BeamBent) -> f64 {
        let [round, area] = self.tube();
        b.twist.abs() * round / (2.0 * area)
    }

    /// How many bars a beam has (of two by two, none run the other way).
    fn along(&self) -> usize {
        self.bars[0].len().max(self.bars[1].len())
    }

    /// The axis `b` runs along.
    fn run_of(&self, b: &BeamBent) -> usize {
        let [from, to] = b.feet.map(|k| self.of.input.loads.feet[k].position);
        usize::from((to[1] - from[1]).abs() > (to[0] - from[0]).abs())
    }

    /// What its bars and its concrete take there, without the shear.
    fn load(&self, b: &BeamBent) -> Load {
        Load {
            push: -(b.axial + self.by_twist(b)),
            first: [-b.moment[1], b.moment[0]],
        }
    }

    fn stresses(&self, b: &BeamBent) -> Stress {
        let load = self.load(b);
        self.of
            .stresses(&rectangle(self.half), &self.bars[self.run_of(b)], load)
    }

    /// The arms of the shear truss, m, level and upright: between the
    /// outermost bars along `b` (without some of them, within the links).
    fn arms(&self, b: &BeamBent) -> [f64; 2] {
        [0, 1].map(|k| {
            let at = (self.bars[self.run_of(b)].iter()).map(|c| c.at[k]);
            let far = at.clone().fold(f64::MIN, f64::max) - at.fold(f64::MAX, f64::min);
            let links = 2.0 * self.within[k];
            if far > 0.0 { far.min(links) } else { links }
        })
    }

    /// The pull of a link's leg, upright and level, Pa.
    fn legs(&self, b: &BeamBent) -> Option<f64> {
        let [d, s] = self.links?;
        let by_twist = b.twist.abs() / (2.0 * self.tube()[1]);
        let [wide, high] = self.arms(b);
        let most = (b.shear[0].abs() / (2.0 * high)).max(b.shear[1].abs() / (2.0 * wide));
        Some((most + by_twist) * s / (FRAC_PI_4 * d * d))
    }

    fn place(&self, b: &BeamBent) -> String {
        let id = |k: usize| self.of.input.loads.feet[k].id.as_str();
        let [from, to] = b.feet.map(id);
        format!("beam {from}–{to}, {:.2} m from {from}", b.at)
    }

    fn forces(b: &BeamBent) -> [Value; 5] {
        [
            value(
                "bending moment, underside stretched above 0",
                "M",
                b.moment[0],
                "N·m",
            ),
            value("level bending moment", "M_h", b.moment[1].abs(), "N·m"),
            value("axial force, pulled above 0", "N", b.axial, "N"),
            value("shear force", "V", b.shear[0].abs(), "N"),
            value("twisting moment", "T", b.twist.abs(), "N·m"),
        ]
    }

    fn run(
        &self,
        r: &Results,
        about: About,
        f: impl Fn(&mut CaseResult, &[BeamBent]),
    ) -> Option<MethodResult> {
        let from = r.frame.iter().find(|m| m.id == FORCES)?;
        if !from.missing.is_empty() {
            return Some(found(about, Err(from.missing.clone())));
        }
        let cases = (from.cases.iter())
            .map(|c| {
                let mut out = CaseResult::new(c.case, &self.of.input.loads.cases[c.case], c.demand);
                out.open.clone_from(&c.open);
                f(&mut out, &c.bent);
                out
            })
            .collect();
        let mut inputs = vec![
            value("width of a beam", "", 2.0 * self.half[0], "m"),
            value("height of a beam", "", 2.0 * self.half[1], "m"),
            value("bars along a beam", "", self.along() as f64, ""),
        ];
        if let Some(n) = self.of.ratio {
            inputs.push(value("steel's elasticity over the concrete's", "n", n, ""));
        }
        let mut m = found(about, Ok((inputs, cases)));
        by_first(&mut m);
        Some(m)
    }
}

/// Adds the stresses in the beams beside the forces in them.
pub(super) fn add(of: &Of, r: &mut Results) {
    let Some(body) = of.bodies.iter().find(|b| b.part == Part::Beam) else {
        return;
    };
    let (_, half, _, bottom, top) = plan_of(&body.shape);
    // (Through the middle of the first that runs along each axis: the bars of
    // those that cross can lie at another height.)
    let feet: Vec<[f64; 3]> = of.input.loads.feet.iter().map(|f| f.position).collect();
    let beside = 1 - body.runs(&feet);
    let (mut middle, mut long) = ([0.0; 2], [0.0; 2]);
    let bars = [0, 1].map(|run| {
        let beside = 1 - run;
        let mut all = of.bodies.iter().filter(|b| b.part == Part::Beam);
        let Some((at, half, _, bottom, top)) =
            (all.find(|b| b.runs(&feet) == run)).map(|b| plan_of(&b.shape))
        else {
            return Vec::new();
        };
        let level = f64::midpoint(bottom, top);
        (middle[run], long[run]) = (at[run], half[run]);
        of.through(
            None,
            &[What::BeamBelow, What::BeamAbove],
            (run, at[run]),
            |p| [p[beside] - at[beside], p[2] - level],
        )
        .into_iter()
        .filter(|b| b.at[0].abs() < half[beside])
        .collect::<Vec<Cross>>()
    });
    let given = of.input.foundation.inside_parts().beams;
    let links = (given.and_then(|b| b.links.as_ref()))
        .and_then(|l| Some([si(l.diameter)?, si(l.spacing)?]));
    let cover = given.and_then(|b| si(b.cover)).unwrap_or(0.0);
    let inset = cover + links.map_or(0.0, |l| l[0] / 2.0);
    let beams = Beams {
        of,
        half: [half[beside], (top - bottom) / 2.0],
        bars,
        middle,
        long,
        links,
        within: [half[beside] - inset, (top - bottom) / 2.0 - inset],
    };
    if beams.within.iter().any(|v| *v <= 0.0) {
        return;
    }
    let every = || {
        safe(
            "every state of the frame, where each beam is bent and sheared most, all forces of \
             that place at once; the worst counts",
        )
    };
    let mut assumptions = of.shared(beams.along() > 0);
    assumptions.extend([
        every(),
        safe(
            "a twist goes round within the links as in a thin tube (R. Bredt), and pulls all bars \
             along the beam too, the struts between the cracks at 45°",
        ),
    ]);
    let about = About {
        id: BEAM,
        title: "Inside the concrete, beams: their bars",
        source: PLANE,
        assumptions,
    };
    let bent = beams.run(r, about, |c, all| {
        let mut worst: Option<(&BeamBent, Stress)> = None;
        for b in all {
            let s = beams.stresses(b);
            if matches!(s, Stress::Not) {
                c.open = Some(NOT_HELD.into());
                return;
            }
            let more = worst.as_ref().is_none_or(|(was, w)| {
                s.pull() > w.pull()
                    || (s.pull() == w.pull() && b.moment[0].abs() > was.moment[0].abs())
            });
            if more {
                worst = Some((b, s));
            }
        }
        let Some((b, s)) = worst else { return };
        c.values.extend(s.pull_value("a bar"));
        c.values.extend(Beams::forces(b));
        c.values.extend(s.most_value());
        c.notes.push(format!("largest in {}", beams.place(b)));
        // (The bars are looked at in one beam: here those of this one.)
        c.parts = s.parts(&beams.bars_of(b));
        mark(c, |p| p.pull);
    });
    let mut assumptions = vec![every()];
    assumptions.push(if links.is_some() {
        safe(
            "the links take all the shear and the twist, the concrete nothing, with struts at 45°; \
             flatter ones would need fewer links",
        )
    } else {
        not_safe_here(
            "no links are given: shear and twist are the concrete's alone; safe with links, or \
             once a design code allows it",
        )
    });
    let about = About {
        id: SHEAR,
        title: "Inside the concrete, beams: shear, twist and links",
        source: super::TRUSS,
        assumptions,
    };
    let shear = beams.run(r, about, |c, all| {
        let [a, b] = beams.half.map(|v| 2.0 * v);
        // (Without links by the shear over the whole section.)
        let of = |x: &BeamBent| (beams.legs(x)).unwrap_or(x.shear[0].hypot(x.shear[1]) / (a * b));
        let Some(x) = all.iter().max_by(|x, y| of(x).total_cmp(&of(y))) else {
            return;
        };
        c.values.push(if beams.links.is_some() {
            value("pull of a link that takes all of it", "σ_w", of(x), "Pa")
        } else {
            value(
                "shear over the section, without the twist",
                "τ",
                of(x),
                "Pa",
            )
        });
        c.values.extend([
            value("shear force", "V", x.shear[0].abs(), "N"),
            value("level shear force", "V_h", x.shear[1].abs(), "N"),
            value("twisting moment", "T", x.twist.abs(), "N·m"),
        ]);
        c.notes.push(format!("largest in {}", beams.place(x)));
    });
    let ends = beams.ends(r);
    let lapped = beams.lapped(r);
    let all = bent.into_iter().chain(shear).chain(ends).chain(lapped);
    r.frame.extend(all);
    let of_both = (r.not_calculated.iter()).position(|t| t == super::NOT_COMPARED);
    match of_both {
        Some(k) if r.not_calculated.iter().any(|t| t.starts_with(INSTEAD_OF)) => {
            NONE_COMPARED.clone_into(&mut r.not_calculated[k]);
            r.not_calculated.retain(|t| !t.starts_with(INSTEAD_OF));
        }
        _ => (r.not_calculated.iter_mut())
            .filter(|t| t.starts_with(INSTEAD_OF))
            .for_each(|t| NOT_COMPARED.clone_into(t)),
    }
}

impl Beams<'_> {
    /// How the bars are held where the beam meets its footings.
    fn ends(&self, r: &Results) -> Option<MethodResult> {
        if self.along() == 0 {
            return None;
        }
        let mut said = assumed(self.links.is_some(), "where the beam meets its footing");
        said.push(safe(
            "every state of the frame, at both ends of every beam, the twist's pull along the beam \
             in it; the worst counts",
        ));
        said.push(not_safe(
            "how the footing takes over from the bars, and whether they lie in its pad or its \
             chimney over all that length, is not looked at; safe once the joint is designed",
        ));
        said.push(in_pieces(self.laps(), longest(self.bars.iter().flatten())));
        let about = About {
            id: BEAM_ENDS,
            title: "Inside the concrete, beams: their bars held in the footings",
            source: SOURCE,
            assumptions: said,
        };
        let concrete = rectangle(self.half);
        self.run(r, about, |c, all| {
            let mut worst = None;
            for b in all {
                let Some(end) = b.meets else { continue };
                let run = self.run_of(b);
                let positions = b.feet.map(|k| self.of.input.loads.feet[k].position[run]);
                // (Out of the beam, as its bars run.)
                let sign = (positions[end] - positions[1 - end]).signum();
                let bars = &self.bars[run];
                let lengths: Vec<_> = (bars.iter())
                    .map(|x| {
                        beyond(
                            &x.bar.line,
                            run,
                            self.middle[run] + sign * self.long[run],
                            sign,
                        )
                    })
                    .map(|l| Some(l.unwrap_or([0.0; 2])))
                    .collect();
                let load = self.load(b);
                let shear = b.shear[0].abs() + b.shear[1].abs();
                let needed = Needed {
                    concrete: &concrete,
                    bars,
                    beyond: &lengths,
                    load,
                    sheared: sheared(load, shear, self.links.is_some()),
                };
                if let Err(why) = self.of.needs(&needed, &mut worst, b) {
                    return c.open = Some(why);
                }
            }
            let Some((h, b)) = worst else { return };
            h.into(
                c,
                &self.bars_of(b),
                "the bars end where the beam meets its footing: how far they go on into it (page \
                 Measures, *Into the footings*: `[frame.bars] into`) is not given",
            );
            if c.open.is_none() {
                c.values.extend(Beams::forces(b));
                c.values
                    .push(value("level shear force", "V_h", b.shear[1].abs(), "N"));
            }
            c.notes.push(format!("largest in {}", self.place(b)));
        })
    }

    /// What is said of the pieces its bars come in.
    fn laps(&self) -> Laps {
        self.of.input.foundation.laps(What::BeamBelow)
    }

    /// How the bars are held along their laps, wherever those are.
    fn lapped(&self, r: &Results) -> Option<MethodResult> {
        let laps = self.laps();
        let its = self.bars.each_ref().map(|b| along_laps(laps, b));
        if its.iter().all(Option::is_none) {
            return None;
        }
        let mut said = assumed_of_laps(laps, self.links.is_some());
        said.push(safe(
            "every state of the frame, where each beam is bent and sheared most and at both of its \
             ends, the twist's pull along the beam in it; the worst counts",
        ));
        let about = About {
            id: BEAM_LAPS,
            title: "Inside the concrete, beams: their bars along their laps",
            source: SOURCE,
            assumptions: said,
        };
        let concrete = rectangle(self.half);
        self.run(r, about, |c, all| {
            let mut worst = None;
            for b in all {
                let run = self.run_of(b);
                let Some(has) = &its[run] else { continue };
                let load = self.load(b);
                let shear = b.shear[0].abs() + b.shear[1].abs();
                let needed = Needed {
                    concrete: &concrete,
                    bars: &self.bars[run],
                    beyond: has,
                    load,
                    sheared: sheared(load, shear, self.links.is_some()),
                };
                if let Err(why) = self.of.needs(&needed, &mut worst, b) {
                    return c.open = Some(why);
                }
            }
            let Some((h, b)) = worst else { return };
            h.lapped(c, &self.bars_of(b));
            c.values.extend(Beams::forces(b));
            c.values
                .push(value("level shear force", "V_h", b.shear[1].abs(), "N"));
            c.notes.push(format!("largest in {}", self.place(b)));
        })
    }
}

impl<'a> Beams<'a> {
    /// The bars looked at as those of the beam `b`.
    fn bars_of(&self, b: &BeamBent) -> Vec<Cross<'a>> {
        let mut its = self.bars[self.run_of(b)].clone();
        its.iter_mut().for_each(|x| x.bar = self.its(b, x));
        its
    }

    /// The bar of the beam `b` that lies as `x` does in the beam looked at.
    fn its(&self, b: &BeamBent, x: &Cross<'a>) -> &'a ohl_foundation_model::inside::Bar {
        let [from, to] = b.feet.map(|k| self.of.input.loads.feet[k].position);
        let run = self.run_of(b);
        let beside = 1 - run;
        let middle = f64::midpoint(from[run], to[run]);
        let level = |q: [f64; 3]| q[2];
        let all = self.of.through(None, &[x.bar.what], (run, middle), |p| {
            [p[beside] - from[beside], level(p)]
        });
        // (The beam's own first, then the nearest beside its middle.)
        (all.iter())
            .filter(|c| c.at[0].abs() < self.half[0])
            .min_by(|p, q| {
                let off = |c: &Cross| (c.at[0] - x.at[0]).abs();
                off(p).total_cmp(&off(q))
            })
            .map_or(x.bar, |c| c.bar)
    }
}
