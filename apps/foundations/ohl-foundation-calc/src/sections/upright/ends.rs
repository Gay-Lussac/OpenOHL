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
use ohl_foundation_model::inside::What;
use ohl_foundation_model::laps::Laps;
use ohl_foundation_model::plan::away;

use super::super::ends::{
    Held, Needed, SOURCE, along_laps, assumed, assumed_of_laps, in_pieces, sheared,
};
use super::super::{
    BLOCK_ENDS, BLOCK_HEADS, BLOCK_LAPS, CHIMNEY_ENDS, CHIMNEY_HEADS, CHIMNEY_LAP, Cross,
};
use super::{At, FootLoad, TWISTED, Upright};
use crate::hold::{About, Lifts, found, lifts};
use crate::methods::{not_safe, not_safe_here, safe};
use crate::plane::Load;
use crate::result::{Assumption, CaseResult, MethodResult, Turned, Value};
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
                    if let Err(why) = self.of.needs(
                        &self.needed(&self.bars, &lengths, self.on(&a, false), &load),
                        &mut worst,
                        a,
                    ) {
                        return r.open = Some(why);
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

    /// How a block's bars are held below its largest moment and above it.
    pub(super) fn deeper(&self, counted: f64) -> Option<MethodResult> {
        if self.uprights.is_empty() {
            return None;
        }
        let wide = 2.0 * self.half[0].max(self.half[1]);
        let cases = self.of.cases(self.foot, |r, k, _| {
            let all: Vec<&Turned> = self.slices(k).collect();
            let most = all.iter().max_by(|a, b| a.moment.total_cmp(&b.moment));
            let Some(most) = most else {
                r.open = Some(super::NO_SHEAR.into());
                return;
            };
            let mut worst = None;
            for s in &all {
                let z = self.below_top(counted, s.z);
                // Up from the largest moment; down from there and further, as
                // far as a crack at 45° still comes out of its side.
                let deeper = s.z >= most.z && z <= self.high - wide;
                let is_most = std::ptr::eq(*s, *most);
                for up in [false, true] {
                    if !(is_most || deeper && !up) {
                        continue;
                    }
                    let sign = if up { 1.0 } else { -1.0 };
                    let at = self.bottom + self.high - z;
                    let lengths: Vec<_> = (self.uprights.iter())
                        .map(|b| Some(beyond(&b.bar.line, 2, at, sign).unwrap_or([0.0; 2])))
                        .collect();
                    let a = self.turned_at(counted, s);
                    let load = self.on(&a, false);
                    let needed = Needed {
                        concrete: &self.outline,
                        bars: &self.uprights,
                        beyond: &lengths,
                        load,
                        sheared: sheared(load, s.shear, self.links().is_some()),
                    };
                    if let Err(why) = self.of.needs(&needed, &mut worst, (a, s.shear, up)) {
                        return r.open = Some(why);
                    }
                }
            }
            let Some((h, (a, shear, up))) = worst else {
                return;
            };
            h.into(r, &self.uprights, "a bar that is pulled there ends there");
            if r.open.is_none() {
                r.values.extend([
                    value("bending moment", "M", a.moment[0].hypot(a.moment[1]), "N·m"),
                    value("shear force", "V", shear, "N"),
                    value("below the top", "z", a.z, "m"),
                ]);
                r.notes.push(
                    if up {
                        "held by what it has above"
                    } else {
                        "held by what it has below"
                    }
                    .into(),
                );
            }
        });
        let mut said = assumed(self.links().is_some(), "at the largest moment");
        said.extend([
            safe(
                "at the largest moment up and down, and in the sections below it, by each way the \
                 ground can press that its shear is found with; the worst counts",
            ),
            not_safe(
                "nearer to the underside than the block is wide no section is looked at: a crack at \
                 45° comes out below there; safe with bent ends, or once a code's length is there",
            ),
            in_pieces(self.laps(), self.uprights.iter()),
        ]);
        said.extend(self.is_twisted());
        let about = About {
            id: BLOCK_ENDS,
            title: "Inside the concrete, block: its bars held in it",
            source: SOURCE,
            assumptions: said,
        };
        Some(found(about, Ok((self.inputs(), cases))))
    }

    /// What is said of the pieces a block's bars come in.
    fn laps(&self) -> Laps {
        self.of.input.foundation.laps(What::Upright)
    }

    /// How a block's bars are held along their laps, wherever those are.
    pub(super) fn lapped(&self, counted: f64) -> Option<MethodResult> {
        let laps = self.laps();
        let has = along_laps(laps, &self.uprights)?;
        let cases = self.of.cases(self.foot, |r, k, _| {
            let mut worst = None;
            let mut any = false;
            for s in self.slices(k) {
                any = true;
                let a = self.turned_at(counted, s);
                let load = self.on(&a, false);
                let needed = Needed {
                    concrete: &self.outline,
                    bars: &self.uprights,
                    beyond: &has,
                    load,
                    sheared: sheared(load, s.shear, self.links().is_some()),
                };
                if let Err(why) = self.of.needs(&needed, &mut worst, (a, s.shear)) {
                    return r.open = Some(why);
                }
            }
            if !any {
                r.open = Some(super::NO_SHEAR.into());
            }
            let Some((h, (a, shear))) = worst else {
                return;
            };
            h.lapped(r, &self.uprights);
            r.values.extend([
                value("bending moment", "M", a.moment[0].hypot(a.moment[1]), "N·m"),
                value("shear force", "V", shear, "N"),
                value("below the top", "z", a.z, "m"),
            ]);
        });
        let mut said = assumed_of_laps(laps, self.links().is_some());
        said.push(safe(
            "in every section its shear is found in, by each way the ground can press; the worst \
             counts",
        ));
        said.extend(self.is_twisted());
        let about = About {
            id: BLOCK_LAPS,
            title: "Inside the concrete, block: its bars along their laps",
            source: SOURCE,
            assumptions: said,
        };
        Some(found(about, Ok((self.inputs(), cases))))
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
            said.push(not_safe_here(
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
            if let Err(why) = self.of.needs(
                &self.needed(&self.uprights, lengths, load, leg),
                &mut worst,
                a,
            ) {
                return r.open = Some(why);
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

    /// `bars` with what they have `beyond` a section under `load`, sheared by
    /// the force of `leg`.
    fn needed<'s>(
        &'s self,
        bars: &'s [Cross<'s>],
        beyond: &'s [Option<[f64; 2]>],
        load: Load,
        leg: &FootLoad,
    ) -> Needed<'s, 's> {
        // (Each way by its own struts.)
        let shear = if self.round {
            leg.horizontal()
        } else {
            leg.force[0].abs() + leg.force[1].abs()
        };
        Needed {
            concrete: &self.outline,
            bars,
            beyond,
            load,
            sheared: sheared(load, shear, self.links().is_some()),
        }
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
            not_safe_here(
                "the foot is twisted about its upright axis too, and what that pulls the bars with \
                 is not in it; safe once it is added",
            )
        })
    }
}
