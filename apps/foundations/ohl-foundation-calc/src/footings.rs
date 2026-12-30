// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Separate footings, a pad with a chimney under each leg of a structure:
//! each method put to work on one of them, and on all together. Every
//! load case is taken whole, all its feet from one solve.

use ohl_foundation_model::foundation::Contact;
use ohl_foundation_model::loads::{FootLoad, SupportLoads};
use ohl_foundation_model::origin::Missing;

use crate::bearing::{Ground, effective};
use crate::downhill;
use crate::group::Base;
use crate::methods::{self, Method, SHORT_LOADS, cases, neutral, not_safe, not_safe_here, safe};
use crate::movement;
use crate::piled::{self, Piled};
use crate::result::{Assumption, CaseResult, Demand, Kind, MethodResult, OnBase, Value};
use crate::site::{Beside, Site, Under};
use crate::uplift::{self, Part};
use crate::{Input, root, value};

/// The methods of one footing.
pub fn all(site: &Site, input: &Input) -> Vec<MethodResult> {
    if !site.piles().is_empty() {
        let mut out = piled::all(site, input);
        out.extend([
            bearing(site, input),
            sliding(site, input),
            movement::of_footing(site, input),
        ]);
        return out;
    }
    vec![
        pulled_up(site, input),
        bearing(site, input),
        sliding(site, input),
        tipping(site, input),
        movement::of_footing(site, input),
    ]
}

/// What holds a footing down, N: its concrete, less the water it displaces;
/// the ground on its pad; the friction on the sides of the block lifted,
/// with the earth pressure at rest and with the active one.
pub(crate) struct Held {
    concrete: f64,
    ground: f64,
    /// What hangs on it of a frame's beams.
    beams: f64,
    friction: f64,
    friction_active: f64,
    /// Where the ground falls away: the friction were it level, at rest, and
    /// the least as soon as it is not.
    on_level: Option<[f64; 2]>,
    /// Layers without a friction angle: none counted there.
    without: Vec<String>,
}

impl Held {
    pub(crate) fn weight(&self) -> f64 {
        self.concrete + self.ground + self.beams
    }

    pub(crate) fn uplift(&self) -> f64 {
        self.weight() + self.friction
    }

    pub(crate) fn values(&self) -> Vec<Value> {
        let mut out = vec![
            value(
                "weight of the concrete, less the water it displaces",
                "W_c",
                self.concrete,
                "N",
            ),
            value("weight of the ground on the pad", "W_g", self.ground, "N"),
        ];
        if self.beams > 0.0 {
            let what = "weight of the frame's beams that hangs on it, the ground on them with it";
            out.push(value(what, "W_b", self.beams, "N"));
        }
        out
    }

    pub(crate) fn of(site: &Site) -> Result<Self, Missing> {
        let perimeter = 2.0 * (site.plan[0] + site.plan[1]) - site.tied;
        let rest = site.friction_beside(uplift::at_rest)?;
        let active = site.friction_beside(uplift::active)?;
        let [rest, active] = [rest, active].map(|p| uplift::side_friction(perimeter, &p));
        // (Where the ground falls away the least it presses with.)
        let falling = |slope: f64| Ok(rest.min(perimeter * site.friction_falling(slope)?));
        let falls = site.falls_beside().map(|f| f.angle);
        let least = falls.map(falling).transpose()?;
        Ok(Self {
            concrete: site.own_weight()?,
            ground: site.ground_on_pad()?,
            beams: site.hangs,
            friction: least.unwrap_or(rest),
            friction_active: least.unwrap_or(rest).min(active),
            on_level: match least {
                Some(least) => Some([rest, falling(0.0)?.max(least)]),
                None => None,
            },
            without: site.without_friction(),
        })
    }
}

/// Differences between two states that only the arithmetic makes.
pub(crate) const SAME: f64 = 1.0001;

/// Said where the footing with its full weight is the worse one.
pub(crate) const LOW_WATER: &str = "the worse of two: the groundwater down at the underside, the \
                                    footing with its full weight";

/// Which of two answers for the same load counts: a load above the
/// resistance before one without an answer, that before one that is held.
pub(crate) fn rank(c: &CaseResult) -> (u8, f64) {
    match c.severity() {
        s if s > 1.0 => (2, s),
        _ if c.open.is_some() => (1, 0.0),
        s => (0, s),
    }
}

/// Fills `r` for each state of the groundwater ([`Site::waters`]) and keeps
/// the worse: a load above the resistance, else one without an answer, else
/// the larger ratio.
pub(crate) fn worse<S>(states: &[S], r: &mut CaseResult, f: impl Fn(&S, &mut CaseResult)) {
    let mut without: Option<f64> = None;
    let mut out: Option<CaseResult> = None;
    // (What bends the pad is not always the state that counts here.)
    let mut base = Vec::new();
    for (k, s) in states.iter().enumerate() {
        let mut c = r.clone();
        f(s, &mut c);
        base.append(&mut c.base);
        without = [without, c.ratio_without_beside]
            .into_iter()
            .flatten()
            .reduce(f64::max);
        let more = out.as_ref().is_none_or(|o| {
            let ((a, was), (b, is)) = (rank(o), rank(&c));
            b > a || (b == a && is > was * SAME)
        });
        if more {
            if k > 0 {
                c.notes.push(LOW_WATER.into());
            }
            out = Some(c);
        }
    }
    if let Some(mut c) = out {
        c.ratio_without_beside = c.ratio_without_beside.and(without);
        c.base = base;
        *r = c;
    }
}

