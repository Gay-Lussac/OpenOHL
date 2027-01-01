// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A leg's stub in the concrete, held by cleats, an end plate or bond.

use std::f64::consts::FRAC_PI_4;

use ohl_core::geometry::cross;
use ohl_core::geometry::vec3::{add, dot, norm, scale, sub};
use ohl_foundation_model::inside::{CleatShape, Piece, Solid, What};
use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::plan::{P, area, hull, round, to_the_edge};
use ohl_foundation_model::steel::Stub;

use super::{
    About, CONE, Lifts, NO_CONCRETE, NO_CONE, Of, PULL, PUSH, REACHES, SHEAR, found, mark, of_cones,
};
use crate::methods::{neutral, not_safe, not_safe_here, safe};
use crate::result::{Assumption, CaseResult, MethodResult, PartForces};
use crate::value;

const SOURCE: &str = "statics of a stiff stub that bears by its cleats and its end plate; \
                      ASCE/SEI 10-97 clauses 7.6.1 and 7.6.2 look at the same parts";

/// Which way the leg goes.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Pulled,
    Pushed,
}

/// A cleat or the end plate.
struct Bears<'a> {
    piece: &'a Piece,
    cleat: Option<(CleatShape, Vec<&'a Piece>)>,
    /// The area it bears with, pulled and pushed, m².
    area: [f64; 2],
    /// Its outline in plan.
    plan: Vec<P>,
    /// The middle of that area.
    middle: [f64; 3],
    /// How deep the face that is pulled up against lies, m.
    depth: f64,
}

/// What one of them takes.
struct Takes {
    force: f64,
    pressure: f64,
    /// The width a cleat presses with, m.
    width: Option<f64>,
    /// Per bolt: across it and along it, N, and on the thinner steel, Pa.
    bolts: Option<[f64; 3]>,
}

struct Held<'a> {
    of: &'a Of<'a>,
    /// Up along the stub.
    up: [f64; 3],
    /// Its section, m² (none: not known).
    section: Option<f64>,
    /// The thinnest its flange is, m.
    flange: Option<f64>,
    /// What the bond holds at most, N.
    bond: f64,
    /// By depth, the uppermost first.
    bears: Vec<Bears<'a>>,
    /// The leg's slope is not known: taken upright.
    upright: bool,
}

fn flat(p: [f64; 3]) -> P {
    [p[0], p[1]]
}

fn middle(p: &[[f64; 3]]) -> [f64; 3] {
    let sum = p.iter().fold([0.0; 3], |a, b| add(a, *b));
    scale(sum, 1.0 / p.len().max(1) as f64)
}

/// The length once round the convex outline of the prism's end.
fn round_it(piece: &Piece) -> f64 {
    let Solid::Prism {
        outlines, through, ..
    } = &piece.shape
    else {
        return 0.0;
    };
    let all: Vec<[f64; 3]> = outlines.iter().flatten().copied().collect();
    let [a, b, ..] = all.as_slice() else {
        return 0.0;
    };
    let x = scale(sub(*b, *a), 1.0 / norm(sub(*b, *a)).max(1e-12));
    let y = cross(scale(*through, 1.0 / norm(*through).max(1e-12)), x);
    round(&hull(
        all.iter().map(|p| [dot(*p, x), dot(*p, y)]).collect(),
    ))
}

impl<'a> Bears<'a> {
    fn cleat(piece: &'a Piece, bolts: Vec<&'a Piece>, top: f64, up: [f64; 3]) -> Option<Self> {
        let c = piece.as_cleat()?;
        let far = c.edge.map(|e| add(e, scale(c.out, c.out_by)));
        let corners = [c.edge[0], c.edge[1], far[1], far[0]];
        // Pulled, its upper face bears, beside the leg on the stub.
        let depth = corners.map(|p| top - p[2] - c.t * up[2]);
        Some(Self {
            piece,
            area: [c.length() * (c.out_by - c.t), c.length() * c.out_by],
            plan: hull(corners.map(flat).to_vec()),
            middle: middle(&corners),
            depth: depth.into_iter().fold(f64::INFINITY, f64::min),
            cleat: Some((c, bolts)),
        })
    }

