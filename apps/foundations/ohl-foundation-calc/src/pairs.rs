// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Feet tied two by two by a beam cast on the ground: each pair as one stiff
//! body beside the calculation in its springs ([`crate::framed`]). The loads
//! of both legs on one base as long as the pair and as wide as the beam; no
//! other beam holds it, so it can tip about the beam's own axis.

use ohl_core::units::Length;
use ohl_foundation_model::foundation::{Footing, FoundationType, Frame, TiedFeet};
use ohl_foundation_model::loads::{CaseLoads, FootLoad, SupportLoads};

use crate::column::Column;
use crate::footings;
use crate::framed::{bodies, on_corners};
use crate::methods::{neutral, not_safe, safe};
use crate::result::{CaseResult, MethodResult};
use crate::site::Site;
use crate::{Input, value};

/// The ids of a pair as one body: pulled up, pressed, sliding, tipping.
pub const PAIRS: [&str; 4] = [
    "pair-uplift",
    "pair-bearing",
    "pair-sliding",
    "pair-tipping",
];

const TITLES: [&str; 4] = [
    "Two feet and their beam as one body: pulled up",
    "Two feet and their beam as one body: pressure on the ground",
    "Two feet and their beam as one body: sliding on the base",
    "Two feet and their beam as one body: tipping over",
];

const WAYS: [fn(&Site, &Input) -> MethodResult; 4] = [
    footings::pulled_up,
    footings::bearing,
    footings::sliding_turned,
    footings::tipping,
];

/// The beams of `f` where they tie the feet two by two and lie on the ground
/// as deep as the feet: a pair has one base then.
pub fn on_one_base(f: &FoundationType) -> Option<(&Frame, &Footing)> {
    let (frame, foot) = (f.frame.as_ref()?, f.footing.as_ref()?);
    let level = (frame.underside.si() - foot.depth.si()).abs() < 1e-6;
    (frame.tied() != TiedFeet::All && frame.on_ground && level).then_some((frame, foot))
}

/// `f`, that of one foot, as the base of a pair whose legs are `apart` m.
fn body(f: &FoundationType, apart: f64) -> Option<FoundationType> {
    let (frame, foot) = on_one_base(f)?;
    let ahead = frame.tied() == TiedFeet::Along;
    let ends = if ahead { foot.length } else { foot.width };
    let long = Length::from_si(apart + ends.si());
    // (Both chimneys as one with their area, never wider than the beam.)
    let side = (2.0 * foot.chimney_area()).sqrt().min(frame.width.si());
    let [length, width] = if ahead {
        [long, frame.width]
    } else {
        [frame.width, long]
    };
    let mut out = f.clone();
    out.frame = None;
    out.footing = Some(Footing {
        length,
        width,
        pad_height: frame.height,
        chimney_width: Some(Length::from_si(side)),
        chimney_diameter: None,
        anchorage: None,
        stub: None,
        base_plate: None,
        chimney_bars: None,
        pad_bars: None,
        pile_head_bars: None,
        ..foot.clone()
    });
    Some(out)
}

/// The loads of the feet `of` summed at the middle between them.
fn summed(loads: &SupportLoads, of: [usize; 2]) -> SupportLoads {
    let at = of.map(|k| loads.feet[k].position);
    let middle = [0, 1, 2].map(|i| (at[0][i] + at[1][i]) / 2.0);
    let sum = |feet: &[FootLoad]| {
        let mut sum = FootLoad::default();
        for (k, at) in of.iter().zip(at) {
            let l = &feet[*k];
            let [x, y] = [0, 1].map(|i| at[i] - middle[i]);
            for i in 0..3 {
                sum.force[i] += l.force[i];
                sum.moment[i] += l.moment[i];
            }
            sum.moment[0] += y * l.force[2];
            sum.moment[1] -= x * l.force[2];
            sum.moment[2] += x * l.force[1] - y * l.force[0];
        }
        sum
    };
    let mut foot = loads.feet[of[0]].clone();
    foot.id = of.map(|k| loads.feet[k].id.as_str()).join("+");
    foot.position = middle;
    SupportLoads {
        feet: vec![foot],
        cases: (loads.cases.iter())
            .map(|c| CaseLoads {
                feet: vec![sum(&c.feet)],
                of_weight: if c.of_weight.is_empty() {
                    Vec::new()
                } else {
                    vec![sum(&c.of_weight)]
                },
                ..c.clone()
            })
            .collect(),
        ..loads.clone()
    }
}