/// The loads at the middle of a footing's underside.
pub(crate) struct AtBase {
    /// The push down, N, the weights with it (a pull: below 0).
    pub down: f64,
    /// Horizontal, right of the line and along it, N.
    pub push: [f64; 2],
    /// The moment that tips it right of the line and along it, N·m.
    pub moment: [f64; 2],
}

impl AtBase {
    pub(crate) fn new(site: &Site, load: &FootLoad, weight: f64) -> Self {
        let m = site.moment_at(load, site.depth);
        Self {
            down: load.compression() - load.uplift() + weight,
            push: [load.force[0], load.force[1]],
            moment: [m[1], -m[0]],
        }
    }

    /// The loads `k` times as large, the push down as it is, with what the
    /// ground `beside` holds of them: never more than pushes against it.
    fn times(&self, k: f64, beside: Option<&Beside>) -> Self {
        let push = self.push.map(|v| k * v);
        let along = push[0].hypot(push[1]);
        let held = beside.map_or(0.0, |b| (HALF * b.whole).min(along));
        let (share, arm) = if held > 0.0 {
            (held / along, beside.map_or(0.0, |b| b.arm))
        } else {
            (0.0, 0.0)
        };
        Self {
            down: self.down,
            push: push.map(|v| v * (1.0 - share)),
            moment: [0, 1].map(|i| k * self.moment[i] - push[i] * share * arm),
        }
    }

    /// How far off the middle the push down acts, m.
    pub(crate) fn off(&self) -> [f64; 2] {
        self.moment.map(|m| m / self.down)
    }
}

/// What presses on the ground under a pad.
enum Pressing {
    /// The load and these weights, N.
    All(f64),
    /// The share the piles leave it.
    Share(Box<Piled>),
}

impl Pressing {
    fn of(site: &Site, held: &Held) -> Result<Self, Missing> {
        if site.piles().is_empty() {
            return Ok(Self::All(held.weight()));
        }
        let p = Piled::new(site, held)?;
        p.bed()?;
        Ok(Self::Share(Box::new(p)))
    }

    /// The loads on the ground under the pad, which `base` holds sideways or
    /// not; the error says why there is no answer.
    fn at_base(&self, site: &Site, load: &FootLoad, base: Base) -> Result<AtBase, String> {
        match self {
            Self::All(weight) => Ok(AtBase::new(site, load, *weight)),
            Self::Share(p) => {
                let s = (p.shares(site, load, base)).map_err(|why| piled::not_held(&why))?;
                Ok(AtBase {
                    down: s.pad,
                    push: s.left,
                    moment: s.pad_off.map(|off| off * s.pad),
                })
            }
        }
    }

    /// The same for the pressure on `ground`: with piles the worse of a base
    /// that slides and of one that holds, as far as its friction does.
    fn pressing(&self, site: &Site, load: &FootLoad, ground: &Carries) -> Result<AtBase, String> {
        let slides = self.at_base(site, load, Base::Slides)?;
        let Self::Share(_) = self else {
            return Ok(slides);
        };
        let share = |b: &AtBase| {
            if b.down > 0.0 {
                b.down / ground.most(site.plan, b)
            } else {
                0.0
            }
        };
        Ok(self
            .at_base(site, load, Base::Holds)
            .ok()
            .filter(|h| h.down > 0.0)
            .filter(|h| h.push[0].hypot(h.push[1]) <= ground.along(site.plan, h))
            .filter(|h| share(h) > share(&slides))
            .unwrap_or(slides))
    }
}

/// What the ground under a footing carries: the drained and the undrained
/// strength, each where it is given.
pub(crate) struct Carries {
    drained: Option<Ground>,
    undrained: Option<Ground>,
}

/// Whether the ground under a pad takes the horizontal force of `load` with
/// this share of its friction (its strength not given: taken as if, the methods that need it
/// say so).
pub(crate) fn holds_sideways(site: &Site, load: &FootLoad, share: f64) -> Result<bool, Missing> {
    let b = AtBase::new(site, load, Held::of(site)?.weight());
    let along = b.push[0].hypot(b.push[1]);
    Ok(along == 0.0
        || Carries::of(site).map_or(true, |(ground, _)| {
            b.down > 0.0 && share * ground.along(site.plan, &b) >= along
        }))
}

/// The pressure the ground carries under a strip of `sides` pressed evenly,
/// Pa, and the values taken for it.
pub(crate) fn strip(u: Under, sides: [f64; 2]) -> Result<(f64, Vec<Value>), Missing> {
    let (ground, u) = Carries::under(u)?;
    let even = AtBase {
        down: 1.0,
        push: [0.0; 2],
        moment: [0.0; 2],
    };
    let most = ground.most(sides, &even) / (sides[0] * sides[1]);
    Ok((most, ground.values(&u)))
}

impl Carries {
    pub(crate) fn of(site: &Site) -> Result<(Self, Under), Missing> {
        Self::under(site.under_base()?)
    }

    fn under(u: Under) -> Result<(Self, Under), Missing> {
        let [drained, undrained] = u.strengths()?;
        let out = Self { drained, undrained };
        if out.drained.is_none() && out.undrained.is_none() {
            return Err(Missing {
                what: "friction angle or undrained shear strength in every layer".into(),
                of: "the ground under the base".into(),
            });
        }
        Ok((out, u))
    }

    /// The vertical load carried, N, the lower of the two.
    pub(crate) fn most(&self, sides: [f64; 2], b: &AtBase) -> f64 {
        (self.drained.iter())
            .chain(&self.undrained)
            .map(|g| g.carries_pushed(sides, b.off(), b.push, b.down))
            .fold(f64::INFINITY, f64::min)
    }

