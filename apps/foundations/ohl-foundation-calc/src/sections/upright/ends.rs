// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How the uprights of a chimney or a block are held at their ends: in the
//! pad, beside starter bars, and at the top, where they take the leg's pull
//! over from its stub or its anchor bolts.
//!
//! The stub or the bolts lift the concrete over the face they bear with; it
//! breaks along a cone that rises at 45° from the edge of that face. A bar e
//! outside the edge meets it at depth − e below the top: it has to be held by
//! what it has above, and takes there what the leg pulls with, bent as at the
//! depth of that face.

use ohl_foundation_model::bends::beyond;
use ohl_foundation_model::plan::away;

use super::super::ends::{Held, Needed, SOURCE, assumed, sheared, worse};
use super::super::{BLOCK_HEADS, CHIMNEY_ENDS, CHIMNEY_HEADS, CHIMNEY_LAP, Cross};
use super::{At, FootLoad, TWISTED, Upright};
use crate::hold::{About, Lifts, found, lifts};
use crate::methods::{not_safe, safe};
use crate::plane::Load;
use crate::result::{Assumption, CaseResult, MethodResult, Value};
use crate::value;

const ALL_AT_ONCE: &str = "every bar laps in the same place; a code asks for a longer lap then; \
                           safe with its length";

impl Upright<'_> {
    /// How far below the pad's top, or beside each other over it, the bars at
    /// the chimney's foot go on.
    pub(super) fn foot(&self) -> Vec<MethodResult> {
        if self.bars.is_empty() {
            return Vec::new();
        }
        let of = |id, title, sign: f64, nothing: &'static str, more: Vec<Assumption>| {
            let long = |b: &Cross| beyond(&b.bar.line, 2, self.bottom, sign);
            let lengths: Vec<Option<[f64; 2]>> = self.bars.iter().map(long).collect();
            let twisted = self.is_twisted();
            let cases = self.of.cases(self.foot, |r, k, leg| {
                let mut worst = None;
                for load in self.loads(k, leg) {
                    let a = At {
                        z: self.high,
                        load,
                        moment: load.moment_at(self.high),
                    };
                    match self.needs(&self.bars, &lengths, self.on(&a, false), &load) {
                        Ok(h) => worse(&mut worst, h, a),
                        Err(why) => return r.open = Some(why),
                    }
                }
                let Some((h, a)) = worst else { return };
                h.into(r, &self.bars, nothing);
                if r.open.is_none() {
                    r.values.extend(self.there(&a));
                }
            });
            let mut said = assumed(self.links().is_some(), "where the chimney meets the pad");
            said.push(safe(
                "the bars hold the whole load at the chimney's foot; what the stub or the ground \
                 beside takes of it, and the chimney's own weight, are not counted",
            ));
            said.extend(more);
            said.extend(twisted);
            let about = About {
                id,
                title,
                source: SOURCE,
                assumptions: said,
            };
            found(about, Ok((self.inputs(), cases)))
        };
        let mut out = vec![of(
            CHIMNEY_ENDS,
            "Inside the concrete, chimney: its bars held in the pad",
            -1.0,
            "a bar that is pulled at the chimney's foot does not go on straight into the pad",
            vec![not_safe(
                "that the pad hands the bars' pull on, from where they end to its own bars, is not \
                 looked at; safe where they go down to its lower bars and are bent there",
            )],
        )];
        let lapped = self.of.input.foundation.inside_parts().cage;
        if lapped.is_some_and(|c| c.lap.is_some()) {
            out.push(of(
                CHIMNEY_LAP,
                "Inside the concrete, chimney: its bars beside the starter bars",
                1.0,
                "the starter bars end at the top of the pad",
                vec![not_safe(ALL_AT_ONCE)],
            ));
        }
        out
    }

    /// How the uprights are held above the cones of what the leg pulls with.
    pub(super) fn head(&self, block: bool) -> Vec<MethodResult> {
        let of = self.of;
        let lifts = lifts(of.input, of.bodies, of.inside, self.foot);
        if lifts.is_empty() || self.uprights.is_empty() {
            return Vec::new();
        }
        let lengths: Vec<Vec<Option<[f64; 2]>>> = lifts.iter().map(|l| self.above(l)).collect();
        let bearing = lifts.len();
        let mut inputs = self.inputs();
        inputs.push(value(
            "what lifts the concrete, the uppermost below the top",
            "z_h",
            lifts[0].depth,
            "m",
        ));
        let cases = of.cases(self.foot, |r, _, leg| {
            self.taken_over(r, leg, &lifts, &lengths)
        });
        let mut said = assumed(self.links().is_some(), "right above what bears");
        said.extend([
            safe(
                "the concrete breaks along a cone at 45° from the edge of what lifts it (a cleat, \
                 a plate, the end of a bolt, or of a stub that only bond holds), and the bars have \
                 to be held by what they have above it",
            ),
            safe(
                "there they take the leg's whole pull, bent and sheared as deep down as that is; \
                 a push that would hold them is not counted",
            ),
        ]);
        if bearing > 1 {
            said.push(not_safe(
                "of rows below each other the bars above one take the pull of that row and those \
                 above it, as the rows share it by their areas; the uppermost can take more; safe \
                 where the bars above it hold all of the pull",
            ));
        }
        said.extend(self.is_twisted());
        let about = About {
            id: if block { BLOCK_HEADS } else { CHIMNEY_HEADS },
            title: if block {
                "Inside the concrete, block: its bars beside what holds the pole"
            } else {
                "Inside the concrete, chimney: its bars beside what holds the leg"
            },
            source: SOURCE,
            assumptions: said,
        };
        vec![found(about, Ok((inputs, cases)))]
    }

    /// What each upright has above the cone of `l`.
    fn above(&self, l: &Lifts) -> Vec<Option<[f64; 2]>> {
        (self.uprights.iter())
            .map(|b| {
                let p = [b.at[0] + self.at[0], b.at[1] + self.at[1]];
                // (Not below the chimney's foot, where they may start.)
                let below = (l.depth - away(p, &l.plan)).min(self.high);
                Some(
                    beyond(&b.bar.line, 2, self.bottom + self.high - below, 1.0)
                        .unwrap_or([0.0; 2]),
                )
            })
            .collect()
    }

    fn taken_over(
        &self,
        r: &mut CaseResult,
        leg: &FootLoad,
        lifts: &[Lifts],
        lengths: &[Vec<Option<[f64; 2]>>],
    ) {
        let mut worst: Option<(Held, At)> = None;
        for (l, lengths) in lifts.iter().zip(lengths) {
            let a = At {
                z: l.depth,
                load: *leg,
                moment: leg.moment_at(l.depth),
            };
            let [x, y] = a.moment;
            let load = Load {
                push: -leg.force[2].max(0.0) * l.share,
                first: [y, -x],
            };
            match self.needs(&self.uprights, lengths, load, leg) {
                Ok(h) => worse(&mut worst, h, a),
                Err(why) => return r.open = Some(why),
            }
        }
        let Some((h, a)) = worst else { return };
        h.into(
            r,
            &self.uprights,
            "the cone at 45° over what lifts the concrete goes out above the upper ends of the \
             bars that are pulled: they do not hold it; safe with a longer stub or longer bolts",
        );
        if r.open.is_none() {
            r.values.extend(self.there(&a));
        }
    }

    fn needs(
        &self,
        bars: &[Cross],
        beyond: &[Option<[f64; 2]>],
        load: Load,
        leg: &FootLoad,
    ) -> Result<Option<Held>, String> {
        // (Each way by its own struts.)
        let shear = if self.round {
            leg.horizontal()
        } else {
            leg.force[0].abs() + leg.force[1].abs()
        };
        self.of.needs(&Needed {
            concrete: &self.outline,
            bars,
            beyond,
            load,
            sheared: sheared(load, shear, self.links().is_some()),
        })
    }

    /// The forces its bars are looked at with.
    fn there(&self, a: &At) -> [Value; 4] {
        let f = self.forces(a);
        [
            value("bending moment", "M", f.moment, "N·m"),
            value("axial force, pulled above 0", "N", f.axial, "N"),
            value("shear force", "V", f.shear, "N"),
            value("below the top", "z", f.at, "m"),
        ]
    }

    fn is_twisted(&self) -> Option<Assumption> {
        let twisted =
            (self.of.input.loads.cases.iter()).any(|c| c.feet[self.foot].moment[2].abs() > TWISTED);
        twisted.then(|| {
            not_safe(
                "the foot is twisted about its upright axis too, and what that pulls the bars with \
                 is not in it; safe once it is added",
            )
        })
    }
}
