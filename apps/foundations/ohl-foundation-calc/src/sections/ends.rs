// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **How the bars are held at their ends**: what a bar pulls with in the
//! section where it is needed, the length it has beyond that section, and the
//! bond stress on its surface that would hold it there,
//!
//! τ_b = F / (π·⌀·l).
//!
//! **Along a lap** two pieces of a bar hand its pull over to each other: the
//! same formula with the lap for l, and F the most the bar pulls with
//! anywhere, since nothing says where the laps are.
//!
//! No limit: how much bond a concrete gives, how much of a bend or a hook
//! counts, and what a lap needs, a design code says.
//!
//! **The shear pulls the bars too.** In a truss with struts at 45° the struts
//! push along the member with as much as the shear force V, and the bars on
//! both sides hold them apart: V/2 each, a pull V over the whole section. With
//! no links to carry the shear from one strut to the next, a slanting crack
//! turns about its upper end, one arm further in: V all on the side that is
//! pulled. That is 2·V over a section with bars on both sides, and in a pad,
//! which can have them on one only, the moment V·d more.

use ohl_foundation_model::laps::Laps;
use ohl_foundation_model::plan::P;

use super::{Cross, NO_MODULI, NOT_HELD, Of, Stress};
use crate::hold::mark;
use crate::methods::{neutral, not_safe, not_safe_here, safe};
use crate::plane::Load;
use crate::result::{Assumption, CaseResult};
use crate::value;

pub(crate) const SOURCE: &str = "equilibrium of a bar beyond a crack, its bond the same all along; \
    the pull the shear adds by the truss of W. Ritter, Schweizerische Bauzeitung 33 (1899), and \
    E. Mörsch, Der Eisenbetonbau (3rd edition, 1908), with struts at 45°";

/// A length shorter than this holds nothing, m.
const NONE: f64 = 1e-3;

/// A section where bars are needed.
pub(super) struct Needed<'s, 'a> {
    pub concrete: &'s [P],
    pub bars: &'s [Cross<'a>],
    /// What each of them has beyond: straight on, and from its first bend to
    /// its end, m (none: this one is not asked about).
    pub beyond: &'s [Option<[f64; 2]>],
    /// What acts on it, and the same with what the shear adds.
    pub load: Load,
    pub sheared: Load,
}

/// `load` with what the shear force `v` adds to it in a section with bars on
/// both sides; `links`: they take it.
pub(super) fn sheared(load: Load, v: f64, links: bool) -> Load {
    Load {
        push: load.push - if links { 1.0 } else { 2.0 } * v.abs(),
        ..load
    }
}

/// The bar of a section that needs the most bond.
pub(super) struct Held {
    /// The bond its straight part needs, Pa.
    pub bond: f64,
    /// Its pull, N, and that without what the shear adds.
    pull: [f64; 2],
    beyond: [f64; 2],
    diameter: f64,
    stress: Stress,
    index: usize,
}

impl Of<'_> {
    /// Keeps the bar of `n` that needs the most bond in `worst`, `with` what
    /// goes with it, where none before needed as much; one that is not pulled
    /// needs none. The error: why there is no answer.
    pub(super) fn needs<T>(
        &self,
        n: &Needed,
        worst: &mut Option<(Held, T)>,
        with: T,
    ) -> Result<(), String> {
        let stress = self.stresses(n.concrete, n.bars, n.sheared);
        let steel = match &stress {
            Stress::None => return Err(NO_MODULI.to_owned()),
            Stress::Not => return Err(NOT_HELD.to_owned()),
            Stress::Whole { .. } => return Ok(()),
            Stress::Cracked(s) => &s.steel,
        };
        let mut most: Option<(f64, usize, f64, [f64; 2])> = None;
        for (k, (b, beyond)) in n.bars.iter().zip(n.beyond).enumerate() {
            let pull = steel[k] * b.area();
            let Some(l) = beyond.filter(|_| pull > 0.0) else {
                continue;
            };
            let d = b.bar.diameter;
            // (Nothing beyond: no bond is enough.)
            let bond = if l[0] < NONE {
                f64::INFINITY
            } else {
                pull / (std::f64::consts::PI * d * l[0])
            };
            if most.is_none_or(|m| bond > m.0) {
                most = Some((bond, k, pull, l));
            }
        }
        let Some((bond, index, pull, beyond)) = most else {
            return Ok(());
        };
        if worst.as_ref().is_some_and(|(w, _)| w.bond >= bond) {
            return Ok(());
        }
        let without = match self.stresses(n.concrete, n.bars, n.load) {
            Stress::Cracked(s) => s.steel[index].max(0.0) * n.bars[index].area(),
            _ => pull,
        };
        let held = Held {
            bond,
            pull: [pull, without],
            beyond,
            diameter: n.bars[index].bar.diameter,
            stress,
            index,
        };
        *worst = Some((held, with));
        Ok(())
    }
}