/// Each pair as one body, in the ground of either of its feet; per way it can
/// fail and load case the worst of them. Empty: no pairs on one base.
pub(crate) fn all(input: &Input, columns: &[Column]) -> Vec<MethodResult> {
    if on_one_base(input.foundation).is_none() {
        return Vec::new();
    }
    let Ok(corners) = on_corners(input.loads) else {
        return Vec::new();
    };
    let ties = crate::framed::tied_by(input.foundation);
    let mut out: Vec<Option<MethodResult>> = vec![None; WAYS.len()];
    for of in bodies(ties) {
        let of = [corners[of[0]], corners[of[1]]];
        let loads = summed(input.loads, of);
        for k in of {
            one(input, &columns[k], (k, of), &loads, &mut out);
        }
    }
    (out.into_iter().flatten())
        .map(|mut m| {
            m.govern(|_| 0.0);
            m
        })
        .collect()
}

/// The pair `of` with the ground under its foot `k` below all of it.
fn one(
    input: &Input,
    column: &Column,
    (k, of): (usize, [usize; 2]),
    loads: &SupportLoads,
    out: &mut [Option<MethodResult>],
) {
    let feet = of.map(|k| &input.loads.feet[k]);
    let apart = (0..2)
        .map(|i| (feet[0].position[i] - feet[1].position[i]).powi(2))
        .sum::<f64>()
        .sqrt();
    let Some(base) = body(
        column.foundation.as_ref().unwrap_or(input.foundation),
        apart,
    ) else {
        return;
    };
    let site = |ground| Site::new(&base, ground, &loads.feet[0]);
    let Ok(mut at) = site(&column.ground) else {
        return;
    };
    let Ok(low) = column.low.as_ref().map(site).transpose() else {
        return;
    };
    at.low = low.map(Box::new);
    let there = Input {
        foundation: &base,
        loads,
        ..*input
    };
    for (m, way) in WAYS.iter().enumerate() {
        let mut r = way(&at, &there);
        (r.id, r.title) = (PAIRS[m], TITLES[m]);
        for c in &mut r.cases {
            c.base.clear();
            c.notes.push(format!(
                "the pair {} and {}, on the ground under foot {}",
                feet[0].id, feet[1].id, input.loads.feet[k].id
            ));
        }
        match &mut out[m] {
            None => {
                r.assumptions.extend(assumptions());
                r.inputs.push(value("legs of a pair apart", "", apart, "m"));
                out[m] = Some(r);
            }
            // (What is missing under one foot is missing.)
            Some(was) if !r.missing.is_empty() => {
                for what in r.missing {
                    if !was.missing.contains(&what) {
                        was.missing.push(what);
                    }
                }
                was.cases.clear();
            }
            Some(was) if was.missing.is_empty() => {
                for (was, now) in was.cases.iter_mut().zip(r.cases) {
                    if worse(&now, was) {
                        *was = now;
                    }
                }
            }
            Some(_) => {}
        }
    }
}

fn worse(now: &CaseResult, was: &CaseResult) -> bool {
    let ((a, x), (b, y)) = (footings::rank(was), footings::rank(now));
    b > a || (b == a && y > x * footings::SAME)
}

fn assumptions() -> Vec<crate::result::Assumption> {
    vec![
        neutral(
            "both feet and the beam between them as one stiff body: the loads of both legs summed \
             at its middle, on a base as long as the pair and as wide as the beam, its two \
             chimneys as one with their area; the other pair does not hold it",
        ),
        safe("a foot wider than the beam counts as wide as the beam only"),
        safe(
            "the ground under either foot is taken under the whole pair, and the worse of both \
             counts",
        ),
        safe(
            "legs pushed against each other turn the pair about its upright axis: the friction \
             below holds that over a quarter of the pressed length only, and what that uses is \
             added to the use by the force",
        ),
        not_safe(
            "a beam that bends presses more under its legs than a stiff one; safe together with \
             the footings and the beam in their springs (\"Forces in the frame's beams\")",
        ),
    ]
}