    /// The horizontal force the underside carries, N, the lower of the two:
    /// N tan φ', and the undrained strength over the effective area
    /// (equation 7-39).
    pub(crate) fn along(&self, sides: [f64; 2], b: &AtBase) -> f64 {
        let area = effective(sides, b.off()).iter().product();
        (self.drained.iter())
            .chain(&self.undrained)
            .map(|g| g.carries_along(b.down, area))
            .fold(f64::INFINITY, f64::min)
    }

    fn values(&self, u: &Under) -> Vec<Value> {
        let mut out = vec![
            value(
                "lowest effective weight per volume below the base",
                "γ'",
                u.weight,
                "N/m³",
            ),
            value("effective stress beside the base", "q", u.stress, "Pa"),
        ];
        if let Some(g) = self.drained {
            let [nc, nq, ng] = g.factors();
            out.extend([
                value("lowest friction angle", "φ'", g.friction_angle, "rad"),
                value("lowest cohesion", "c'", g.cohesion, "Pa"),
                value("bearing capacity factor", "N_c", nc, ""),
                value("bearing capacity factor", "N_q", nq, ""),
                value("bearing capacity factor", "N_γ", ng, ""),
            ]);
            if g.slope > 0.0 {
                let [fc, fq, ng] = downhill::under_a_base(g.slope, g.friction_angle, [nc, nq, ng]);
                out.extend([
                    value("slope beside the base", "ω", g.slope, "rad"),
                    value("left of N_c on the slope", "ζ_c", fc, ""),
                    value("left of N_q on the slope", "ζ_q", fq, ""),
                    value("bearing capacity factor on the slope", "N_γω", ng, ""),
                ]);
            }
        }
        if let Some(g) = self.undrained {
            out.push(value(
                "lowest undrained shear strength",
                "c_u",
                g.cohesion,
                "Pa",
            ));
        }
        out
    }
}

/// A footing with one state of the groundwater.
struct State<'s, 'a> {
    site: &'s Site<'a>,
    held: Held,
    ground: Carries,
    under: Under,
    pressing: Pressing,
    beside: Result<Beside, String>,
    /// The weight of the pad and of the ground on it, Pa.
    over: f64,
}

impl<'s, 'a> State<'s, 'a> {
    /// The water at its highest, and down at the underside.
    fn of(site: &'s Site<'a>) -> Result<Vec<Self>, Missing> {
        site.waters()
            .map(|site| {
                let held = Held::of(site)?;
                let (ground, under) = Carries::of(site)?;
                Ok(Self {
                    pressing: Pressing::of(site, &held)?,
                    beside: site.beside_pad(),
                    over: site.over_the_pad()?,
                    site,
                    held,
                    ground,
                    under,
                })
            })
            .collect()
    }

    fn inputs(states: &[Self]) -> Vec<Value> {
        let mut out = Vec::new();
        if let Some(s) = states.first() {
            out.extend(size(s.site));
            out.extend(s.held.values());
            out.extend(s.ground.values(&s.under));
        }
        for s in states.iter().skip(1) {
            out.push(full_weight(&s.held));
            out.push(value(
                "effective stress beside the base with the water so",
                "",
                s.under.stress,
                "Pa",
            ));
        }
        out
    }
}

/// The weight of a footing with the water down at its underside.
pub(crate) fn full_weight(held: &Held) -> Value {
    value(
        "weight of the footing and of the ground on its pad, the water down at the underside",
        "",
        held.weight(),
        "N",
    )
}

fn size(site: &Site) -> [Value; 3] {
    [
        value("pad across the line", "", site.plan[0], "m"),
        value("pad along the line", "", site.plan[1], "m"),
        value("depth of the underside counted on", "D", site.depth, "m"),
    ]
}

/// The share of the passive force that counts beside the resistance of the
/// base (Geotechnical Engineering Circular 6, section 8.5).
const HALF: f64 = 0.5;

/// The movement half the passive pressure needs, over the height of the
/// ground that pushes back: "as little as" the first (EM 1110-2-2100,
/// 5-3 b), about the second in the dense sand of its figure 5-2.
const NEEDS: [f64; 2] = [0.005, 0.01];

/// What sliding and tipping take of the ground beside a footing.
fn beside(ground: &Result<Beside, String>) -> Vec<Assumption> {
    let b = match ground {
        Ok(b) => b,
        Err(why) => {
            return vec![safe(&format!(
                "what the ground beside the footing takes is not counted: {why}"
            ))];
        }
    };
    let [least, more] = NEEDS.map(|n| n * b.height * 1e3);
    vec![
        neutral(
            "half of Rankine's passive force on the pad's smaller side is counted beside the base, \
             as the source has it, because the ground beside needs far more movement than the \
             base; the result without it stands beside",
        ),
        not_safe_here(&format!(
            "that half needs the footing to move: by {least:.0} mm at the least and about \
             {more:.0} mm in dense sand, read off the source's figure; a structure that does not \
             bear it is not held so; safe by the result without the ground beside, or once the \
             structure is calculated with that movement"
        )),
        not_safe_here(&format!(
            "the ground beside has to stay: it is counted from {:.2} m below the surface down, and \
             dug away or washed out deeper than that it holds nothing; safe once the depth it may \
             be dug away to is as deep as that can happen (page Ground layers, *May be dug away \
             down to*: `dug_away_to`), or by the result without it",
            b.gone
        )),
        safe(
            "the ground above that depth, the chimney's side, the friction on the pad's sides and \
             the pad's larger side do not count",
        ),
        safe(
            "a leg that pulls gets nothing from the ground beside: no source read has a method \
             for a pad that is lifted at the same time",
        ),
    ]
}

