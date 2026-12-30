// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What chimney, pad, block and beams take**: axial force, shear and
//! bending moment in their sections under every load case, and the stresses
//! these make in the bars as they are drawn
//! ([`ohl_foundation_model::inside`]) and in the concrete.
//!
//! - a chimney or a block, with its uprights and links: `sections/upright.rs`;
//! - a pad, with what presses below and on it: `sections/pad.rs`;
//! - the beams of a frame: `sections/beams.rs`;
//! - how the bars of all of them are held at their ends and along their laps:
//!   `sections/ends.rs`.
//!
//! A section stays plane and its concrete takes no pull ([`crate::plane`]).
//! What presses on a pad comes from the ground's own results
//! ([`crate::result::OnBase`]), never from a second calculation. Like
//! [`crate::hold`]: forces and stresses, no resistance, no ratio; the first of
//! the values of a load case is the one it governs by.

mod beams;
mod ends;
mod pad;
mod upright;

pub(crate) use pad::along_lines;

use ohl_core::units::{Length, STANDARD_GRAVITY};
use ohl_foundation_model::bodies::{Body, Part, Shape};
use ohl_foundation_model::inside::{Bar, Inside, Profiles, What};
use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::plan::P;

use crate::column::feet_higher;
use crate::methods::{neutral, not_safe, not_safe_here, safe};
use crate::plane::{self, Load, Section};
use crate::result::{
    Assumption, CaseResult, Demand, FootResult, InsideResult, PartForces, Results, Value,
};
use crate::search::in_parallel;
use crate::uphill::Push;
use crate::{Input, slab, value};

/// The pull of a chimney's uprights.
pub const CHIMNEY: &str = "section-chimney";
/// How its concrete is pressed.
pub const CHIMNEY_PRESSED: &str = "section-chimney-pressed";
/// Its shear.
pub const CHIMNEY_SHEAR: &str = "section-chimney-shear";
/// How its bars are held in the pad.
pub const CHIMNEY_ENDS: &str = "section-chimney-ends";
/// How they are held beside the leg's stub or its anchor bolts.
pub const CHIMNEY_HEADS: &str = "section-chimney-heads";
/// How they are held beside starter bars.
pub const CHIMNEY_LAP: &str = "section-chimney-lap";
/// The pull of a block's uprights.
pub const BLOCK: &str = "section-block";
/// How its concrete is pressed.
pub const BLOCK_PRESSED: &str = "section-block-pressed";
/// Its shear.
pub const BLOCK_SHEAR: &str = "section-block-shear";
/// How its bars are held below and above its largest moment.
pub const BLOCK_ENDS: &str = "section-block-ends";
/// How they are held along their laps.
pub const BLOCK_LAPS: &str = "section-block-laps";
/// How its bars are held beside what holds the pole.
pub const BLOCK_HEADS: &str = "section-block-heads";
/// The pad's lower bars.
pub const PAD_BELOW: &str = "section-pad-below";
/// Its upper bars.
pub const PAD_ABOVE: &str = "section-pad-above";
/// How its lower bars are held beyond the chimney's face.
pub const PAD_BELOW_ENDS: &str = "section-pad-below-ends";
/// How its upper bars are.
pub const PAD_ABOVE_ENDS: &str = "section-pad-above-ends";
/// How its lower bars are held along their laps.
pub const PAD_BELOW_LAPS: &str = "section-pad-below-laps";
/// How its upper bars are.
pub const PAD_ABOVE_LAPS: &str = "section-pad-above-laps";
/// The shear in it beside the chimney.
pub const PAD_SHEAR: &str = "section-pad-shear";
/// The chimney pushed or pulled through it.
pub const PAD_AROUND: &str = "section-pad-around";
/// What the methods of a frame's beams start with.
pub const BEAM: &str = "section-beam";
/// How their bars are held in the footings.
pub const BEAM_ENDS: &str = "section-beam-ends";

/// How they are held along their laps.
pub const BEAM_LAPS: &str = "section-beam-laps";

/// What the titles of the methods here start with, for a list that says it
/// already.
pub const TITLE: &str = "Inside the concrete, ";

/// Said of the chimney's bars and of the pad they end in, in the same words:
/// once in a list.
const UPRIGHTS_END: &str = "uprights that end in the pad pull on the concrete round their ends, and \
     how that hands their pull on to the pad's own bars is not looked at; safe where they go down to \
     its lower bars and are bent there";