    fn plate(piece: &'a Piece, section: f64, top: f64) -> Option<Self> {
        let Solid::Prism { outlines, .. } = &piece.shape else {
            return None;
        };
        let ring = outlines.first()?;
        let own = norm(sub(ring[1], ring[0])) * norm(sub(ring[2], ring[1]));
        Some(Self {
            piece,
            cleat: None,
            area: [(own - section).max(0.0), own],
            plan: hull(ring.iter().map(|p| flat(*p)).collect()),
            middle: middle(ring),
            depth: (ring.iter().map(|p| top - p[2])).fold(f64::INFINITY, f64::min),
        })
    }

    /// What it takes at the pressure `mean`, all of it bearing alike.
    fn takes(&self, way: Way, mean: f64, flange: Option<f64>) -> Takes {
        let force = mean * self.area[way as usize];
        let Some((c, bolts)) = &self.cleat else {
            return Takes {
                force,
                pressure: mean,
                width: None,
                bolts: None,
            };
        };
        let whole = self.area[way as usize] / c.length();
        // The strip over which the leg that stands out does not yield, bent
        // at the face of the one on the stub: p·u²/2 = f·t²/6 with p over all
        // of it, and pushed also over the thickness.
        let width = match self.piece.yields_at {
            Some(f) if force > 0.0 => {
                let k = f * c.t * c.t * c.length() / (3.0 * force);
                match way {
                    Way::Pulled => k,
                    Way::Pushed => c.t + k / 2.0 + (k * k / 4.0 + k * c.t).sqrt(),
                }
                .min(whole)
            }
            _ => whole,
        };
        Takes {
            force,
            pressure: force / (width * c.length()),
            width: Some(width),
            bolts: (!bolts.is_empty()).then(|| {
                let n = bolts.len() as f64;
                let d = bolts.iter().map(|b| rod(b)).fold(f64::INFINITY, f64::min);
                // The whole leg bears: the longest arm. The cleat is held off
                // the stub by its bolts and pressed on it from there to its
                // edge, the pressure falling off in a straight line.
                let (arm, to_the_edge) = match way {
                    Way::Pulled => ((c.out_by + c.t) / 2.0, (c.flat + c.t) / 2.0),
                    Way::Pushed => (c.out_by / 2.0, (c.flat - c.t) / 2.0),
                };
                let thin = flange.map_or(c.t, |t| t.min(c.t));
                let across = force / n;
                [
                    across,
                    across * arm / (2.0 / 3.0 * to_the_edge),
                    across / (d * thin),
                ]
            }),
        }
    }
}

fn rod(p: &Piece) -> f64 {
    match p.shape {
        Solid::Rod { diameter, .. } => diameter,
        Solid::Prism { .. } => 0.0,
    }
}

impl<'a> Held<'a> {
    /// The error: what is missing.
    fn new(of: &'a Of<'a>, s: &Stub) -> Result<Self, Vec<String>> {
        let Some(stub) = of.all(What::Stub).next() else {
            return Err(of.lacks("stub"));
        };
        let Solid::Prism { through, .. } = &stub.shape else {
            return Err(Vec::new());
        };
        let up = scale(*through, -1.0 / norm(*through).max(1e-12));
        let section = stub.volume.zip(stub.length).map(|(v, l)| v / l);
        let mut bears: Vec<Bears> = Vec::new();
        for (k, p) in of.pieces.iter().enumerate() {
            match p.what {
                What::Cleat => {
                    // (Its bolts follow it.)
                    let bolts = (of.pieces[k + 1..].iter().copied())
                        .take_while(|p| p.what == What::CleatBolt)
                        .collect();
                    bears.extend(Bears::cleat(p, bolts, of.foot[2], up));
                }
                What::EndPlate => {
                    bears.extend(Bears::plate(p, section.unwrap_or(0.0), of.foot[2]));
                }
                _ => {}
            }
        }
        let missing: Vec<String> = (of.lacks("stub.cleat").into_iter())
            .chain(of.lacks("stub.end_plate"))
            .filter(|t| !t.contains("fastened") && !t.contains("bolts"))
            .collect();
        if !missing.is_empty() {
            return Err(missing);
        }
        let bond = s.bond.map_or(0.0, |b| {
            b.si() * round_it(stub) * stub.length.unwrap_or(0.0)
        });
        if bears.is_empty() && bond == 0.0 {
            return Err(vec![
                "nothing holds the stub: it has no cleats, no plate at its end and no bond \
                 counted on"
                    .into(),
            ]);
        }
        bears.sort_by(|a, b| a.depth.total_cmp(&b.depth));
        Ok(Self {
            of,
            up,
            section,
            flange: stub.thickness,
            bond,
            bears,
            upright: of.lacks("stub").iter().any(|t| t.contains("slope")),
        })
    }

