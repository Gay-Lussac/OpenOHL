// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **How the leg or the pole is held in the concrete**: what each cleat, bolt
//! and plate takes of its loads, how it presses on the concrete, and how the
//! concrete is pulled over it. Statics on the pieces as they are drawn
//! ([`ohl_foundation_model::inside`]); what each is compared with, a design
//! code says.
//!
//! - a stub with cleats, an end plate, or by the bond on its sides: `hold/stub.rs`;
//! - a base plate on anchor bolts, with a shear key or without: `hold/bolts.rs`.
//!
//! Every method here gives forces ([`Kind::Forces`]): no resistance, no
//! ratio. The first of the values of a load case is the one it governs by.

mod bolts;
pub mod report;
mod stub;

use ohl_foundation_model::bodies::{Body, Part};
use ohl_foundation_model::inside::{Inside, Piece, Profiles, What};
use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::plan::{P, area, common, grown, outline, together};

use crate::Input;
use crate::column::feet_higher;
use crate::result::{
    Assumption, CaseResult, Demand, InsideResult, Kind, MethodResult, Results, Side, Value,
};

/// The leg pulled: what holds it.
pub const PULL: &str = "hold-pull";
/// The leg pulled: the concrete over what holds it.
pub const CONE: &str = "hold-cone";
/// The leg pushed.
pub const PUSH: &str = "hold-push";
/// Across the leg.
pub const SHEAR: &str = "hold-shear";
/// An anchor bolt near a face, by published tests.
pub const FACE: &str = "hold-face";

/// What the titles of the methods here start with, for a list that says it
/// already.
pub const TITLE: &str = "Hold in the concrete, ";

/// Said where the forces are given: what is left to show.
const NOT_COMPARED: &str = "NOT ON THE SAFE SIDE: what the leg's hold in the concrete takes is \
     given (cleats, plates, bolts, the concrete over and under them) and compared with nothing: \
     steel or concrete can fail under it; safe once a design code's strengths are held against it";

/// Adds how the legs or the pole of `input` are held in the concrete to its
/// results `r`, for the profiles there are. Nothing where neither a stub nor
/// a base plate is given.
pub fn add(r: &mut Results, input: &Input, profiles: &Profiles) {
    let parts = input.foundation.inside_parts();
    if parts.stub.is_none() && parts.base_plate.is_none() {
        return;
    }
    let feet: Vec<[f64; 3]> = input.loads.feet.iter().map(|f| f.position).collect();
    let higher = feet_higher(input.foundation, Some(input.ground), &feet);
    let bodies = input.foundation.bodies_higher(&feet, &higher, None);
    let inside = (input.foundation).inside_of(&feet, &bodies, profiles);
    for (k, foot) in input.loads.feet.iter().enumerate() {
        let Some(of) = Of::new(input, &bodies, &inside, k) else {
            continue;
        };
        let methods = match (parts.stub, parts.base_plate) {
            (Some(s), _) => stub::methods(&of, s),
            (None, Some(p)) => bolts::methods(&of, p),
            (None, None) => Vec::new(),
        };
        r.inside.push(InsideResult {
            foot: foot.id.clone(),
            methods,
        });
    }
    // (Said once, with what is given now.)
    for t in &mut r.not_calculated {
        *t = t.replace(
            ", their reinforcement and the leg's hold in the concrete is",
            " and their reinforcement is",
        );
    }
    r.not_calculated.insert(0, NOT_COMPARED.to_owned());
}

/// One foot with what it has inside.
struct Of<'a> {
    input: &'a Input<'a>,
    /// Its index.
    index: usize,
    /// The top of the concrete at it.
    foot: [f64; 3],
    /// The chimney or the block in plan.
    plan: Vec<P>,
    pieces: Vec<&'a Piece>,
    inside: &'a Inside,
    /// The table all of it stands in.
    base: &'static str,
}

/// A method here, before its load cases.
pub(crate) struct About {
    pub id: &'static str,
    pub title: &'static str,
    pub source: &'static str,
    pub assumptions: Vec<Assumption>,
}

/// The values taken and one result per load case, or what is missing.
pub(crate) type Found = Result<(Vec<Value>, Vec<CaseResult>), Vec<String>>;

/// What pulls a chimney or a block up from inside it, and what of the leg's
/// pull it and all above it have.
pub(crate) struct Lifts {
    /// The face that bears below the concrete's top, or the end of what holds
    /// by bond, m.
    pub depth: f64,
    /// Its outline in plan, convex.
    pub plan: Vec<P>,
    /// A part of 1.
    pub share: f64,
}

/// What pulls the concrete of the foot `k` up, the uppermost first; empty
/// where nothing of the leg's hold is known.
pub(crate) fn lifts(input: &Input, bodies: &[Body], inside: &Inside, k: usize) -> Vec<Lifts> {
    let parts = input.foundation.inside_parts();
    let Some(of) = Of::new(input, bodies, inside, k) else {
        return Vec::new();
    };
    match (parts.stub, parts.base_plate) {
        (Some(s), _) => stub::lifts(&of, s),
        (None, Some(p)) => bolts::lifts(&of, p),
        (None, None) => Vec::new(),
    }
}