/// Said where the forces are given: what is left to show.
const NOT_COMPARED: &str = "NOT ON THE SAFE SIDE: the forces and stresses in the concrete and its \
     bars, and the bond the bars need at their ends, are given and compared with nothing, and \
     cracks and loads that come and go are not looked at: steel or concrete can fail; \
     safe once a design code's strengths and rules are held against them";
/// What it stands instead of.
const INSTEAD_OF: [&str; 2] = [
    "NOT ON THE SAFE SIDE: the strength of the pad, the chimney",
    "NOT ON THE SAFE SIDE: the strength of the pole in the ground, or of the block's",
];

/// Said of a wide beam where nothing is known of its bars, and where the
/// bending of its corners is given.
const ACROSS: &str = "NOT ON THE SAFE SIDE: how a beam wider than its chimney bends";
const PUNCHING: &str = "NOT ON THE SAFE SIDE: how the chimney punches through a wide beam is not \
     held against a strength; the shear at the chimney's face is given, also in sections that end at \
     the beams' free edges, and it can fail before the beam does; further out the force is further \
     beside a section's middle; safe once a design code's check of punching is done with it";

const PLANE: &str = "E. Mörsch, Der Eisenbetonbau (3rd edition, 1908): the section stays plane, \
                     the concrete takes no pull";
const TRUSS: &str = "W. Ritter, Die Bauweise Hennebique, Schweizerische Bauzeitung 33 (1899), and \
                     E. Mörsch, Der Eisenbetonbau (3rd edition, 1908): a truss with struts at 45°";

/// Adds to the results `r` of `input` what its chimneys, pads or block and
/// its beams take; nothing where no bars of theirs are given.
pub fn add(r: &mut Results, input: &Input, profiles: &Profiles) {
    let parts = input.foundation.inside_parts();
    if parts.cage.is_none() && parts.pad.is_none() && parts.beams.is_none() {
        return;
    }
    let feet: Vec<[f64; 3]> = input.loads.feet.iter().map(|f| f.position).collect();
    let higher = feet_higher(input.foundation, Some(input.ground), &feet);
    let bodies = input.foundation.bodies_higher(&feet, &higher, None);
    let inside = (input.foundation).inside_of(&feet, &bodies, profiles);
    let of = Of {
        input,
        bodies: &bodies,
        inside: &inside,
        ratio: Of::ratio(input),
        pushed: !r.from_uphill.is_empty(),
        on_a_slab: (input.foundation.slab.as_ref()).and_then(|_| r.from_uphill.first().cloned()),
    };
    // (The bars of beams that are the footing are those of its corners.)
    let corner = parts.beams.is_some() && input.foundation.by_its_beams();
    if parts.cage.is_some() || parts.pad.is_some() || corner {
        for (k, foot) in input.loads.feet.iter().enumerate() {
            // (A slab is one footing in the ground's results.)
            let found = (input.foundation.slab.is_none())
                .then(|| r.feet.get(k))
                .flatten();
            let mut methods = if parts.cage.is_some() || parts.pad.is_some() {
                upright::methods(&of, k, found, &r.measures)
            } else {
                Vec::new()
            };
            let on_a_slab = found.is_none();
            if let Some(found) = found {
                methods.extend(pad::methods(&of, k, found));
            }
            if methods.is_empty() {
                continue;
            }
            if !r.from_uphill.is_empty() {
                let said = from_uphill(on_a_slab);
                (methods.iter_mut()).for_each(|m| m.assumptions.push(said.clone()));
            }
            match r.inside.iter_mut().find(|i| i.foot == foot.id) {
                Some(i) => i.methods.append(&mut methods),
                None => r.inside.push(InsideResult {
                    foot: foot.id.clone(),
                    methods,
                }),
            }
        }
        r.not_calculated
            .retain(|t| !INSTEAD_OF.iter().any(|s| t.starts_with(s)));
        r.not_calculated.insert(0, NOT_COMPARED.to_owned());
        for t in &mut r.not_calculated {
            if corner && t.starts_with(ACROSS) {
                PUNCHING.clone_into(t);
            }
        }
    }
    if let (Some(slab), true) = (&input.foundation.slab, parts.pad.is_some()) {
        let sides = [slab.width.si(), slab.length.si()];
        of.slab_bars(r, sides);
    }
    if parts.beams.is_some() {
        beams::add(&of, r);
        if !r.from_uphill.is_empty() {
            for m in r.frame.iter_mut().filter(|m| m.id.starts_with(BEAM)) {
                m.assumptions
                    .extend([from_uphill(false), safe(PUSH_ON_BEAMS)]);
            }
        }
    }
}