    /// The pull along the stub, N (a push: below 0), and what goes across it.
    fn along(&self, load: &FootLoad) -> (f64, [f64; 3]) {
        let n = dot(load.force, self.up);
        (n, sub(load.force, scale(self.up, n)))
    }

    /// The part of a force `n` left to cleats and plate, and their pressure.
    fn shared(&self, way: Way, n: f64) -> (f64, f64) {
        let left = (n - self.bond).max(0.0);
        let all: f64 = self.bears.iter().map(|b| b.area[way as usize]).sum();
        (left, if all > 0.0 { left / all } else { 0.0 })
    }

    /// The result `r` of a load that goes `way` with `n`.
    fn bearing(&self, r: &mut CaseResult, way: Way, n: f64) {
        if n <= 0.0 {
            return;
        }
        let (left, mean) = self.shared(way, n);
        let takes: Vec<Takes> = (self.bears.iter())
            .map(|b| b.takes(way, mean, self.flange))
            .collect();
        if self.bears.is_empty() && left > 0.0 {
            let [bond, all] = ohl_document::limit::pair_least(self.bond / 1e3, n / 1e3, 0);
            r.open = Some(format!(
                "the bond counted on holds {bond} kN of {all} kN, and there is neither cleat nor \
                 end plate for the rest"
            ));
            return;
        }
        let worst = (takes.iter())
            .reduce(|a, b| if b.pressure > a.pressure { b } else { a })
            .map_or(0.0, |t| t.pressure);
        let (what, sign) = match way {
            Way::Pulled => ("pull along the stub", 1.0),
            Way::Pushed => ("push along the stub", -1.0),
        };
        if self.bears.is_empty() {
            r.values.push(value(what, "N", n, "N"));
        } else {
            r.values.extend([
                value("largest pressure on the concrete", "p", worst, "Pa"),
                value(what, "N", n, "N"),
            ]);
        }
        if self.bond > 0.0 {
            r.values
                .push(value("of it by bond", "Nb", n.min(self.bond), "N"));
        }
        let most =
            |of: &dyn Fn(&Takes) -> Option<f64>| takes.iter().filter_map(of).reduce(f64::max);
        let cleats = || {
            self.bears
                .iter()
                .zip(&takes)
                .filter(|b| b.0.cleat.is_some())
        };
        if let Some(f) = cleats().map(|t| t.1.force).reduce(f64::max) {
            r.values
                .push(value("largest force of a cleat", "Fc", f, "N"));
        }
        if let Some(w) = cleats().filter_map(|t| t.1.width).reduce(f64::min) {
            r.values
                .push(value("width of its leg that presses", "w", w, "m"));
        }
        for (name, symbol, k, unit) in [
            ("shear of a cleat's bolt", "Vb", 0, "N"),
            ("pull in a cleat's bolt", "Tb", 1, "N"),
            ("its pressure on the thinner steel", "pb", 2, "Pa"),
        ] {
            if let Some(v) = most(&|t| t.bolts.map(|b| b[k])) {
                r.values.push(value(name, symbol, v, unit));
            }
        }
        if let Some((_, t)) = (self.bears.iter().zip(&takes)).find(|b| b.0.cleat.is_none()) {
            r.values
                .push(value("force of the end plate", "Fp", t.force, "N"));
        }
        if let Some(a) = self.section {
            r.values.push(value(
                "mean stress of the stub's section",
                "\u{3c3}",
                n / a,
                "Pa",
            ));
        }
        if !self.bears.is_empty() {
            let e = self.off_the_axis(way);
            r.values.push(value(
                "middle of what bears off the stub's axis",
                "e",
                e,
                "m",
            ));
        }
        for (b, t) in self.bears.iter().zip(&takes) {
            r.parts.push(PartForces {
                what: b.piece.what,
                number: b.piece.nr,
                pull: sign * t.force,
                shear: 0.0,
                pressure: Some(t.pressure),
                governs: false,
            });
        }
        mark(r, |p| p.pressure.unwrap_or(0.0));
        for (b, t) in self.bears.iter().zip(&takes) {
            let Some(([across, along, _], (_, bolts))) = t.bolts.zip(b.cleat.as_ref()) else {
                continue;
            };
            r.parts.extend(bolts.iter().map(|b| PartForces {
                what: b.what,
                number: b.nr,
                pull: along,
                shear: across,
                pressure: None,
                governs: false,
            }));
        }
    }