impl Held {
    /// Its values and what every bar of `bars` takes into `r`, where it was
    /// asked for with a lap as what it has beyond.
    pub(super) fn lapped(self, r: &mut CaseResult, bars: &[Cross]) {
        let [pull, without] = self.pull;
        r.values.extend([
            value("bond needed along the lap", "τ_b", self.bond, "Pa"),
            value("pull in the bar, what the shear adds in it", "F", pull, "N"),
            value(
                "its pull by the bending and the axial force",
                "F_0",
                without,
                "N",
            ),
            value("the lap of its pieces", "l_p", self.beyond[0], "m"),
            value("diameter of the bar", "Ø", self.diameter, "m"),
        ]);
        self.marks(r, bars);
    }

    /// What every bar of `bars` takes, this one marked.
    fn marks(&self, r: &mut CaseResult, bars: &[Cross]) {
        r.parts = self.stress.parts(bars);
        mark(r, |p| p.pull);
        // (The one that needs the most, not the one that is pulled most.)
        for (k, p) in r.parts.iter_mut().enumerate() {
            p.governs = k == self.index;
        }
    }

    /// Its values and what every bar of `bars` takes into `r`; `nothing`: said
    /// where it has no length to be held by.
    pub(super) fn into(self, r: &mut CaseResult, bars: &[Cross], nothing: &str) {
        let [on, bent] = self.beyond;
        if self.bond.is_infinite() {
            r.open = Some(nothing.to_owned());
            return;
        }
        r.values.push(value(
            "bond needed along the straight part beyond",
            "τ_b",
            self.bond,
            "Pa",
        ));
        let [pull, without] = self.pull;
        if bent > NONE {
            let all = pull / (std::f64::consts::PI * self.diameter * (on + bent));
            r.values.push(value(
                "bond needed along all of it, its bent end too",
                "τ_b,all",
                all,
                "Pa",
            ));
        }
        r.values.extend([
            value("pull in the bar, what the shear adds in it", "F", pull, "N"),
            value(
                "its pull by the bending and the axial force",
                "F_0",
                without,
                "N",
            ),
            value("straight part beyond the section", "l", on, "m"),
        ]);
        if bent > NONE {
            r.values
                .push(value("from its first bend to its end", "l_e", bent, "m"));
        }
        r.values
            .push(value("diameter of the bar", "Ø", self.diameter, "m"));
        self.marks(r, bars);
    }
}

/// What each of `bars` has to be held by along a lap, as [`Needed::beyond`]
/// takes it; none: no lap of them can be calculated.
pub(super) fn along_laps(laps: Laps, bars: &[Cross]) -> Option<Vec<Option<[f64; 2]>>> {
    let lap = laps.lap?;
    let all: Vec<_> = (bars.iter())
        .map(|b| laps.needed(b.bar.length).then_some([lap, 0.0]))
        .collect();
    all.iter().any(Option::is_some).then_some(all)
}