impl<'a> Of<'a> {
    fn new(input: &'a Input<'a>, bodies: &[Body], inside: &'a Inside, k: usize) -> Option<Self> {
        let concrete = (bodies.iter())
            .find(|b| b.foot == Some(k) && matches!(b.part, Part::Chimney | Part::Block))?;
        Some(Self {
            input,
            index: k,
            foot: input.loads.feet.get(k)?.position,
            plan: outline(&concrete.shape),
            pieces: inside.pieces.iter().filter(|p| p.foot == k).collect(),
            inside,
            base: input.foundation.inside_parts().base,
        })
    }
}

impl Of<'_> {
    /// Its pieces of a kind.
    fn all(&self, what: What) -> impl Iterator<Item = &Piece> {
        self.pieces.iter().copied().filter(move |p| p.what == what)
    }

    /// What is not given in the table `table`, in words.
    fn lacks(&self, table: &str) -> Vec<String> {
        let at = format!("{}.{table}", self.base);
        (self.inside.open.iter())
            .filter(|o| o.at.starts_with(&at))
            .map(|o| o.text.replace("not drawn and not counted: ", ""))
            .collect()
    }

    /// Every load case by `f`.
    fn cases(&self, mut f: impl FnMut(&mut CaseResult, &FootLoad)) -> Vec<CaseResult> {
        (self.input.loads.cases.iter().enumerate())
            .map(|(k, c)| {
                let load = &c.feet[self.index];
                let [x, y] = load.moment_at(0.0);
                let demand = Demand {
                    horizontal: load.horizontal(),
                    moment: x.hypot(y),
                    vertical: -load.force[2],
                };
                let mut out = CaseResult::new(k, c, demand);
                f(&mut out, load);
                out
            })
            .collect()
    }

    /// The area in plan of a cone rising at 45° from the edges of the convex
    /// `outlines` by `depth`, within the concrete's faces, without what is
    /// over the outlines themselves; and whether it reaches a face.
    fn cone(&self, outlines: &[Vec<P>], depth: f64) -> Cone {
        let wide: Vec<Vec<P>> = (outlines.iter())
            .map(|o| grown(o, depth.max(0.0)))
            .collect();
        let within: Vec<Vec<P>> = wide.iter().map(|w| common(w, &self.plan)).collect();
        let reaches = (wide.iter().zip(&within)).any(|(a, b)| area(b) < area(a) - 1e-9);
        let own: Vec<Vec<P>> = outlines.iter().map(|o| common(o, &self.plan)).collect();
        let of = |all: &[Vec<P>]| match all {
            [one] => area(one),
            all => together(all),
        };
        Cone {
            area: (of(&within) - of(&own)).max(0.0),
            reaches,
        }
    }
}

/// Said where a cone is cut off.
const REACHES: &str = "the cone reaches a face of the concrete and is cut off there";
/// The least area of a cone that is one, m².
const NO_CONE: f64 = 1e-6;
/// Said where there is none.
const NO_CONCRETE: &str = "what bears fills the concrete's section, and no cone of concrete is \
                           left over it: the pull has nothing but the bars to go down by";

#[derive(Clone, Copy)]
struct Cone {
    area: f64,
    reaches: bool,
}

/// The method `about` with its load cases, governed by the largest first
/// value; none governs where all are 0.
pub(crate) fn found(about: About, cases: Found) -> MethodResult {
    let (missing, inputs, cases) = match cases {
        Ok((inputs, cases)) => (Vec::new(), inputs, cases),
        Err(why) => (why, Vec::new(), Vec::new()),
    };
    let mut out = MethodResult {
        id: about.id,
        title: about.title,
        source: about.source,
        kind: Kind::Forces,
        missing,
        inputs,
        assumptions: about.assumptions,
        cases,
        governing: None,
    };
    by_first(&mut out);
    out
}

/// Finds the load case that governs `m`: the largest first value; none where
/// all are 0.
pub(crate) fn by_first(m: &mut MethodResult) {
    let first = |c: &CaseResult| c.values.first().map_or(0.0, |v| v.value);
    m.govern(first);
    m.governing = m.governing.filter(|k| first(&m.cases[*k]) > 0.0);
}

/// Marks the piece with the largest `by`, and those that have as much.
pub(crate) fn mark(c: &mut CaseResult, by: impl Fn(&crate::result::PartForces) -> f64) {
    let most = c.parts.iter().map(&by).fold(0.0, f64::max);
    for p in &mut c.parts {
        p.governs = most > 0.0 && by(p) >= most * (1.0 - 1e-9);
    }
}

/// What is said of every cone.
fn of_cones(who: &str) -> Vec<Assumption> {
    let say = |side: Side, text: String| Assumption {
        text,
        side,
        here: false,
    };
    vec![
        say(
            Side::Neutral,
            "the concrete breaks out along a cone that rises at 45° from the edge of what bears; \
             its pull is the force over the cone's area in plan, the same all over"
                .into(),
        ),
        say(
            Side::Safe,
            "the cone ends at the faces of the chimney or the block; the concrete right over what \
             bears is not counted"
                .into(),
        ),
        say(
            Side::NotSafe,
            format!(
                "NOT ON THE SAFE SIDE: the upright bars are not looked at. Where the concrete \
                 cracks along the cone, or the cone reaches a face, they carry the pull from {who} \
                 down, and need length enough above and below the crack; safe once they are \
                 designed for it"
            ),
        ),
    ]
}