/// How a slab's chimneys have the push of the ground uphill in them.
const PUSH_ON_A_SLAB: &str = "what the ground uphill pushes above the slab leans on its chimneys, \
    half of it on each: twice what there is, as nothing says how they share it; not in the \
    demand, which is the structure's alone; with it and without it, the worst counts";
/// How the beams between footings have it.
const PUSH_ON_BEAMS: &str = "the ground uphill pushes the beams too: half of that is on either \
    footing, and what it does to a beam between them is added as a bound, never less than there \
    can be: its level moment as if both ends turned freely, and that of the beams across it; each \
    part the way that makes it larger";

/// Said on a slope that pushes the foundation.
fn from_uphill(on_a_slab: bool) -> Assumption {
    if on_a_slab {
        safe(PUSH_ON_A_SLAB)
    } else {
        safe(
            "the push of the ground uphill is in it, though not in the demand, which is the \
             structure's alone: every state with it and without it, the worst counts",
        )
    }
}

struct Of<'a> {
    input: &'a Input<'a>,
    bodies: &'a [Body],
    inside: &'a Inside,
    /// The steel's modulus over the concrete's (none: one is not given).
    ratio: Option<f64>,
    /// The ground uphill pushes the foundation.
    pushed: bool,
    /// That push on a slab, whose chimneys share it.
    on_a_slab: Option<Push>,
}

/// Said where a modulus is missing.
pub(crate) const NO_MODULI: &str = "no stresses: they need the modulus of elasticity of the steel (page \
                         Measures, *Steel*: `[steel] elasticity`) and of the concrete (page \
                         Measures, *Concrete*: `[concrete] elasticity`)";

/// A bar where it goes through a section.
#[derive(Clone, Copy)]
struct Cross<'a> {
    bar: &'a Bar,
    at: P,
}

impl Cross<'_> {
    fn area(&self) -> f64 {
        std::f64::consts::FRAC_PI_4 * self.bar.diameter.powi(2)
    }
}

impl<'a> Of<'a> {
    fn ratio(input: &Input) -> Option<f64> {
        let f = input.foundation;
        let steel = f.steel.as_ref()?.elasticity?.si();
        Some(steel / f.concrete.as_ref()?.elasticity?.si())
    }

    /// The slab's bars under what it bends with; `sides`: across the line and
    /// along it, m.
    fn slab_bars(&self, r: &mut Results, sides: [f64; 2]) {
        let Some(m) = (r.frame.iter_mut()).find(|m| m.id == slab::ID && m.missing.is_empty())
        else {
            return;
        };
        let Some(Shape::Box { min, max }) =
            (self.bodies.iter().find(|b| b.part == Part::Slab)).map(|b| &b.shape)
        else {
            return;
        };
        // (Across the line they lie side by side along it.)
        let mats = [
            (What::BelowAcross, 1),
            (What::BelowAlong, 0),
            (What::AboveAcross, 1),
            (What::AboveAlong, 0),
        ]
        .map(|(what, beside)| {
            let all: Vec<_> = self.inside.bars.iter().filter(|b| b.what == what).collect();
            let first = all.first()?;
            // (Bent ends go up or down from the straight part, which is the
            // farthest from the face that is pressed.)
            let lower = matches!(what, What::BelowAcross | What::BelowAlong);
            let z = first.line.iter().map(|p| p[2]);
            let deep = match lower {
                true => max[2] - z.fold(f64::INFINITY, f64::min),
                false => z.fold(f64::NEG_INFINITY, f64::max) - min[2],
            };
            let one = std::f64::consts::FRAC_PI_4 * first.diameter.powi(2);
            #[allow(clippy::cast_precision_loss)]
            let area = one * all.len() as f64 / sides[beside];
            Some(slab::Mat { area, deep })
        });
        if mats.iter().all(Option::is_none) {
            return;
        }
        slab::with_bars(m, mats, self.ratio);
        let both = [NOT_COMPARED, slab::NOT_COMPARED];
        (r.not_calculated).retain(|t| !both.contains(&t.as_str()));
        (r.not_calculated).insert(0, slab::BARS_NOT_COMPARED.to_owned());
    }