/// What is said of the laps of bars, the longest `longest` m, where their ends
/// are looked at.
pub(crate) fn in_pieces(laps: Laps, longest: f64) -> Assumption {
    if !laps.given() {
        return in_one_piece(longest);
    }
    match laps.piece {
        Some(p) if !laps.needed(longest) => neutral(&format!(
            "none of these bars is lapped: the longest, {longest:.1} m, is no longer than the \
             longest piece given, {p:.1} m"
        )),
        Some(p) if laps.lap.is_none() => not_safe_here(&format!(
            "bars up to {longest:.1} m are longer than the longest piece given, {p:.1} m, and are \
             lapped; how far two pieces lie beside each other is not given (page Measures, *Lap of \
             two pieces*: `piece_lap`). The bond needed there is not calculated, and a lap can \
             slip, or split the concrete, before the steel yields; safe with laps given and shown \
             to hold by a design code"
        )),
        _ => neutral("the laps along these bars are looked at by themselves"),
    }
}

/// What is said of the bond along laps; `links`: they take the shear.
pub(crate) fn assumed_of_laps(laps: Laps, links: bool) -> Vec<Assumption> {
    let mut out = vec![
        safe(
            "the laps lie where the bar pulls most, whatever is planned, and there the two pieces \
             hand all of its pull over to each other",
        ),
        if links {
            safe(
                "the shear adds to the pull as in a truss with struts at 45°, half of it on each \
                 side",
            )
        } else {
            safe(
                "without links the shear adds all of itself to the pull, as where a slanting crack \
                 turns about its upper end",
            )
        },
        not_safe_here(
            "the bond needed along the laps is given and no design code has judged it: a lap can \
             slip, or split the concrete along the bars, before the steel yields. Not looked at: \
             many laps in the same place, the cover and the room between them, and the bars across \
             them that keep the concrete together; safe once a design code's length and rules for \
             laps are kept",
        ),
        not_safe(
            "the bond is the mean over the lap; at its ends it is larger, and the longer the lap \
             the more; safe with a code's length, which has this in it",
        ),
    ];
    if laps.piece.is_none() {
        out.push(safe(
            "the longest piece is not given: every bar is taken as lapped",
        ));
    }
    out
}

/// The length of the longest of `bars`, m.
pub(super) fn longest<'s, 'a: 's>(bars: impl Iterator<Item = &'s Cross<'a>>) -> f64 {
    bars.map(|b| b.bar.length).fold(0.0, f64::max)
}

/// Said of bars that nothing is said of laps for: they are calculated as they
/// are drawn, each from end to end.
fn in_one_piece(longest: f64) -> Assumption {
    not_safe_here(&format!(
        "nothing is said of laps: every bar is taken as one piece from end to end, the longest \
         {longest:.1} m. Bars come in limited lengths, and a longer one is lapped, often where it \
         pulls most: the bond needed there is not calculated, and a lap can slip, or split the \
         concrete, before the steel yields; safe with bars in one piece, or with laps shown to hold \
         by a design code"
    ))
}

/// What is said of every one of them; `links`: they take the shear.
pub(super) fn assumed(links: bool, meets: &str) -> Vec<Assumption> {
    vec![
        if links {
            safe(&format!(
                "the shear adds to the pull as in a truss with struts at 45°, half of it on each \
                 side; {meets} the struts fan out and it adds less"
            ))
        } else {
            safe(&format!(
                "without links the shear adds all of itself to the pull, as where a slanting crack \
                 turns about its upper end; {meets} it adds less"
            ))
        },
        safe(
            "the bond that counts is that along the straight part alone; the one with the bent end \
             in it is given beside it, as a code can allow",
        ),
        not_safe(
            "the bond is the mean over the length: right beside the crack it is larger, and the \
             longer the bar the more; nor is looked at how the concrete splits along the bars where \
             the cover or the room between them is small, and how it is crushed inside a bend; safe \
             with a code's length, which has the first in it, and its rules for cover, spacing and \
             bends kept",
        ),
        neutral(
            "only the bars that are pulled; where a bar is pushed the concrete beside it takes most \
             of that push, and a code can ask for a length then too",
        ),
    ]
}

/// [`assumed`] of bars that no links hold.
pub(crate) fn assumed_of_bond(meets: &str) -> Vec<Assumption> {
    assumed(false, meets)
}