    /// How far the middle of what bears lies from the stub's axis, m.
    fn off_the_axis(&self, way: Way) -> f64 {
        let k = way as usize;
        let all: f64 = self.bears.iter().map(|b| b.area[k]).sum();
        let sum =
            (self.bears.iter()).fold([0.0; 3], |a, b| add(a, scale(b.middle, b.area[k] / all)));
        let from = sub(sum, self.of.foot);
        norm(sub(from, scale(self.up, dot(from, self.up))))
    }

    /// The rows of cleats and the plate, each with its outline and depth, and
    /// the part of `area` it and those above it have. Two closer than half
    /// a cleat is high are one row.
    fn rows(&self) -> Vec<(Vec<&Bears<'a>>, f64)> {
        let mut out: Vec<Vec<&Bears>> = Vec::new();
        for b in &self.bears {
            let near = |r: &Vec<&Bears>| {
                let high = |b: &Bears| b.cleat.as_ref().map_or(0.0, |c| c.0.flat);
                b.depth - r[0].depth < high(r[0]).min(high(b)) / 2.0
            };
            match out.last_mut().filter(|r| near(r)) {
                Some(r) => r.push(b),
                None => out.push(vec![b]),
            }
        }
        let all: f64 = self.bears.iter().map(|b| b.area[0]).sum();
        let mut above = 0.0;
        (out.into_iter())
            .map(|r| {
                above += r.iter().map(|b| b.area[0]).sum::<f64>() / all;
                (r, above)
            })
            .collect()
    }
}

/// How the bond is taken.
fn bond(s: &Stub) -> Assumption {
    match s.bond {
        None => safe("the bond of the concrete on the stub's sides is not counted on"),
        Some(_) => not_safe_here(
            "the bond given is counted on together with cleats and plate; it breaks before they \
             have moved enough to bear, and then they carry all of the force; safe without it",
        ),
    }
}