    fn body(&self, foot: usize, parts: &[Part]) -> Option<&'a Body> {
        (self.bodies.iter()).find(|b| b.foot == Some(foot) && parts.contains(&b.part))
    }

    /// The bars `what` of a foot (none: of a beam) through the plane where
    /// the coordinate `axis` is `v`, `to` making the point there one of the
    /// section.
    fn through(
        &self,
        foot: Option<usize>,
        what: &[What],
        (axis, v): (usize, f64),
        to: impl Fn([f64; 3]) -> P,
    ) -> Vec<Cross<'a>> {
        (self.inside.bars.iter())
            .filter(|b| b.foot == foot && what.contains(&b.what))
            .filter_map(|bar| {
                bar.line.windows(2).find_map(|w| {
                    let (a, b) = (w[0][axis] - v, w[1][axis] - v);
                    (a * b <= 0.0 && a != b).then(|| {
                        let t = a / (a - b);
                        let p = [0, 1, 2].map(|i| w[0][i] + t * (w[1][i] - w[0][i]));
                        Cross { bar, at: to(p) }
                    })
                })
            })
            .collect()
    }

    /// Whether a beam leaves `foot` along `axis` to the side `sign`.
    fn goes_on(&self, foot: usize, axis: usize, sign: f64) -> bool {
        let feet = &self.input.loads.feet;
        let at = feet[foot].position;
        let ties = self.input.foundation.frame.as_ref().map(|f| f.tied());
        ties.is_some_and(|t| t.has(axis == 1))
            && (feet.iter()).any(|f| {
                let beside = (f.position[1 - axis] - at[1 - axis]).abs() < 0.01;
                beside && sign * (f.position[axis] - at[axis]) > 0.01
            })
    }

    /// The pull along a beam of `half` the width and `high` by its twist, per
    /// metre: the way round within its links over twice the area there.
    fn round(&self, half: [f64; 2], high: f64) -> f64 {
        let given = self.input.foundation.inside_parts().beams;
        let links = given.and_then(|b| si(b.links.as_ref()?.diameter));
        let cover = given.and_then(|b| si(b.cover)).unwrap_or(0.0);
        let inset = cover + links.unwrap_or(0.0) / 2.0;
        let (a, b) = (half[0].min(half[1]) - inset, high / 2.0 - inset);
        if a > 0.0 && b > 0.0 {
            4.0 * (a + b) / (8.0 * a * b)
        } else {
            0.0
        }
    }

    /// The weight of a cubic metre of its concrete, N/m³.
    fn heavy(&self) -> f64 {
        let concrete = self.input.foundation.concrete.as_ref();
        (concrete.and_then(|c| c.density)).map_or(0.0, |d| d.si() * STANDARD_GRAVITY)
    }

    /// Every load case by `f`, the demand that of the leg on `foot`.
    fn cases(
        &self,
        foot: usize,
        mut f: impl FnMut(&mut CaseResult, usize, &FootLoad),
    ) -> Vec<CaseResult> {
        (0..self.input.loads.cases.len())
            .map(|k| {
                let (mut out, load) = self.case(foot, k);
                f(&mut out, k, load);
                out
            })
            .collect()
    }

    /// The same shared out over the computer's cores.
    fn cases_at_once(
        &self,
        foot: usize,
        f: impl Fn(&mut CaseResult, usize) + Sync,
    ) -> Vec<CaseResult> {
        let numbers: Vec<usize> = (0..self.input.loads.cases.len()).collect();
        in_parallel(&numbers, |&k| {
            let mut out = self.case(foot, k).0;
            f(&mut out, k);
            out
        })
    }

    /// The load case `k` before anything is found, and the load on `foot`.
    fn case(&self, foot: usize, k: usize) -> (CaseResult, &FootLoad) {
        let c = &self.input.loads.cases[k];
        let load = &c.feet[foot];
        let [x, y] = load.moment_at(0.0);
        let demand = Demand {
            horizontal: load.horizontal(),
            moment: x.hypot(y),
            vertical: -load.force[2],
        };
        (CaseResult::new(k, c, demand), load)
    }

    /// The stresses of a section with `bars` under `load`.
    fn stresses(&self, concrete: &[P], bars: &[Cross], load: Load) -> Stress {
        if bars.is_empty() {
            return plane::uncracked(concrete, load)
                .map_or(Stress::None, |[most, pull]| Stress::Whole { most, pull });
        }
        let Some(ratio) = self.ratio else {
            return Stress::None;
        };
        let all: Vec<plane::Bar> = (bars.iter())
            .map(|b| plane::Bar {
                at: b.at,
                area: b.area(),
            })
            .collect();
        let of = Section {
            concrete,
            bars: &all,
            ratio,
            steel_pushes: true,
        };
        of.under(load).map_or(Stress::Not, Stress::Cracked)
    }

    /// What is said of the stresses, whatever they are in.
    fn shared(&self, bars: bool) -> Vec<Assumption> {
        if !bars {
            return vec![not_safe_here(
                "no bars are given here: the concrete's pull is that of concrete without a crack, \
                 and it can crack at once; safe with bars, or once a design code allows that pull",
            )];
        }
        let mut out = vec![
            safe("the concrete takes no pull; the bars take a push too, with the concrete"),
            neutral(
                "both stay elastic, the steel stiffer by the ratio of the moduli given; steel that \
                 yields or concrete that is crushed shares it out otherwise",
            ),
            not_safe(
                "concrete under a load that stays gives way more than its modulus says: the bars \
                 take a little more then; safe with a modulus of the concrete that has this in it",
            ),
        ];
        if self.ratio.is_none() {
            out.push(not_safe_here(&format!(
                "{NO_MODULI}; the forces are given; safe once both are"
            )));
        }
        out
    }
}