/// The values the ground beside a footing adds to a case.
fn beside_values(b: &Beside) -> [Value; 3] {
    [
        value(
            "half the passive force of the ground beside, counted",
            "E_p/2",
            HALF * b.whole,
            "N",
        ),
        value("above the underside", "z_E", b.arm, "m"),
        value(
            "movement it needs at the least",
            "",
            NEEDS[0] * b.height,
            "m",
        ),
    ]
}

/// Said where a leg pulls and the base still takes a part.
pub const PULLS: &str = "the leg pulls, and only what its weights leave of that presses on the \
     base: the ratio says what the base alone takes of the horizontal force and the moment, not \
     that the structure fails. Whether the footing is held against the pull is said by \"Pulled \
     up\" and \"The structure as a whole\"; what the base does not take has to go into the ground \
     beside, which is not calculated for a leg that pulls";

/// Said where the ratio of a leg that pulls is above 1.
pub const HARDLY: &str = "a ratio above 1 because the leg's pull leaves too little to press on the \
     base: it says what the base alone takes of the horizontal force and the moment, not that the \
     structure fails. On the safe side: the ground at the footing's sides counts nothing here, \
     though \"Pulled up\" counts its friction. A lighter footing is no way out: then nothing \
     presses, there is no answer, and the same force and moment are left. What helps: a wider, \
     deeper or heavier footing, or what the ground beside takes, shown by hand or by a test";

/// What is said of the ratio of `r` where the leg pulls.
fn of_a_pull(r: &CaseResult) -> String {
    match r.ratio {
        Some(ratio) if ratio > 1.0 => HARDLY.into(),
        _ => PULLS.into(),
    }
}

/// Said where a leg pulls and the base takes nothing of it.
fn nothing_presses(why: &str) -> String {
    format!(
        "NOT ON THE SAFE SIDE: {why}, so the base says nothing about the horizontal force and the \
         moment. It does not mean that the structure fails: whether the footing is held is said by \
         \"Pulled up\" and \"The structure as a whole\": those count here. The ground beside then \
         has to take the whole horizontal force and moment, and that is not calculated, no source \
         read has a method for it; safe once it is shown another way, or with a footing heavy \
         enough to press"
    )
}

/// Said where a pad on piles does not press and a horizontal force is left.
const PILES_ONLY: &str =
    "the pad does not press on the ground: the piles hold the horizontal force";

/// Said where a footing leaves its base.
const PULLED_OFF: &str = "the leg pulls the footing off its base, nothing presses there";

/// Said where a pulled footing's load leaves the pad.
const PULLED_ASIDE: &str = "the leg pulls, and what little presses lies outside the pad";

/// Said where it pulls and the horizontal force is too large for what presses.
const PULLED_SLANTING: &str =
    "the leg pulls, and beside what little presses the horizontal force is too large";

/// Said where the ground carries nothing of a load only as it slants so much.
fn too_slanting(site: &Site, b: &AtBase) -> String {
    let (down, along) = (b.down / 1e3, b.push[0].hypot(b.push[1]) / 1e3);
    let slants = "a load that slants this much the ground does not carry, however small it is";
    if site.piles().is_empty() {
        return format!(
            "only {down:.1} kN press on the ground, and the horizontal force on it is {along:.1} \
             kN: {slants}. A footing set deeper or a larger one presses with more weight"
        );
    }
    format!(
        "the pad presses on the ground with {down:.1} kN only, and the whole horizontal force the \
         piles do not take along their axes, {along:.1} kN, is put on it (safe side): {slants}. \
         What the piles hold of that force by bending is under \"Piles: axial force and bending \
         together\". What helps here: raked piles, which take it along their axes, or a pad set \
         deeper or a larger one, which presses with more weight"
    )
}

/// How the groundwater is taken by what presses.
pub(crate) fn waters() -> Assumption {
    safe(
        "calculated with the groundwater at its highest and with it down at the underside, where \
         the footing presses with its full weight; the worse counts, and is said where it is the \
         second",
    )
}

/// Taken by every method of a footing pressed on the ground.
fn pressed(site: &Site) -> Vec<Assumption> {
    let mut out = if site.piles().is_empty() {
        vec![neutral(
            "the weight of the footing and of the ground on its pad press with the load",
        )]
    } else {
        let mut out = piled::shared(site, None);
        out.extend([
            piled::sideways(),
            neutral("only the pad's share presses on the ground"),
            safe(
                "the horizontal force the piles do not take along their axes is all on the base: \
                 what they take by bending is not counted",
            ),
        ]);
        out
    };
    out.push(waters());
    out.extend(methods::under_on_a_slope(site));
    if site.under_base().is_ok_and(|u| u.undrained.is_none()) {
        out.push(neutral(
            "drained strengths only: no undrained strength is given for every layer under the base",
        ));
    } else {
        out.push(not_safe(SHORT_LOADS));
    }
    out
}