/// What is said of cleats and plate that bear.
fn bearing(held: Option<&Held>, s: &Stub) -> Vec<Assumption> {
    let mut out = vec![
        bond(s),
        not_safe(
            "cleats and end plate share the force by the areas they bear with, as on a stub that \
             does not stretch; the one nearest to the load takes more until it or the concrete \
             gives way a little; safe where each can do that without breaking, or where the \
             uppermost holds more than its share",
        ),
        not_safe(
            "the middle of what bears can lie off the stub's axis by the distance given: that \
             bends the stub and presses its side on the concrete, and is not followed; safe with \
             cleats placed about the axis, or once the stub is designed for it",
        ),
    ];
    let Some(held) = held else { return out };
    if held.upright {
        out.push(not_safe(
            "the leg's slope is not known here and the stub is taken as upright; along a sloping \
             one pull and push are a little larger; safe with the structure's file",
        ));
    }
    let cleats = || held.bears.iter().filter(|b| b.cleat.is_some());
    if cleats().any(|b| b.piece.yields_at.is_some()) {
        out.push(safe(
            "a cleat's leg that stands out presses with the strip beside the stub over which it \
             does not yield in bending, by the yield strength given for it, else that of the \
             section library, and sharp in its corner",
        ));
    }
    if cleats().any(|b| b.piece.yields_at.is_none()) {
        out.push(not_safe(
            "a cleat's leg that stands out is taken as pressing alike with all of it, as where \
             its steel yields is not given; a leg that bends presses more beside the stub; safe \
             with a yield strength of the cleat",
        ));
    }
    if cleats().next().is_some() {
        out.push(safe(
            "a cleat's bolts: its force in the middle of its whole leg, held against the stub \
             by a pressure that falls off in a straight line from the cleat's edge to the bolts; \
             what the concrete round the cleat holds is not counted",
        ));
    }
    if held.bears.iter().any(|b| b.cleat.is_none()) {
        out.push(not_safe(
            "the end plate is taken as stiff; one that bends presses more beside the stub; safe \
             where it is thick enough not to",
        ));
    }
    out
}

/// The methods of a stub.
pub(super) fn methods(of: &Of, s: &Stub) -> Vec<MethodResult> {
    let held = Held::new(of, s);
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
    let of_bearing = || bearing(held.as_ref().ok(), s);
    let mut out = vec![found(
        about(
            PULL,
            "Hold in the concrete, pulled: the stub's cleats and plate",
            of_bearing(),
        ),
        run(&|h| of.cases(|r, l| h.bearing(r, Way::Pulled, h.along(l).0))),
    )];
    out.push(found(
        about(
            CONE,
            "Hold in the concrete, pulled: the concrete over it",
            [
                of_cones("the stub"),
                vec![safe(
                    "of rows below each other the cone over each carries the force of all rows \
                     above it too, and that of the bond",
                )],
            ]
            .concat(),
        ),
        run(&|h| cones(h)),
    ));
    out.push(found(
        about(
            PUSH,
            "Hold in the concrete, pushed: the stub's cleats and plate",
            of_bearing(),
        ),
        run(&|h| of.cases(|r, l| h.bearing(r, Way::Pushed, -h.along(l).0))),
    ));
    out.push(found(
        about(
            SHEAR,
            "Hold in the concrete, across: the stub at its top",
            vec![
                neutral("what the leg hands over where it enters the concrete, across its line"),
                not_safe(
                    "how the stub hands it to the concrete is not followed: it bends and presses \
                     on the concrete near the top, towards the nearest face, and that adds to what \
                     pull or push do in it; safe once the stub and the concrete beside it are \
                     designed for all of it together",
                ),
            ],
        ),
        run(&|h| of.cases(|r, l| across(h, r, l))),
    ));
    out
}

fn inputs(h: &Held) -> Vec<crate::result::Value> {
    let mut out = Vec::new();
    if let Some(a) = h.section {
        out.push(value("section of the stub", "A", a, "m²"));
    }
    if h.bond > 0.0 {
        out.push(value("most the bond holds", "Rb", h.bond, "N"));
    }
    if !h.bears.is_empty() {
        let [pulled, pushed] = [0, 1].map(|k| h.bears.iter().map(|b| b.area[k]).sum::<f64>());
        let beside = (h.bears.iter())
            .map(|b| to_the_edge(&b.plan, &h.of.plan))
            .fold(f64::INFINITY, f64::min);
        out.extend([
            value("area that bears, pulled", "At", pulled, "m²"),
            value("area that bears, pushed", "Ac", pushed, "m²"),
            value("concrete beside it, at least", "c", beside, "m"),
            value("the concrete's section", "A0", area(&h.of.plan), "m²"),
        ]);
    }
    out
}