/// The stresses found.
enum Stress {
    /// No modulus is given.
    None,
    /// Nothing holds it.
    Not,
    /// No bars: the largest pressure and pull of whole concrete, Pa.
    Whole { most: f64, pull: f64 },
    /// With bars.
    Cracked(plane::Stresses),
}

impl Stress {
    /// The largest pull: of a bar, or of concrete without bars, Pa.
    fn pull(&self) -> f64 {
        match self {
            Self::Whole { pull, .. } => *pull,
            Self::Cracked(s) => s.steel.iter().copied().fold(0.0, f64::max),
            Self::None | Self::Not => 0.0,
        }
    }

    /// The largest pressure on the concrete, Pa.
    fn most(&self) -> f64 {
        match self {
            Self::Whole { most, .. } => *most,
            Self::Cracked(s) => s.most,
            Self::None | Self::Not => 0.0,
        }
    }

    /// The value of [`Self::pull`]; none: there are no stresses.
    fn pull_value(&self, bar: &str) -> Option<Value> {
        match self {
            Self::Whole { pull, .. } => {
                let what = "largest pull of the concrete, without bars";
                Some(value(what, "σ_ct", *pull, "Pa"))
            }
            Self::Cracked(_) => Some(value(
                &format!("largest pull of {bar}"),
                "σ_s",
                self.pull(),
                "Pa",
            )),
            Self::None | Self::Not => None,
        }
    }

    /// The value of [`Self::most`].
    fn most_value(&self) -> Option<Value> {
        let what = "largest pressure on the concrete";
        (!matches!(self, Self::None | Self::Not)).then(|| value(what, "σ_c", self.most(), "Pa"))
    }

    /// What each of `bars` takes, N.
    fn parts(&self, bars: &[Cross]) -> Vec<PartForces> {
        let Self::Cracked(s) = self else {
            return Vec::new();
        };
        (bars.iter().zip(&s.steel))
            .map(|(b, s)| PartForces {
                what: b.bar.what,
                number: b.bar.nr,
                pull: s * b.area(),
                shear: 0.0,
                pressure: None,
                governs: false,
            })
            .collect()
    }
}

/// Said where a section with bars finds no equilibrium.
const NOT_HELD: &str = "no equilibrium found: the bars given cannot hold this moment and pull";

/// Four sides `half` away from the middle.
fn rectangle(half: P) -> Vec<P> {
    let [x, y] = half;
    vec![[-x, -y], [x, -y], [x, y], [-x, y]]
}

fn si(v: Option<Length>) -> Option<f64> {
    v.map(|v| v.si())
}