pub(crate) fn pulled_up(site: &Site, input: &Input) -> MethodResult {
    let mut assumptions = vec![
        safe("cohesion on the sides and tension under the base are not counted"),
        safe(
            "at each depth the lower friction of the ground and of the fill counts, where the \
             fill's own values are given",
        ),
        not_safe(
            "a horizontal force and a moment acting with the pull are not in it: they press the \
             footing to one side and take a part of what holds it; safe once sliding and tipping \
             hold too, and with a factor",
        ),
        not_safe(
            "the pull is what is left after the structure's own weight in the load case: a factor \
             on what is left looks larger than one with that weight counted as resistance; safe \
             with load cases in which the weight has the factor a norm asks for where it helps",
        ),
        not_safe(
            "rain and repeated loads lower the resistance (a measured pad held a quarter less \
             after rain); safe with the water at its highest level and a factor",
        ),
    ];
    if site.falls_beside().is_none() {
        assumptions.insert(
            0,
            safe(
                "the earth pressure on the sides is the one at rest, 1 − sin φ'; the pads and \
                 grillages measured held 1.3 to 1.7 times what the method gives",
            ),
        );
    }
    if site.falls_beside().is_none() && site.filled() != Some(Contact::CastAgainstGround) {
        assumptions.push(not_safe_here(
            "a wide pit filled loosely presses on the block lifted with the active pressure only, \
             which is less; the resistance with it is given beside; safe with a fill tamped in \
             layers, or by that lower value",
        ));
    }
    if let Some(f) = site.falls_beside() {
        assumptions.push(safe(&format!(
            "on the slope of {:.1}° the sides rub with the least the ground beside can press with, \
             the wedge that slides down towards the side, held up by it (Coulomb's active \
             pressure where the surface falls away), on every side as deep as at the lowest corner; \
             nothing in a layer that falls as steeply as its friction angle. Our own derivation, no \
             source read measures a footing pulled out of a slope in sand",
            f.angle.to_degrees()
        )));
        assumptions.push(neutral(
            "the footing and the ground straight above its pad weigh on a slope what they do on \
             level ground: what is missing downhill is there uphill",
        ));
    }
    if site.tied > 0.0 {
        assumptions.push(safe(
            "no friction on the pad's sides over the width of the frame's beams, at any depth, and \
             none on the beams",
        ));
    }
    Method {
        id: "uplift",
        title: "Pulled up: weight and friction on upright sides",
        source: "F. H. Kulhawy et al. 1983 in EPRI EL-2870, section 9, equations 9-1, 9-7 and \
                 9-8b, table 9-1",
        kind: Kind::Failure,
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let held = Held::of(site)?;
            let mut inputs = size(site).to_vec();
            inputs.extend(held.values());
            inputs.extend([
                value(
                    "friction on the sides of the block lifted",
                    "Q_s",
                    held.friction,
                    "N",
                ),
                value("resistance to the pull", "Q_u", held.uplift(), "N"),
            ]);
            // (What of the difference comes from a slope counting at all.)
            inputs.extend(match held.on_level {
                None => vec![value(
                    "resistance with the active earth pressure",
                    "",
                    held.weight() + held.friction_active,
                    "N",
                )],
                Some([rest, least]) => vec![
                    value("resistance by the weights alone", "", held.weight(), "N"),
                    value("friction on the sides were the ground level", "", rest, "N"),
                    value(
                        "the same as soon as it slopes at all, by the least pressure instead of \
                         the one at rest",
                        "",
                        least,
                        "N",
                    ),
                ],
            });
            let cases = cases(site, input, |r, _, load| {
                r.factor(over(held.uplift(), load.uplift()));
                r.values.extend([
                    value("pull", "T", load.uplift(), "N"),
                    value("resistance to it", "Q_u", held.uplift(), "N"),
                ]);
                // (No horizontal limit: the pull is upright.)
                r.resistance = None;
                if load.uplift() > 0.0 {
                    r.notes.extend(held.without.iter().map(|l| {
                        format!(
                            "{l}: no friction angle given, no friction counted there (safe side)"
                        )
                    }));
                }
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    )
}

/// How many times `load` fits into `most`: infinite without load.
pub(crate) fn over(most: f64, load: f64) -> f64 {
    if load > 0.0 {
        most / load
    } else {
        f64::INFINITY
    }
}

pub(crate) fn bearing(site: &Site, input: &Input) -> MethodResult {
    let mut assumptions = pressed(site);
    assumptions.extend([
        safe(
            "what the ground beside the footing takes of the horizontal force and the moment, and \
             the friction on its sides, are left out",
        ),
        safe("no depth factors: the pit is filled again above the pad"),
        safe(
            "the lowest weight and strengths from the base to the pad's smaller side below it; the \
             lower of the drained and the undrained answer",
        ),
        not_safe(
            "in soft or loose ground the source lowers the result by a factor for the ground's \
             stiffness, not built; safe in stiff and dense ground",
        ),
        neutral(
            "the ratio is the push down over what the ground carries at this case's eccentricity \
             and inclination",
        ),
    ]);
    Method {
        id: "footing-bearing",
        title: "Ground under the pad: Vesić, effective area",
        source: "A. S. Vesić in EPRI EL-2870 (1983), section 7, equations 7-2 to 7-4, 7-26 to 7-31 \
                 and those for inclined loads",
        kind: Kind::Failure,
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let states = State::of(site)?;
            let inputs = State::inputs(&states);
            let cases = cases(site, input, |r, _, load| {
                worse(&states, r, |s, r| {
                    let (site, ground) = (s.site, &s.ground);
                    let b = match s.pressing.pressing(site, load, ground) {
                        Ok(b) => b,
                        Err(why) => {
                            r.open = Some(why);
                            return;
                        }
                    };
                    if site.piles().is_empty() {
                        r.base.push(OnBase {
                            load: *load,
                            leans: [0.0; 2],
                            down: b.down,
                            moment: b.moment,
                            over: s.over,
                            piles: Vec::new(),
                            beams: Vec::new(),
                        });
                    }
                    if b.down <= 0.0 {
                        r.ratio = Some(0.0);
                        r.notes.push(if site.piles().is_empty() {
                            PULLED_OFF.into()
                        } else {
                            "the pad does not press on the ground: the piles hold it all".into()
                        });
                        return;
                    }
                    let off = b.off();
                    let most = ground.most(site.plan, &b);
                    let upright = AtBase {
                        push: [0.0; 2],
                        ..b
                    };
                    let slants = most <= 0.0 && ground.most(site.plan, &upright) > 0.0;
                    if most <= 0.0 && load.uplift() > 0.0 {
                        let why = if slants {
                            PULLED_SLANTING
                        } else {
                            PULLED_ASIDE
                        };
                        r.open = Some(nothing_presses(why));
                    } else {
                        if slants {
                            r.notes.push(too_slanting(site, &b));
                        }
                        r.factor(over(most, b.down));
                        if load.uplift() > 0.0 && r.ratio.is_some_and(|ratio| ratio > 1.0) {
                            r.notes.push(HARDLY.into());
                        }
                    }
                    r.resistance = None;
                    r.values
                        .push(value("push down on the base", "N", b.down, "N"));
                    r.values.extend(eccentricities(site, off));
                    let area: f64 = effective(site.plan, off).iter().product();
                    if area > 0.0 {
                        r.values.extend([
                            value("effective area", "A'", area, "m²"),
                            value("pressure on it", "N/A'", b.down / area, "Pa"),
                            value("pressure the ground carries", "", most / area, "Pa"),
                            value("push down the ground carries", "N_ult", most, "N"),
                        ]);
                    } else if r.open.is_none() {
                        r.notes
                            .push("the load acts outside the pad: it tips over".into());
                    }
                });
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    )
}

/// The eccentricities over the pad's sides.
fn eccentricities(site: &Site, off: [f64; 2]) -> [Value; 2] {
    let [x, y] = [0, 1].map(|k| off[k].abs() / site.plan[k]);
    [
        value(
            "eccentricity over the side, across the line",
            "e_x/b",
            x,
            "",
        ),
        value("eccentricity over the side, along the line", "e_y/l", y, ""),
    ]
}

pub(crate) fn sliding(site: &Site, input: &Input) -> MethodResult {
    slides(site, input, false)
}

/// The same of a long base that is turned about its upright axis too: its
/// moment about that against the friction below, and both uses added.
pub(crate) fn sliding_turned(site: &Site, input: &Input) -> MethodResult {
    slides(site, input, true)
}

fn slides(site: &Site, input: &Input, turned: bool) -> MethodResult {
    let by_side = site.beside_pad();
    let mut assumptions = pressed(site);
    assumptions.extend(beside(&by_side));
    let piled = !site.piles().is_empty();
    if piled {
        assumptions.push(neutral(
            "for comparison: the base alone. The piles alone are shown to hold the whole \
             horizontal force under \"Piles: axial force and bending together\"",
        ));
    }
    assumptions.extend([
        safe("cohesion is not counted beside friction"),
        not_safe(
            "the pad is cast on the ground, which gives it the ground's full friction or undrained \
             strength; a precast pad or one on a sheet slides earlier; safe when cast on the \
             ground",
        ),
    ]);
    Method {
        id: "footing-sliding",
        title: "Sliding on the base",
        source: "EPRI EL-2870 (1983), section 7, equation 7-39, δ = φ'; the ground beside: \
                 FHWA-SA-02-054, Geotechnical Engineering Circular 6 (2002), sections 5.4 and \
                 8.5, and USACE EM 1110-2-2100 (2005), 5-3 b, figure 5-2",
        kind: if piled {
            Kind::Comparison
        } else {
            Kind::Failure
        },
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let states = State::of(site)?;
            let inputs = State::inputs(&states);
            let cases = cases(site, input, |r, _, load| {
                worse(&states, r, |s, r| {
                    let (site, ground) = (s.site, &s.ground);
                    let b = match s.pressing.at_base(site, load, Base::Slides) {
                        Ok(b) => b,
                        Err(why) => {
                            r.open = Some(why);
                            return;
                        }
                    };
                    let along = b.push[0].hypot(b.push[1]);
                    r.values
                        .push(value("push down on the base", "N", b.down.max(0.0), "N"));
                    let turns = if turned { load.moment[2].abs() } else { 0.0 };
                    if along <= 0.0 && turns <= 0.0 {
                        r.ratio = Some(0.0);
                        return;
                    }
                    let pulled = load.uplift() > 0.0;
                    if b.down <= 0.0 {
                        if piled {
                            r.ratio = Some(0.0);
                            r.notes.push(PILES_ONLY.into());
                        } else {
                            r.open = Some(nothing_presses(PULLED_OFF));
                        }
                        return;
                    }
                    let most = ground.along(site.plan, &b);
                    r.values
                        .push(value("force the base carries", "T_max", most, "N"));
                    if most <= 0.0 && pulled {
                        r.open = Some(nothing_presses(PULLED_ASIDE));
                        return;
                    }
                    // (A strip pressed evenly over its length L holds a turn
                    // as its friction over L/4; a wider one more. Both at once
                    // stay below the line between each alone.)
                    let lever = effective(site.plan, b.off())
                        .into_iter()
                        .fold(0.0, f64::max)
                        / 4.0;
                    let turn = if turns > 0.0 {
                        r.values
                            .push(value("moment about the upright axis", "M_z", turns, "N·m"));
                        r.values
                            .push(value("a quarter of the pressed length", "L'/4", lever, "m"));
                        turns / (most * lever)
                    } else {
                        0.0
                    };
                    let with = |all: f64| {
                        if turn > 0.0 {
                            over(1.0, along / all + turn)
                        } else {
                            over(all, along)
                        }
                    };
                    r.factor(with(most));
                    if pulled {
                        r.notes.push(of_a_pull(r));
                    } else if let Ok(e) = &s.beside
                        && r.ratio.is_some()
                    {
                        r.ratio_without_beside = r.ratio;
                        r.factor(with(most + HALF * e.whole));
                        r.values.extend(beside_values(e));
                    }
                    r.resistance = None;
                });
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    )
}

/// The largest factor on the horizontal force and the moment is found to
/// this share of it.
const FOUND: f64 = 1e-9;

pub(crate) fn tipping(site: &Site, input: &Input) -> MethodResult {
    let by_side = site.beside_pad();
    let mut assumptions = pressed(site);
    assumptions.extend(beside(&by_side));
    assumptions.extend([
        neutral(
            "our own definition, no published source: the horizontal force and the moment grow \
             together, the push down stays, until the ground under the effective area no longer \
             carries it; the ground beside takes at most what pushes against it, and what it \
             takes acts where its pressure does. The moment over the one about the pad's edge is \
             given beside it",
        ),
        not_safe(
            "a push down that would shrink with the horizontal load stays whole in it; safe with a \
             load case that has the smallest push down with the largest horizontal force",
        ),
    ]);
    Method {
        id: "footing-tipping",
        title: "Tipping over of the single footing",
        source: "equilibrium, with the bearing capacity by EPRI EL-2870, section 7; the ground \
                 beside in the equilibrium of the footing: USACE EM 1110-2-2100 (2005), 5-2 a and \
                 5-3 b, the half of it by FHWA-SA-02-054, Geotechnical Engineering Circular 6 \
                 (2002), section 8.5",
        kind: Kind::Failure,
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let states = State::of(site)?;
            let inputs = State::inputs(&states);
            let cases = cases(site, input, |r, _, load| {
                worse(&states, r, |s, r| {
                    let (site, ground) = (s.site, &s.ground);
                    let b = AtBase::new(site, load, s.held.weight());
                    let moment = b.moment[0].hypot(b.moment[1]);
                    r.values
                        .push(value("moment at the underside", "M_b", moment, "N·m"));
                    if b.push == [0.0; 2] && moment == 0.0 {
                        r.ratio = Some(0.0);
                        return;
                    }
                    if b.down <= 0.0 {
                        r.open = Some(nothing_presses(PULLED_OFF));
                        return;
                    }
                    let left = |k: f64, e: Option<&Beside>| {
                        ground.most(site.plan, &b.times(k, e)) - b.down
                    };
                    let most = |e| root::rising_from_zero_within(FOUND, |k| -left(k, e));
                    if left(0.0, None) <= 0.0 {
                        r.no_resistance = true;
                        r.notes
                            .push("the ground does not carry the push down alone".into());
                    } else {
                        let alone = most(None);
                        r.factor(alone);
                        if load.uplift() > 0.0 {
                            r.notes.push(of_a_pull(r));
                        } else if let Ok(e) = &s.beside
                            && b.push != [0.0; 2]
                        {
                            // (Where force and moment tip opposite ways the
                            // ground beside can only be left out.)
                            r.ratio_without_beside = r.ratio;
                            r.factor(most(Some(e)).max(alone));
                            r.values.extend(beside_values(e));
                        }
                    }
                    let edge = [0, 1].map(|k| b.moment[k].abs() / (b.down * site.plan[k] / 2.0));
                    r.values
                        .push(value("push down on the base", "N", b.down, "N"));
                    r.values.push(value(
                    "moment over the one that tips it about its edge, without the ground beside",
                    "",
                    edge[0].max(edge[1]),
                    "",
                ));
                });
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    )
}

/// What a footing holds against an upright pull, N.
fn pull_held(site: &Site) -> Result<f64, Missing> {
    let held = Held::of(site)?;
    if site.piles().is_empty() {
        // (A beam that lies on the ground comes up with the structure too.)
        return Ok(held.uplift() + site.lies);
    }
    Ok(Piled::new(site, &held)?.uplift(site)?.0)
}

/// The structure with all its footings, tipping over about the line through
/// two of them: a stiff body, each other footing holding with its
/// resistance to a pull. `sites`: per foot.
pub fn as_a_whole(sites: &[Site], input: &Input) -> Option<MethodResult> {
    if sites.len() < 2 {
        return None;
    }
    let loads = input.loads;
    let method = Method {
        id: "whole-uplift",
        title: "The structure as a whole, tipping over its feet",
        source: "equilibrium of a stiff body; per footing the resistance to a pull",
        kind: Kind::Failure,
        assumptions: vec![
            neutral(
                "our own definition, no published source: about the line through two outer feet, \
                 the moment of all loads on the feet over that of the footings' resistances to a \
                 pull; the line with the largest ratio counts",
            ),
            not_safe(
                "the footings share the pull as if the structure were stiff and every one held \
                 with its whole resistance at once; the one pulled most gives way first; safe only \
                 together with the pull on each leg",
            ),
            not_safe(
                "the ground under the pressed feet is taken as firm, the line through their \
                 middles; safe once bearing holds",
            ),
            not_safe(
                "the structure's own weight in the load case is already off the pull, not counted \
                 as resistance: a factor looks larger than one with the weight on the other side; \
                 safe with load cases in which the weight has the factor a norm asks for where it \
                 helps",
            ),
        ],
    };
    Some(method.run(
        |_| 0.0,
        || {
            let held: Vec<f64> = (sites.iter()).map(pull_held).collect::<Result<_, _>>()?;
            // The middle of each underside, structure axes.
            let feet: Vec<[f64; 3]> = (loads.feet.iter().zip(sites))
                .map(|(f, s)| {
                    let [x, y, z] = f.position;
                    [x, y, z - s.foot - s.top - s.depth]
                })
                .collect();
            let lines = outer_lines(&feet);
            if lines.is_empty() {
                return Err(Missing {
                    what: "three feet that do not stand in one line".into(),
                    of: format!("structure {}", loads.structure),
                });
            }
            let inputs = (loads.feet.iter().zip(&held))
                .map(|(f, q)| {
                    value(
                        &format!("resistance to a pull, foot {}", f.id),
                        "Q_u",
                        *q,
                        "N",
                    )
                })
                .collect();
            let cases = (0..loads.cases.len())
                .map(|k| whole_case(loads, k, sites, (&feet, &held, &lines)))
                .collect();
            Ok((inputs, cases))
        },
    ))
}

/// One load case of the structure as a whole.
fn whole_case(
    loads: &SupportLoads,
    k: usize,
    sites: &[Site],
    (feet, held, lines): (&[[f64; 3]], &[f64], &[[usize; 2]]),
) -> CaseResult {
    let c = &loads.cases[k];
    let sum = c.sum();
    let mut r = CaseResult::new(
        k,
        c,
        Demand {
            horizontal: sum[0].hypot(sum[1]),
            moment: 0.0,
            vertical: -sum[2],
        },
    );
    // Per line the moments that lift the other feet: of the loads, and of
    // what holds them.
    let about = |[a, b]: [usize; 2]| {
        let (from, to) = (feet[a], feet[b]);
        let long = (0..3)
            .map(|i| (to[i] - from[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        let e = [0, 1, 2].map(|i| (to[i] - from[i]) / long);
        let turn = |at: [f64; 3], f: [f64; 3]| {
            let r = [0, 1, 2].map(|i| at[i] - from[i]);
            let m = [
                r[1] * f[2] - r[2] * f[1],
                r[2] * f[0] - r[0] * f[2],
                r[0] * f[1] - r[1] * f[0],
            ];
            (0..3).map(|i| m[i] * e[i]).sum::<f64>()
        };
        let (mut lifts, mut holds) = (0.0, 0.0);
        for (i, load) in c.feet.iter().enumerate() {
            // The loads act at the foot, above the underside.
            let mut at = feet[i];
            at[2] += sites[i].foot + sites[i].top + sites[i].depth;
            lifts += turn(at, load.force) + (0..3).map(|i| load.moment[i] * e[i]).sum::<f64>();
            holds += turn(feet[i], [0.0, 0.0, held[i]]);
        }
        (lifts, holds)
    };
    let share = |line: &[usize; 2]| {
        let (lifts, holds) = about(*line);
        lifts / holds
    };
    let worst = (lines.iter()).max_by(|a, b| share(a).total_cmp(&share(b)));
    if let Some(line) = worst {
        let (lifts, holds) = about(*line);
        r.demand.moment = lifts.max(0.0);
        r.factor(over(holds, lifts));
        r.resistance = None;
        r.values.extend([
            value(
                &format!(
                    "moment that lifts it about the line through feet {} and {}",
                    loads.feet[line[0]].id, loads.feet[line[1]].id
                ),
                "M_o",
                lifts,
                "N·m",
            ),
            value("moment that holds it", "M_r", holds, "N·m"),
        ]);
    }
    let pull = c.feet.iter().map(FootLoad::uplift).fold(0.0, f64::max);
    r.values
        .push(value("largest pull on one foot", "T", pull, "N"));
    r
}

/// The lines through two feet with all others on their left seen from
/// above: the ones a structure can tip over.
fn outer_lines(feet: &[[f64; 3]]) -> Vec<[usize; 2]> {
    let mut out = Vec::new();
    for a in 0..feet.len() {
        for b in 0..feet.len() {
            let along = [feet[b][0] - feet[a][0], feet[b][1] - feet[a][1]];
            let long = along[0].hypot(along[1]);
            if long < 1e-6 {
                continue;
            }
            let left = |c: &[f64; 3]| {
                (along[0] * (c[1] - feet[a][1]) - along[1] * (c[0] - feet[a][0])) / long
            };
            if feet.iter().all(|c| left(c) > -1e-6) && feet.iter().any(|c| left(c) > 1e-6) {
                out.push([a, b]);
            }
        }
    }
    out
}

/// The friction parts of a depth from its cuts: `at` gives the friction at
/// both ends of a part.
pub(crate) fn parts(
    cuts: &[f64],
    mut at: impl FnMut(f64, [f64; 2]) -> Result<[f64; 2], Missing>,
) -> Result<Vec<Part>, Missing> {
    cuts.windows(2)
        .map(|w| {
            Ok(Part {
                from: w[0],
                to: w[1],
                friction: at(0.5 * (w[0] + w[1]), [w[0], w[1]])?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_a_structure_tips_over() {
        let four = [
            [-3.0, -3.0, 0.0],
            [3.0, -3.0, 0.0],
            [3.0, 3.0, 0.0],
            [-3.0, 3.0, 0.0],
        ];
        assert_eq!(outer_lines(&four), [[0, 1], [1, 2], [2, 3], [3, 0]]);
        // One in the middle carries, but no line goes through it.
        let mut five = four.to_vec();
        five.push([0.0; 3]);
        assert_eq!(outer_lines(&five).len(), 4);
        assert!(outer_lines(&four[..2]).is_empty());
    }
}