/// What pulls the concrete up: each row of cleats and the plate, or the
/// stub's end where bond holds it.
pub(super) fn lifts(of: &Of, s: &Stub) -> Vec<Lifts> {
    let Ok(h) = Held::new(of, s) else {
        return Vec::new();
    };
    if !h.bears.is_empty() {
        return (h.rows().into_iter())
            .map(|(row, share)| Lifts {
                depth: row[0].depth,
                plan: hull(row.iter().flat_map(|b| b.plan.iter().copied()).collect()),
                // (Bond hands its part over further up.)
                share: if h.bond > 0.0 { 1.0 } else { share },
            })
            .collect();
    }
    let end = of.all(What::Stub).next().map(|p| match &p.shape {
        Solid::Prism {
            outlines, through, ..
        } => (outlines.iter().flatten())
            .map(|q| add(*q, *through))
            .collect::<Vec<_>>(),
        Solid::Rod { .. } => Vec::new(),
    });
    let end = end.unwrap_or_default();
    let depth = (end.iter().map(|p| of.foot[2] - p[2])).fold(f64::INFINITY, f64::min);
    if !depth.is_finite() {
        return Vec::new();
    }
    vec![Lifts {
        depth,
        plan: hull(end.into_iter().map(flat).collect()),
        share: 1.0,
    }]
}

fn cones(h: &Held) -> Vec<CaseResult> {
    let rows: Vec<_> = (h.rows().into_iter())
        .map(|(row, share)| {
            let depth = row[0].depth;
            let corners = row.iter().flat_map(|b| b.plan.iter().copied()).collect();
            let cone = h.of.cone(&[hull(corners)], depth);
            (row, share, depth, cone)
        })
        .collect();
    h.of.cases(|r, load| {
        let n = h.along(load).0;
        if n <= 0.0 {
            return;
        }
        if rows.is_empty() {
            r.open = Some("only bond holds the stub: no cone starts at an edge".into());
            return;
        }
        if rows.iter().any(|r| r.3.area < NO_CONE) {
            r.open = Some(NO_CONCRETE.into());
            return;
        }
        let (left, _) = h.shared(Way::Pulled, n);
        let on = |share: f64| left * share + (n - left);
        let Some((row, share, depth, cone)) = (rows.iter()).reduce(|a, b| {
            if on(b.1) / b.3.area > on(a.1) / a.3.area {
                b
            } else {
                a
            }
        }) else {
            return;
        };
        r.values.extend([
            value(
                "pull of the concrete over the cone",
                "s",
                on(*share) / cone.area,
                "Pa",
            ),
            value("force on the cone", "F", on(*share), "N"),
            value("the cone's area in plan", "A", cone.area, "m²"),
            value("its depth", "d", *depth, "m"),
        ]);
        if cone.reaches {
            r.notes.push(REACHES.into());
        }
        r.parts.extend(row.iter().map(|b| PartForces {
            what: b.piece.what,
            number: b.piece.nr,
            pull: b.area[0] * h.shared(Way::Pulled, n).1,
            shear: 0.0,
            pressure: None,
            governs: true,
        }));
    })
}

fn across(h: &Held, r: &mut CaseResult, load: &FootLoad) {
    let (_, v) = h.along(load);
    let twist = dot(load.moment, h.up);
    let bends = norm(sub(load.moment, scale(h.up, twist)));
    r.values.extend([
        value("shear of the stub", "V", norm(v), "N"),
        value("moment in it", "M", bends, "N\u{b7}m"),
        value("twist in it", "T", twist.abs(), "N\u{b7}m"),
    ]);
    r.parts.push(PartForces {
        what: What::Stub,
        number: 1,
        pull: h.along(load).0,
        shear: norm(v),
        pressure: None,
        governs: true,
    });
}

/// The area of a bolt's shank, m².
pub(super) fn shank(d: f64) -> f64 {
    FRAC_PI_4 * d * d
}
