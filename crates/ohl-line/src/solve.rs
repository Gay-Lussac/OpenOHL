// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Solving sections of a line in 3D.
//!
//! Each section becomes an [`ohl_wirefe::Model`]:
//!
//! - at every point of the section, what holds the wire is built as the
//!   structure gives it ([`crate::assembly`]): its structure points are
//!   fixed nodes, its wire points free nodes, its strings bars between them
//!   (tension only, or both ways when they may take compression); a wire
//!   point no string reaches is **fixed**. The usual shapes:
//!   - a **suspension string** (one string hanging from the structure, in
//!     the middle of the section): a free clamp on a bar of that length;
//!   - a **strain assembly** (one string at a section end, or not hanging):
//!     a free clamp on a member lined up with its conductor by
//!     equilibrium, so it moves with every weather case; one given without
//!     a weight (geometry only, e.g. imported) gets the weight that holds
//!     it where the data puts it in the stringing state
//!     (`estimate_strain_weights`);
//!   - a **V-string** (two strings to the clamp): a leg pushed into
//!     compression goes slack (reported in [`SectionShape::strings`]);
//!   - anything else: strings hanging from strings (a V with a string
//!     below, a TAK), each wire point a free node. Wire points of the same
//!     assembly where *other* sections end are held where they are given.
//! - every span is one exact catenary element (split at point loads);
//! - wind acts perpendicular to each span, horizontally, so the cable plane
//!   swings differently in every span.
//!
//! Unstressed lengths come from the stringing: given lengths (scaled by
//! \\( e^{\alpha \Delta t} \\)) of a section clipped in, or the condition
//! of a section in the blocks — a horizontal tension, or a sag in the ruling
//! span or in one span — at which every span is sagged with the strings
//! plumb (the section's unstressed length). A section in the blocks then
//! **rolls**: in each weather case, the stringing state included, its
//! unstressed length is shared out over frictionless sheaves at the
//! suspension clamps, the wire's tension equal on both sides of each (the
//! default, decision 2026-10-25), or — simplified, the line's
//! calculation options — so that every span has the same horizontal
//! tension.

use nalgebra::Vector3;
use ohl_cables::Cable;
use ohl_core::budget::Budget;
use ohl_core::grid::{Cells, ring};
use ohl_weather::WeatherCase;
use ohl_wirefe::catenary_element::default_element_budget;
use ohl_wirefe::{CableElement, CableProperties, Model, Node, TrussElement, default_fe_budget};

use crate::wind::{PlaceWind, WireWind};
use crate::{Line, LineError, Point, Section, Stringing};

mod coupled;
mod final_stringing;
pub mod flexible;
mod lifted;
mod memo;
mod ruling_span;
mod still;
mod support;
pub use coupled::*;
pub use final_stringing::{WORK_BACK_SOLVES, WorkedBack, final_stringing_notes, worked_back};
pub use lifted::{LiftedString, LiftedStrings, lifted_notes};
pub(crate) use memo::live_memo;
pub use memo::{forget_solves, solve_line_memo, solve_line_memo_default};
pub use ruling_span::*;
pub use still::STILL_BYTES;
#[cfg(test)]
pub(crate) use still::leaning;
pub(crate) use still::{
    Noted as NotedStill, Options as StillOptions, Reads as StillReads, solved as solved_still,
};
pub use support::{PointMoves, SupportPoint, SupportStiffness};

/// Point loads closer than this to a span's end (along the wire), m, are
/// applied to the clamp. A marker ball 0.45 m from a free strain clamp
/// (fraction 0.001 of a 445 m span, real data) otherwise leaves a 0.45 m
/// cable piece between two free nodes — a nearly singular chain on which
/// Newton stalls; the effect on the wire's shape is far below a millimetre.
pub const LUMP_AT_CLAMP: f64 = 1.0;

/// Axial stiffness used for insulator strings, N (composite long-rod order).
pub const DEFAULT_INSULATOR_STIFFNESS: f64 = ohl_structures::insulators::DEFAULT_AXIAL_STIFFNESS;

/// A wire point hangs from its insulator point (suspension string) when it
/// is below it and swung less than 45° (horizontal offset < vertical drop).
/// Strain assemblies are nearly horizontal. Data exported by other programs
/// gives clamps at a solved condition, where strings at line angles are
/// already swung — a near-plumb rule would misread them as strain points.
const PLUMB_RATIO: f64 = 1.0;

pub(crate) fn v(p: Point) -> Vector3<f64> {
    Vector3::new(p[0], p[1], p[2])
}

pub(crate) fn p(v: Vector3<f64>) -> Point {
    [v.x, v.y, v.z]
}

/// Solved geometry of one span.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanShape {
    /// Points along the wire, back to ahead.
    pub points: Vec<Point>,
    /// Horizontal tension (perpendicular to the load) of the first piece, N.
    pub horizontal_tension: f64,
    /// Maximum tension in the span, N (per wire).
    pub max_tension: f64,
    /// Point of the wire at half the horizontal distance between the clamps.
    pub mid_point: Point,
    /// Lowest point of the wire.
    pub low_point: Point,
    /// Largest vertical distance below the clamp-to-clamp chord, m.
    pub sag: f64,
    /// Radius of a subconductor's surface in the weather case, m: half the
    /// cable's iced diameter ([`WeatherCase::iced_diameter`]). Clearances
    /// are measured to this surface.
    pub surface_radius: f64,
    /// The most the wire lies off the polyline `points`, m
    /// ([`polyline_error`]).
    pub polyline_error: f64,
    /// The wire's pull on each of the span's two end clamps, N (a vector,
    /// line axes, the whole bundle's): on the clamp at its back end, then
    /// on the clamp at its ahead end — the force the span's wire puts on
    /// that clamp (towards the span, and down by the wire's weight it
    /// carries there). An output only: nothing of the solve reads it.
    ///
    /// Finite elements: the end force of the span's first and last
    /// catenary element as solved (exact; the two spans' pulls at a clamp
    /// add up to [`SectionShape::pulls`] there). Ruling span: by its own
    /// model — the span's end tension along the end tangent of its curve
    /// (the catenary of the one horizontal tension in the plane of its
    /// load), the clamps where they hang in still air at stringing: not an
    /// equilibrium with the strings. A broken or removed span: zeros.
    pub end_pulls: [Point; 2],
}

/// The most a catenary through `points` lies off their polyline, m: the
/// largest sagitta \\( R - \sqrt{R^2 - L^2/4} \\) of a piece of chord
/// length \\( L \\) on a circle of radius `radius`, the catenary's smallest
/// radius of curvature \\( R = H/w \\) (its curvature
/// \\( 1/(C \cosh^2(x/C)) \\) is at most \\( 1/C = w/H \\), at its low
/// point; an elastic catenary curves less). A curve of curvature at most
/// \\( 1/R \\) between two points stays within that sagitta of their chord.
pub fn polyline_error(points: &[Vector3<f64>], radius: f64) -> f64 {
    if !(radius > 0.0 && radius.is_finite()) {
        return 0.0;
    }
    points
        .windows(2)
        .map(|w| {
            let half = (w[1] - w[0]).norm() / 2.0;
            if half >= radius {
                // A piece longer than the circle's diameter: no bound
                // tighter than half the piece.
                half
            } else {
                radius - (radius * radius - half * half).sqrt()
            }
        })
        .fold(0.0, f64::max)
}

/// Solved geometry of a section.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionShape {
    /// Section id.
    pub section: String,
    /// Clamp (wire) position at every point of the section.
    pub clamps: Vec<Point>,
    /// One shape per span.
    pub spans: Vec<SpanShape>,
    /// The strings holding the wire at every point of the section, as
    /// solved (empty for a fixed point; none from the ruling span).
    pub strings: Vec<Vec<StringState>>,
    /// Weight estimated for each strain assembly given without one (the
    /// whole bundle's, N), at every point of the section (`None`: given or
    /// not a strain assembly).
    pub estimated_weights: Vec<Option<f64>>,
    /// Newton iterations used.
    pub iterations: u64,
    /// The loads the section puts on its structures (finite elements
    /// only; empty from the ruling span): at every point of the section,
    /// for each structure point holding it (or the wire point of a wire
    /// fixed to the structure), its label, where it is and the force on the
    /// structure, N (the whole bundle's; the support's reaction reversed).
    pub attachment_loads: Vec<Vec<Support>>,
    /// What to look at: strings beyond the compression they may take.
    pub flags: Vec<String>,
    /// The suspension strings the wire lifts (decision 2026-12-17): where the
    /// solve holds them slanting or standing up, free of the arm — NOT ON
    /// THE SAFE SIDE ([`LiftedString`]; each in `flags` too).
    pub lifted: Vec<LiftedString>,
    /// The wires' pull on the clamp at every point of the section, N (the
    /// whole bundle's; finite elements only, else empty).
    pub pulls: Vec<Point>,
    /// The wire points of the strings holding the wire at every point, as
    /// solved: label, position (finite elements only, else empty).
    pub nodes: Vec<Vec<(String, Point)>>,
    /// Its span points as solved: label, position (finite elements only,
    /// else empty).
    pub span_points: Vec<(String, Point)>,
    /// The spacers it holds, as solved ([`solve_spacer_group`]).
    pub spacers: Vec<SpacerState>,
    /// The span solved with its wire gone ([`solve_section_broken`]; none:
    /// the section whole). That span's shape has no points and no
    /// tension. With several spans broken together
    /// ([`solve_section_broken_spans`]): the first of them.
    pub broken: Option<usize>,
    /// Every span solved with its wire gone, in order (empty: the section
    /// whole).
    pub broken_spans: Vec<usize>,
    /// Its stiffness at the structure points holding it, when asked
    /// ([`Coupling::stiffness`]; finite elements only, else none).
    pub support_stiffness: Option<SupportStiffness>,
    /// At every point of the section, a pivoting post's hinge holding it by
    /// its friction, as solved (none: frictionless, no pivoting post, or
    /// not solved by finite elements; decided 2026-11-15).
    pub hinges: Vec<Option<HingeState>>,
}

/// A string as solved.
#[derive(Debug, Clone, PartialEq)]
pub struct StringState {
    /// Its label on the structure.
    pub label: String,
    /// Its top, m.
    pub top: Point,
    /// Its bottom (wire point), m.
    pub bottom: Point,
    /// Axial force, N (the whole bundle's; tension positive).
    pub force: f64,
    /// Slack: a tension-only string pushed (it carries nothing).
    pub slack: bool,
    /// In more compression than it may take.
    pub over: bool,
    /// Its limits (its own, else its insulator's; absent: not given),
    /// compared with `force` and `swing` by the string check
    /// (`ohl_clearance::strings`); the solve does not use them.
    pub limits: crate::StringLimits,
    /// Its swing as solved ([`crate::swing`], in its structure's axes).
    pub swing: crate::Swing,
    /// A dead end as solved: flagged so
    /// ([`crate::InsulatorString::strain`]), a lone string the solve
    /// treats as one, or a string holding the clamp at a section's end;
    /// else a suspension string (or one of a V, below a V, a TAK's
    /// suspension string).
    pub strain: bool,
}

/// A point of a structure the section pulls on.
#[derive(Debug, Clone, PartialEq)]
pub struct Support {
    /// Label of the structure point (or of the fixed wire point).
    pub label: String,
    /// Where it is, m.
    pub at: Point,
    /// Force on the structure, N (the whole bundle's).
    pub force: Point,
    /// Moment on the structure there, N·m (the whole bundle's; line axes):
    /// a pivoting post's hinge holding it by friction, at the post's base
    /// (2026-11-15); else zero.
    pub moment: Point,
}

struct Built {
    model: Model,
    /// Node of each section point (clamp).
    clamps: Vec<usize>,
    /// For each span, the cable elements (in order).
    span_elements: Vec<Vec<usize>>,
    /// For each section point, its strings' trusses (with their labels).
    members: Vec<Vec<(String, usize)>>,
    /// For each section point, its fixed nodes on the structure (structure
    /// points, or the clamp of a wire fixed to the structure), labelled.
    supports: Vec<Vec<(String, usize)>>,
    /// For each section point, its holder's free nodes, labelled.
    free: Vec<Vec<(String, usize)>>,
    /// The wind on the strings' ends held by the structure (half of each
    /// string's), per subconductor, with their nodes: not in the model (a
    /// fixed node moves by no load), added to the support's force there.
    top_wind: Vec<(usize, Vector3<f64>)>,
    /// Its span points' nodes on the wire, labelled.
    span_points: Vec<(String, usize)>,
    /// The spacers it holds: truss, fixed node.
    spacers: Vec<(SpacerHold, usize, usize)>,
    /// For each section point, whether it lost its wire (a section end
    /// next to a broken span): its holder is left out of the model, its
    /// strings hang under their own weight ([`hanging_loads`]).
    dead: Vec<bool>,
    /// For each section point, a pivoting post's hinge holding it by
    /// friction, as solved ([`with_hinge_friction`]; none: frictionless or
    /// no pivoting post).
    hinges: Vec<Option<HingeHold>>,
}

/// A pivoting post's hinge as solved with its friction
/// ([`with_hinge_friction`]), per subconductor as the model.
#[derive(Clone, Debug)]
struct HingeHold {
    /// The force the hinge passes to the clamp through the post (across the
    /// post and brace's plane), N: in the model a load on the clamp; on the
    /// structure, reversed, at the post's base with its moment.
    force: Vector3<f64>,
    /// Its moment about the axis on the post, N·m (signed).
    moment: f64,
    /// It sticks (the post where it is given), else it slips (the post
    /// turned, the hinge holding its friction moment).
    stuck: bool,
    /// The post's turn from where it is given about `axis`, radians.
    turn: f64,
    /// The post's label and its base's (its top on the structure).
    post: String,
    base: String,
    base_at: Vector3<f64>,
}

/// A pivoting post's hinge as solved, for the string check and the loads
/// ([`SectionShape::hinges`]; the whole bundle's).
#[derive(Debug, Clone, PartialEq)]
pub struct HingeState {
    /// The post's label.
    pub post: String,
    /// Its base (its top on the structure).
    pub base: String,
    /// The moment the hinge holds about the line it turns about, N·m (its
    /// size; at most the hinge friction).
    pub moment: f64,
    /// It sticks: the post where it is given.
    pub stuck: bool,
    /// The post's turn from where it is given, degrees (signed about its
    /// axis).
    pub turn_deg: f64,
}

/// Solves `built` with the hinge friction of its pivoting posts (decided
/// 2026-11-15: "keep it frictionless for now with an option to add it if
/// needed"): stick and slip about each post's axis. Every hinge first
/// sticks — the post held where it is given to point by a stiff bar across
/// it (only its turning held, as the hinge holds it) — and its moment is
/// the bar's force times its distance from the axis; a hinge whose moment
/// is more than its friction slips: the bar goes and the hinge holds its
/// friction moment against the turn (a force across the post at the clamp,
/// kept across it as the post turns), and a slipping post turned back past
/// where it is given sticks again. Path: from the post as given in every
/// solve (the stringing state, where the crew clamps it), not from the
/// case before.
///
/// Expected cost: 2–3 section solves (one when every hinge sticks). Exit
/// clause: [`HINGE_PASSES`] solves, then an error naming the post.
fn with_hinge_friction(
    section: &Section,
    layout: &[Holder],
    mut built: Built,
    budget: &Budget,
) -> Result<(Built, ohl_wirefe::Solution), LineError> {
    struct Hinge {
        k: usize,
        friction: f64,
        origin: Vector3<f64>,
        axis: Vector3<f64>,
        /// Unit radial towards where the post is given to point.
        given: Vector3<f64>,
        radius: f64,
        stiffness: f64,
        /// The post among the holder's members.
        post: usize,
        /// Slipping: the sign of the hinge's moment and the clamp's offset
        /// from the axis the force across is taken square to and over (the
        /// last solve's).
        slip: Option<(f64, Vector3<f64>)>,
    }
    let mut hinges: Vec<Hinge> = Vec::new();
    for (k, holder) in layout.iter().enumerate() {
        let Some(friction) = holder.friction else {
            continue;
        };
        if holder.shape != Shape::Pivot || built.dead[k] {
            continue;
        }
        let tops: Vec<Vector3<f64>> = holder
            .members
            .iter()
            .map(|m| holder.position(m.top))
            .collect();
        let Some((origin, axis)) = pivot_axis(&tops) else {
            continue;
        };
        let Some(post) = holder.members.iter().position(|m| m.hinged_post) else {
            continue;
        };
        let r = holder.position(holder.clamp) - origin;
        let radial = r - axis * r.dot(&axis);
        if radial.norm() < 1e-9 {
            continue;
        }
        let stiffness = holder
            .members
            .iter()
            .map(|m| m.stiffness)
            .fold(0.0, f64::max);
        hinges.push(Hinge {
            k,
            friction,
            origin,
            axis,
            given: radial.normalize(),
            radius: radial.norm(),
            stiffness,
            post,
            slip: None,
        });
    }
    let solve = |model: &Model| {
        model
            .solve(budget)
            .map_err(|e| LineError::Invalid(format!("section {}: {e}", section.id)))
    };
    if hinges.is_empty() {
        let solution = solve(&built.model)?;
        return Ok((built, solution));
    }
    // The stiff bar holding a sticking post: 100 m long across it from
    // where its clamp is given (its turn held, its stretch free), 10× its
    // stiffest member.
    const BAR: f64 = 100.0;
    for pass in 0..HINGE_PASSES {
        let mut model = built.model.clone();
        let mut bars = Vec::with_capacity(hinges.len());
        for h in &hinges {
            let clamp = built.clamps[h.k];
            match h.slip {
                None => {
                    let at = model.nodes[clamp].position;
                    let across = h.axis.cross(&h.given);
                    model.nodes.push(Node::fixed(at + across * BAR));
                    model.trusses.push(TrussElement {
                        i: clamp,
                        j: model.nodes.len() - 1,
                        unstressed_length: BAR,
                        axial_stiffness: 10.0 * h.stiffness * BAR,
                        tension_only: false,
                        weight: 0.0,
                    });
                    bars.push(Some(model.trusses.len() - 1));
                }
                Some((sign, radial)) => {
                    model.nodes[clamp].load += slip_force(h.axis, radial, sign * h.friction);
                    bars.push(None);
                }
            }
        }
        let solution = solve(&model)?;
        let mut changed = false;
        let mut states = Vec::with_capacity(hinges.len());
        for (h, bar) in hinges.iter_mut().zip(&bars) {
            let clamp = built.clamps[h.k];
            let r = solution.positions[clamp] - h.origin;
            let radial = r - h.axis * r.dot(&h.axis);
            let e = radial.normalize();
            let turn = h.given.cross(&e).dot(&h.axis).atan2(h.given.dot(&e));
            match (h.slip, bar) {
                (None, Some(t)) => {
                    let j = model.trusses[*t].j;
                    let d = model.nodes[j].position - solution.positions[clamp];
                    let force = d.normalize() * solution.truss_forces[*t];
                    let moment = h.axis.dot(&r.cross(&force));
                    if moment.abs() > h.friction * (1.0 + 1e-9) {
                        h.slip = Some((moment.signum(), radial));
                        changed = true;
                    }
                    states.push((force, moment, true, turn));
                }
                (Some((sign, before)), _) => {
                    // The hinge's moment turns against the post's turn: a
                    // post turned back past where it is given sticks.
                    if turn * sign > 1e-12 {
                        h.slip = None;
                        changed = true;
                    } else if (radial - before).norm() > 1e-10 * h.radius {
                        h.slip = Some((sign, radial));
                        changed = true;
                    }
                    let force = slip_force(h.axis, before, sign * h.friction);
                    states.push((force, sign * h.friction, false, turn));
                }
                (None, None) => unreachable!("a sticking hinge has its bar"),
            }
        }
        if !changed {
            for (h, (force, moment, stuck, turn)) in hinges.iter().zip(states) {
                let holder = &layout[h.k];
                let post = &holder.members[h.post];
                let At::Fixed(i) = post.top else {
                    unreachable!("a pivot's members stand on the structure")
                };
                built.hinges[h.k] = Some(HingeHold {
                    force,
                    moment,
                    stuck,
                    turn,
                    post: post.label.clone(),
                    base: holder.fixed[i].0.clone(),
                    base_at: holder.fixed[i].1,
                });
            }
            built.model = model;
            return Ok((built, solution));
        }
        if pass + 1 == HINGE_PASSES {
            break;
        }
    }
    let names: Vec<String> = hinges
        .iter()
        .map(|h| layout[h.k].members[h.post].label.clone())
        .collect();
    Err(LineError::Invalid(format!(
        "section {}: the hinge friction of the pivoting post(s) {} did not settle in \
         {HINGE_PASSES} solves (sticking and slipping)",
        section.id,
        names.join(", ")
    )))
}

/// The force across a pivoting post at its clamp, offset `radial` from its
/// axis `axis`, whose moment about the axis is `moment`.
fn slip_force(axis: Vector3<f64>, radial: Vector3<f64>, moment: f64) -> Vector3<f64> {
    axis.cross(&radial) * (moment / radial.norm_squared())
}

/// Section solves at most for the hinge friction of pivoting posts
/// ([`with_hinge_friction`]).
const HINGE_PASSES: usize = 12;

fn is_suspension(insulator: Vector3<f64>, wire: Vector3<f64>) -> bool {
    let d = wire - insulator;
    d.z < 0.0 && d.xy().norm() < PLUMB_RATIO * (-d.z)
}

/// Load per unit length on a span with chord `d` for a weather case:
/// vertical (weight + ice) and horizontal wind perpendicular to the span.
pub(crate) fn span_load(case: &WeatherCase, cable: &Cable, d: Vector3<f64>) -> Vector3<f64> {
    let load = case.wire_load(cable.diameter, cable.weight());
    let horizontal = d.xy();
    let transverse = if horizontal.norm() > 0.0 {
        Vector3::new(-horizontal.y, horizontal.x, 0.0) / horizontal.norm()
    } else {
        Vector3::zeros()
    };
    // Wind from the right of the span blows it to the left.
    transverse * (load.horizontal.si() * case.wind_from.to_left())
        - Vector3::new(0.0, 0.0, load.vertical.si())
}

/// Load per unit length on a span with chord `d` for a weather case with a
/// wind at an angle (`wind`, [`PlaceWind`]): weight and ice down, the wind's
/// part normal to the chord by the law (with its vertical part on an
/// inclined span) and the friction along it when given. Simplification:
/// the chord's direction for the whole span (the wire is steeper near the
/// supports, and swung).
pub(crate) fn oblique_span_load(
    case: &WeatherCase,
    cable: &Cable,
    d: Vector3<f64>,
    wind: &PlaceWind,
) -> Vector3<f64> {
    let load = case.wire_load(cable.diameter, cable.weight());
    wind.on_wire(load.horizontal.si(), d) - Vector3::new(0.0, 0.0, load.vertical.si())
}

/// Load per unit length on a wire with chord `d` where the line runs along
/// `along` (a plan unit vector): weight and ice down, and the case's full
/// wind pressure square to the wire in plan, as on the spans
/// ([`span_load`]), pushed to the side of the line the case's wind blows
/// to (physics review 2026-10-26, approved: before, the wire took
/// only the part of the across-line wind normal to it, by cos² of the
/// angle between the wind and its normal, so a jumper across the line
/// took almost none — unsafe for its clearances, since a wind along the
/// line blows it out fully). A wire lying exactly across the line is
/// pushed ahead. Without a direction, as [`span_load`]. For wires whose
/// own direction does not tell the line's (jumpers).
///
/// A case with a wind at an angle (decided 2026-11-15): the one wind from
/// its direction relative to the line there (`along`), each piece the
/// part normal to it by the law of `options` (and its friction).
pub(crate) fn wire_load_in_line_wind(
    case: &WeatherCase,
    cable: &Cable,
    d: Vector3<f64>,
    along: Option<[f64; 2]>,
    options: &crate::wind::WireWindOptions,
) -> Vector3<f64> {
    let Some(a) = along else {
        return span_load(case, cable, d);
    };
    if let Some(w) = PlaceWind::of(case, a, options) {
        return oblique_span_load(case, cable, d, &w);
    }
    let load = case.wire_load(cable.diameter, cable.weight());
    let left = nalgebra::Vector2::new(-a[1], a[0]);
    let ahead = nalgebra::Vector2::new(a[0], a[1]);
    let h = d.xy();
    // The wire's normal in plan, on the side of the line's left.
    let normal = if h.norm() > 0.0 {
        let u = h / h.norm();
        let n = nalgebra::Vector2::new(-u.y, u.x);
        let side = n.dot(&left);
        if side > 0.0 {
            n
        } else if side < 0.0 {
            -n
        } else if n.dot(&ahead) >= 0.0 {
            // Across the line exactly: no side; pushed ahead.
            n
        } else {
            -n
        }
    } else {
        left
    };
    let push = normal * (load.horizontal.si() * case.wind_from.to_left());
    Vector3::new(push.x, push.y, -load.vertical.si())
}

/// The weather cases of a section's spans: the section's case, and spans
/// that carry a case of their own (one span iced while its neighbours are
/// not, unequal ice, …). A section solved with [`SpanCases::uniform`] is
/// solved exactly as with its one case, bit for bit.
///
/// What a span's own case sets: its load per metre (weight, ice, the wind
/// on its iced diameter, from its side), its temperature (the thermal
/// strain of its wire, and the stress-strain curves' strain at its
/// tension), the forces on the objects on it, and its surface radius. The
/// section's case (`base`) sets the rest: the wind on the strings, the
/// jumpers on the clamps, the core branch of a bimetallic cable (one per
/// section), and the rolling of a section in the blocks — a section in the
/// blocks rolls in the section's case and the spans' own cases then act on
/// it clipped in (as point and spread loads do: ice arriving on one span
/// of a clipped-in wire swings the strings into it).
#[derive(Debug, Clone, PartialEq)]
pub struct SpanCases {
    /// The section's case: every span without its own.
    pub base: WeatherCase,
    /// Spans with their own case, by span index in the section.
    pub spans: std::collections::BTreeMap<usize, WeatherCase>,
}

impl SpanCases {
    /// One case for every span.
    pub fn uniform(case: WeatherCase) -> Self {
        Self {
            base: case,
            spans: std::collections::BTreeMap::new(),
        }
    }

    /// With span `span` in `case`.
    pub fn with_span(mut self, span: usize, case: WeatherCase) -> Self {
        self.spans.insert(span, case);
        self
    }

    /// The case of span `span`.
    pub fn of(&self, span: usize) -> &WeatherCase {
        self.spans.get(&span).unwrap_or(&self.base)
    }

    /// Every span in the section's case.
    pub fn is_uniform(&self) -> bool {
        self.spans.values().all(|c| *c == self.base)
    }

    /// The cases with the wind's side swapped.
    fn flipped(&self) -> Self {
        let flip = |c: &WeatherCase| WeatherCase {
            wind_from: c.wind_from.opposite(),
            ..c.clone()
        };
        Self {
            base: flip(&self.base),
            spans: self.spans.iter().map(|(s, c)| (*s, flip(c))).collect(),
        }
    }
}

/// The weather case of each section of a line (decided 2026-11-29: the
/// reference state of the structures with each section in its own case,
/// as surveyed — [`crate::reference::StructureReference::each_section`]).
/// A line solved with [`LineCases::uniform`] is solved exactly as with its
/// one case, bit for bit ([`solve_line_cases`]).
///
/// Each section is solved in its own case: its wires, strings, objects
/// and the jumpers' estimated loads on its clamps and span points. What
/// one solve shares takes one case, said by the caller:
/// - sections solved together (sharing an assembly, or joined by a
///   spacer, [`coupled_groups`], [`spacer_groups`]): the case of the first
///   of them in the line's order ([`LineCases::group_cases`] lists the
///   groups whose sections differ);
/// - a jumper solved with its own pull ([`crate::JumperLoads::Pull`], the
///   taps' full loop, a taut jumper): the case of the section at its
///   `from` end (else its `to` end).
#[derive(Debug, Clone, PartialEq)]
pub struct LineCases {
    /// Every section without its own case; its name is the solve's.
    pub base: WeatherCase,
    /// Sections with their own case, by index in the line's sections.
    pub sections: std::collections::BTreeMap<usize, WeatherCase>,
}

impl LineCases {
    /// One case for every section.
    pub fn uniform(case: WeatherCase) -> Self {
        Self {
            base: case,
            sections: std::collections::BTreeMap::new(),
        }
    }

    /// With section `k` (its index in the line) in `case`.
    pub fn with_section(mut self, k: usize, case: WeatherCase) -> Self {
        self.sections.insert(k, case);
        self
    }

    /// The case jumper `j` of `line` is solved in: its `from` end's
    /// section's, else its `to` end's, else the base (as the coupled solve
    /// takes it).
    pub fn jumper(&self, line: &Line, j: &crate::Jumper) -> &WeatherCase {
        Cased {
            base: &self.base,
            own: Some(&self.sections),
        }
        .jumper(line, j)
    }

    /// The case of section `k`.
    pub fn of(&self, k: usize) -> &WeatherCase {
        self.sections.get(&k).unwrap_or(&self.base)
    }

    /// Every section in the base case.
    pub fn is_uniform(&self) -> bool {
        self.sections.values().all(|c| *c == self.base)
    }

    /// The groups of sections of `line` solved together whose sections
    /// are in different cases, each with the section whose case they are
    /// solved in (its id) and the ids of all of them.
    pub fn group_cases(&self, line: &Line) -> Vec<(String, Vec<String>)> {
        coupled_groups(line)
            .into_iter()
            .chain(spacer_groups(line))
            .filter_map(|g| {
                let first = *g.iter().min()?;
                g.iter().any(|&k| self.of(k) != self.of(first)).then(|| {
                    (
                        line.sections[first].id.clone(),
                        g.iter().map(|&k| line.sections[k].id.clone()).collect(),
                    )
                })
            })
            .collect()
    }

    fn borrowed(&self) -> Cased<'_> {
        if self.is_uniform() {
            Cased::one(&self.base)
        } else {
            Cased {
                base: &self.base,
                own: Some(&self.sections),
            }
        }
    }
}

/// The cases of a line's sections, borrowed ([`LineCases`], or one case
/// for all: then every call is the one case's, bit for bit).
#[derive(Clone, Copy)]
pub(crate) struct Cased<'a> {
    base: &'a WeatherCase,
    own: Option<&'a std::collections::BTreeMap<usize, WeatherCase>>,
}

impl<'a> Cased<'a> {
    /// One case for every section.
    pub(crate) fn one(case: &'a WeatherCase) -> Self {
        Self {
            base: case,
            own: None,
        }
    }

    /// The case of section `k`.
    pub(crate) fn of(&self, k: usize) -> &'a WeatherCase {
        self.own.and_then(|m| m.get(&k)).unwrap_or(self.base)
    }

    /// The case sections `group` are solved together in: its first
    /// section's (in the line's order).
    pub(crate) fn group(&self, group: &[usize]) -> &'a WeatherCase {
        group.iter().min().map_or(self.base, |&k| self.of(k))
    }

    /// The section a jumper's end hangs on (its index), through taps on
    /// other jumpers (at most as deep as there are jumpers).
    fn section_of_end(line: &Line, end: &crate::JumperEnd, depth: usize) -> Option<usize> {
        match end {
            crate::JumperEnd::Wire(p) => line.sections.iter().position(|s| s.points.contains(p)),
            crate::JumperEnd::Tap {
                tap: crate::Tap::Span(r),
            } => line.sections.iter().position(|s| s.id == r.section),
            crate::JumperEnd::Tap {
                tap: crate::Tap::Jumper { jumper, .. },
            } => {
                if depth > line.jumpers.len() {
                    return None;
                }
                let j = line.jumpers.iter().find(|j| j.id == *jumper)?;
                Self::section_of_end(line, &j.from, depth + 1)
                    .or_else(|| Self::section_of_end(line, &j.to, depth + 1))
            }
        }
    }

    /// The case jumper `j` is solved in: its `from` end's section's, else
    /// its `to` end's, else the base.
    pub(crate) fn jumper(&self, line: &Line, j: &crate::Jumper) -> &'a WeatherCase {
        Self::section_of_end(line, &j.from, 0)
            .or_else(|| Self::section_of_end(line, &j.to, 0))
            .map_or(self.base, |k| self.of(k))
    }

    /// The case a jumper's load at `at` is estimated in: the section's
    /// it loads (a clamp, a span point), or the jumper's it hangs on.
    fn load_case(&self, line: &Line, at: &LoadAt) -> &'a WeatherCase {
        let k = match at {
            LoadAt::Clamp(p) => line.sections.iter().position(|s| s.points.contains(p)),
            LoadAt::Span(r) => line.sections.iter().position(|s| s.id == r.section),
            LoadAt::Jumper(id, _) => {
                return line
                    .jumpers
                    .iter()
                    .find(|j| j.id == *id)
                    .map_or(self.base, |j| self.jumper(line, j));
            }
        };
        k.map_or(self.base, |k| self.of(k))
    }

    /// The different cases used, each once, in the order first met (the
    /// sections', then the jumpers').
    fn distinct(&self, line: &Line) -> Vec<&'a WeatherCase> {
        let mut out: Vec<&'a WeatherCase> = Vec::new();
        let all = (0..line.sections.len())
            .map(|k| self.of(k))
            .chain(line.jumpers.iter().map(|j| self.jumper(line, j)));
        for c in all {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    /// The jumpers' estimated loads ([`crate::jumper::end_loads_of`]):
    /// each where it loads in the case there ([`Cased::load_case`]).
    pub(crate) fn end_loads(
        &self,
        line: &Line,
        library: &ohl_cables::Library,
    ) -> std::sync::Arc<JumperLoadMap> {
        if self.own.is_none() {
            return crate::jumper::end_loads_of(line, self.base, library);
        }
        let mut out = JumperLoadMap::new();
        for c in self.distinct(line) {
            let loads = crate::jumper::end_loads_of(line, c, library);
            for (at, f) in loads.iter() {
                if self.load_case(line, at) == c {
                    out.insert(at.clone(), *f);
                }
            }
        }
        std::sync::Arc::new(out)
    }

    /// The jumpers solved between the solved clamps
    /// ([`crate::jumper::solve_jumpers_memo`]), each in its case
    /// ([`Cased::jumper`]).
    pub(crate) fn solve_jumpers(
        &self,
        line: &Line,
        library: &ohl_cables::Library,
        shapes: &[SectionShape],
        loads: &JumperLoadMap,
        memo: Option<&crate::incremental::JumperMemo>,
    ) -> Vec<Result<crate::jumper::JumperShape, LineError>> {
        if self.own.is_none() {
            return crate::jumper::solve_jumpers_memo(
                line,
                library,
                self.base,
                shapes,
                loads,
                memo,
                crate::jumper::WindPath::default(),
            );
        }
        let cases: Vec<&WeatherCase> = line.jumpers.iter().map(|j| self.jumper(line, j)).collect();
        let mut out: Vec<Option<Result<crate::jumper::JumperShape, LineError>>> =
            (0..line.jumpers.len()).map(|_| None).collect();
        let mut done: Vec<&WeatherCase> = Vec::new();
        for &c in &cases {
            if done.contains(&c) {
                continue;
            }
            done.push(c);
            let solved = crate::jumper::solve_jumpers_memo(
                line,
                library,
                c,
                shapes,
                loads,
                None,
                crate::jumper::WindPath::default(),
            );
            for (k, r) in solved.into_iter().enumerate() {
                if cases.get(k) == Some(&c) {
                    out[k] = Some(r);
                }
            }
        }
        out.into_iter()
            .map(|r| r.unwrap_or_else(|| Err(LineError::Invalid("jumper not solved".to_owned()))))
            .collect()
    }
}

/// The cases of a section's spans, borrowed (the solver's view of
/// [`SpanCases`], or one case for all), with the section's local winds
/// ([`LocalWinds`]) and a broken span.
#[derive(Clone, Copy)]
struct Cases<'a> {
    base: &'a WeatherCase,
    own: Option<&'a std::collections::BTreeMap<usize, WeatherCase>>,
    /// The factor on the wind on the strings at each point of the
    /// section (none: 1 everywhere).
    points: Option<&'a [f64]>,
    /// The spans' cases a section in the blocks rolls in (none: the
    /// section's case): the local winds only, not the spans' own cases.
    rolling: Option<&'a std::collections::BTreeMap<usize, WeatherCase>>,
    /// The spans whose wire is gone (a broken wire, roadmap O9; several
    /// broken together, 2026-11-03): no element there, their clamps held
    /// by their strings alone.
    broken: &'a [usize],
    /// The spans where some subconductors of the bundle are broken
    /// (roadmap O22 item 7, 2026-11-11), each with the share of the
    /// bundle left, (n − k)/n, and the share of the bundle's weight and
    /// loads per metre the span carries: the span keeps its element with
    /// the share left of the stiffness, and of the weight and loads either
    /// that same share (the broken ones gone from the span) or the whole
    /// bundle's, 1 (the broken ones hanging in the spacers of the wires
    /// left, 2026-11-25: [`Break::hanging`]).
    partial: &'a [(usize, f64, f64)],
    /// The line's direction at the spans and points, for the cases with
    /// a wind at an angle (none: every case across, or not yet known).
    wind: Option<&'a WireWind>,
    /// A load case's added weight per span, N per metre of each
    /// subconductor as cut ([`crate::CaseSpan::weight`], 2026-11-29; none:
    /// none). Not in the rolling.
    weights: Option<&'a std::collections::BTreeMap<usize, f64>>,
}

impl<'a> Cases<'a> {
    /// One case for every span.
    fn one(case: &'a WeatherCase) -> Self {
        Self {
            base: case,
            own: None,
            points: None,
            rolling: None,
            broken: &[],
            partial: &[],
            wind: None,
            weights: None,
        }
    }

    /// Whether a case of it has a wind at an angle (the section's, a
    /// span's own, the rolling's).
    fn any_oblique(&self) -> bool {
        self.base.oblique().is_some()
            || self
                .own
                .into_iter()
                .chain(self.rolling)
                .flat_map(|m| m.values())
                .any(|c| c.oblique().is_some())
    }

    /// The wind at an angle on span `s` in its case (none: the across
    /// rule).
    fn span_wind(&self, s: usize) -> Option<PlaceWind> {
        self.wind?.span(self.of(s), s)
    }

    /// The wind at an angle of the section's case at point `k` (none: the
    /// across rule).
    fn point_wind(&self, k: usize) -> Option<PlaceWind> {
        self.wind?.point(self.base, k)
    }

    fn of_spans(cases: &'a SpanCases) -> Self {
        Self {
            own: Some(&cases.spans),
            ..Self::one(&cases.base)
        }
    }

    /// The case of span `s`.
    fn of(&self, s: usize) -> &'a WeatherCase {
        self.own.and_then(|m| m.get(&s)).unwrap_or(self.base)
    }

    /// The factor on the wind on the strings at point `k`.
    fn at_point(&self, k: usize) -> f64 {
        self.points.and_then(|p| p.get(k)).copied().unwrap_or(1.0)
    }

    /// The cases the section rolls in: the section's case in every span,
    /// each times its local wind.
    fn for_rolling(&self) -> Self {
        Self {
            own: self.rolling,
            rolling: self.rolling,
            broken: &[],
            partial: &[],
            weights: None,
            ..*self
        }
    }

    /// A load case's added weight on span `s`, N/m of each subconductor
    /// (none: none).
    fn weight(&self, s: usize) -> Option<f64> {
        self.weights
            .and_then(|w| w.get(&s))
            .copied()
            .filter(|w| *w != 0.0)
    }

    /// Whether span `s` is a broken one.
    fn is_broken(&self, s: usize) -> bool {
        self.broken.contains(&s)
    }

    /// The share of the bundle left in span `s`: 1, or (n − k)/n where k
    /// of its n subconductors are broken.
    fn remaining(&self, s: usize) -> f64 {
        self.partial
            .iter()
            .find(|(span, _, _)| *span == s)
            .map_or(1.0, |(_, share, _)| *share)
    }

    /// The share of the bundle's weight, ice and wind span `s` carries: 1,
    /// or with subconductors broken the share left (the broken ones gone)
    /// or 1 (hanging in the spacers of the wires left, [`Break::hanging`]).
    fn carried(&self, s: usize) -> f64 {
        self.partial
            .iter()
            .find(|(span, _, _)| *span == s)
            .map_or(1.0, |(_, _, carried)| *carried)
    }
}

/// A section's local winds in a weather case ([`Section::wind_factors`],
/// roadmap O15): each span's case with its wind times the span's factor
/// (over its own case where it has one), the case of every span a
/// section in the blocks rolls in, and the factor on the strings' wind at
/// each point — the larger of its two spans' (conservative: the string
/// swings at least as far as with either).
struct LocalWinds {
    spans: std::collections::BTreeMap<usize, WeatherCase>,
    rolling: std::collections::BTreeMap<usize, WeatherCase>,
    points: Vec<f64>,
    /// A load case's added weight per span ([`crate::CaseSpan::weight`]).
    weights: std::collections::BTreeMap<usize, f64>,
}

impl LocalWinds {
    /// None when no span has a factor other than 1 and no load case gives
    /// a span its own weather (the section solved as before, bit for
    /// bit).
    fn of(section: &Section, cable: &Cable, cases: Cases<'_>) -> Option<Self> {
        if !section.has_local_wind() && !section.has_local_ice() && section.case_spans.is_empty() {
            return None;
        }
        let n = section.points.len().saturating_sub(1);
        // Each span's wind and ice times its factors (local ice, decided
        // 2026-11-03).
        let local = |c: &WeatherCase, s: usize| {
            c.with_wind_factor(section.wind_factor(s))
                .with_ice_factor(section.ice_factor(s))
        };
        // A load case's own weather on a span (decided 2026-11-29): its
        // wind and ice load times the case's factors over the local ones,
        // as a span's own case (clipped in: not in the rolling).
        let own = |c: &WeatherCase, s: usize| {
            let l = local(c, s);
            match section.case_span(s) {
                Some(x) => l
                    .with_wind_factor(x.wind)
                    .with_ice_load_factor(x.ice, cable.diameter),
                None => l,
            }
        };
        let points = if section.case_spans.is_empty() {
            (0..section.points.len())
                .map(|k| section.wind_factor_at_point(k))
                .collect()
        } else {
            // The strings at a point take the larger of its two spans'
            // wind (conservative: they swing at least as far as with
            // either), a load case's factors included.
            (0..section.points.len())
                .map(|k| {
                    [k.checked_sub(1), (k < n).then_some(k)]
                        .into_iter()
                        .flatten()
                        .map(|s| section.solve_wind_factor(s))
                        .reduce(f64::max)
                        .unwrap_or(1.0)
                })
                .collect()
        };
        Some(Self {
            spans: (0..n).map(|s| (s, own(cases.of(s), s))).collect(),
            rolling: (0..n).map(|s| (s, local(cases.base, s))).collect(),
            points,
            weights: section
                .case_spans
                .iter()
                .filter(|c| c.weight != 0.0)
                .map(|c| (c.span, c.weight))
                .collect(),
        })
    }

    /// `cases` with the local winds.
    fn apply<'a>(&'a self, cases: Cases<'a>) -> Cases<'a> {
        Cases {
            own: Some(&self.spans),
            points: Some(&self.points),
            rolling: Some(&self.rolling),
            weights: (!self.weights.is_empty()).then_some(&self.weights),
            ..cases
        }
    }
}

/// Stringing reference of a section: clamp positions and unstressed lengths
/// at a reference temperature.
#[derive(Clone)]
struct Reference {
    clamps: Vec<Vector3<f64>>,
    lengths: Vec<f64>,
    temperature: f64,
    /// Each span's own weight per unit of its reference length, relative
    /// to the cable's weight per metre: 1 as cut at stringing; less where
    /// the length grew without adding weight (a permanent stretch, the
    /// stress-strain curves' strain, the core alone past the transition).
    /// The elements carry the cable's weight times this over their thermal
    /// factor: a span weighs the same hot or cold (decision
    /// 2026-10-21).
    weight_scale: Vec<f64>,
    /// Per what metre the elements carry the ice and wind (the line's
    /// [`crate::SolverOptions::loads_per`]; set where a weather case is
    /// solved, irrelevant in still air).
    loads_per: crate::LoadsPer,
    /// How a section in the blocks rolls (the line's
    /// [`crate::SolverOptions::blocks`]; set where a section is solved).
    blocks: crate::InTheBlocks,
}

impl Reference {
    /// Every span's reference length times `factor(s)`, adding no weight.
    fn lengthen(&mut self, factor: impl Fn(usize) -> f64) {
        for (s, (l, w)) in self
            .lengths
            .iter_mut()
            .zip(&mut self.weight_scale)
            .enumerate()
        {
            let k = factor(s);
            *l *= k;
            *w /= k;
        }
    }
}

/// [`span_load`] with the cable's own weight per metre scaled by `scale`
/// (ice and wind as they are): the load per unit of an element's
/// unstressed length when that length is longer than the cable as cut by
/// \\( 1/\text{scale} \\) without adding weight (thermal strain, creep,
/// set), so the span keeps its weight.
fn span_load_scaled(
    case: &WeatherCase,
    cable: &Cable,
    d: Vector3<f64>,
    scale: f64,
) -> Vector3<f64> {
    span_load(case, cable, d) + Vector3::new(0.0, 0.0, cable.weight().si() * (1.0 - scale))
}

/// [`span_load_scaled`] split as the finite elements carry it: per unit of
/// an element's unstressed length the cable's own weight times `scale`;
/// per metre of the stretched (real) wire the ice and wind (decision
/// 2026-10-21: they act on the conductor as it is, longer by its elastic
/// strain; [`ohl_wirefe::CableElement::stretched_load`]). With `per`
/// [`crate::LoadsPer::Unstretched`] (the solver option, decision
/// 2026-10-21) the ice and wind too per unit of unstressed length, as
/// before: none per stretched metre.
///
/// `wind`: the span's wind at an angle ([`oblique_span_load`]); none: the
/// across rule ([`span_load`]).
fn span_loads_split(
    case: &WeatherCase,
    cable: &Cable,
    d: Vector3<f64>,
    scale: f64,
    per: crate::LoadsPer,
    wind: Option<PlaceWind>,
) -> (Vector3<f64>, Vector3<f64>) {
    let w = cable.weight().si();
    let own = Vector3::new(0.0, 0.0, -w * scale);
    let ice_wind = match wind {
        Some(pw) => oblique_span_load(case, cable, d, &pw),
        None => span_load(case, cable, d),
    } + Vector3::new(0.0, 0.0, w);
    match per {
        crate::LoadsPer::Stretched => (own, ice_wind),
        crate::LoadsPer::Unstretched => (own + ice_wind, Vector3::zeros()),
    }
}

/// A node of a holder: fixed (on the structure, or another section's
/// clamp held where given) or free (a wire point on strings).
#[derive(Clone, Copy, PartialEq, Debug)]
enum At {
    Fixed(usize),
    Free(usize),
}

/// One string of a holder (weight and wind area per subconductor).
#[derive(Clone, Debug)]
struct Member {
    label: String,
    top: At,
    bottom: At,
    length: f64,
    weight: f64,
    wind_area: f64,
    stiffness: f64,
    /// Compression it may take, N (the whole bundle's); none: tension only.
    compression: Option<f64>,
    /// Its limits (reported, not checked).
    limits: crate::StringLimits,
    /// A dead end (a tension string).
    strain: bool,
    /// Its structure's orientation, degrees (for its swing).
    orientation_deg: f64,
    /// A hinged post.
    hinged_post: bool,
}

/// The shape of a holder, for the passes that treat the usual ones as
/// they always were (`settled`, `plumb`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape {
    /// The wire fixed to the structure.
    Fixed,
    /// One string from the structure hanging below it, in the middle of the
    /// section.
    Suspension,
    /// One string from the structure, otherwise (a strain assembly).
    Strain,
    /// Two strings from the structure to the clamp, in the middle.
    VString,
    /// A **pivoting post** in the middle (decided 2026-11-15): a hinged post
    /// and its brace(s) from the structure to the clamp, their bases on one
    /// line — the axis it turns about freely, nothing in the assembly
    /// holding it there (one brace, or braces whose bases line up with the
    /// post's). The wire clamped at its top holds it ([`settled`]).
    Pivot,
    /// A fixed post whose top gives way (2026-12-28,
    /// [`mod@crate::post::deflection`]): the clamp free on three long members
    /// to points of the structure far off, its springs across it and along
    /// it ([`on_post_springs`]).
    Post,
    /// Anything else.
    General,
}

/// What holds the wire at one point of a section: the strings of its
/// wire point's assembly between fixed and free nodes.
#[derive(Clone, Debug)]
struct Holder {
    /// Fixed nodes: label, position, and for another section's clamp held
    /// where given (not on the structure), its set.
    fixed: Vec<(String, Vector3<f64>, Option<u32>)>,
    /// Free nodes: label, position given, load on it (another section's
    /// pull on its clamp, per subconductor).
    free: Vec<(String, Vector3<f64>, Vector3<f64>)>,
    clamp: At,
    members: Vec<Member>,
    shape: Shape,
    /// A strain assembly without a weight: weighed from where it is given.
    estimate: bool,
    /// This section reports the loads on the structure points (another
    /// section sharing the assembly comes first otherwise), and solves the
    /// assembly when coupled.
    reports: bool,
    /// Other sections end on the assembly too.
    shared: bool,
    /// A pivoting post's hinge friction, N·m per subconductor (none:
    /// frictionless; [`with_hinge_friction`]).
    friction: Option<f64>,
}

impl Holder {
    fn position(&self, at: At) -> Vector3<f64> {
        match at {
            At::Fixed(i) => self.fixed[i].1,
            At::Free(i) => self.free[i].1,
        }
    }

    /// The single string of a suspension or strain holder.
    fn single(&self) -> Option<&Member> {
        match self.members.as_slice() {
            [m] => Some(m),
            _ => None,
        }
    }
}

/// The holders of a section's points (weights and wind areas per
/// subconductor).
fn holders_of(line: &Line, section: &Section) -> Result<Vec<Holder>, LineError> {
    let n = section.points.len();
    let bundle = f64::from(section.bundle.max(1));
    let invalid = |m: String| LineError::Invalid(format!("section {}: {m}", section.id));
    let holders: Vec<Holder> = section
        .points
        .iter()
        .enumerate()
        .map(|(k, point)| {
            let structure = line
                .structure(&point.structure)
                .ok_or_else(|| invalid(format!("no structure {}", point.structure)))?;
            let wire = structure.wire_at_set(point.set).ok_or_else(|| {
                invalid(format!(
                    "no wire point with set {} on {}",
                    point.set, point.structure
                ))
            })?;
            let middle = k > 0 && k < n - 1;
            // A wire point a post holds is fixed where the post puts it;
            // its load is the post's base's (labelled so, at the post's top:
            // the structure analysis takes the moment of its length).
            let component = structure.moving_component(&wire.label);
            let moving = component.strings.iter().map(|&i| &structure.strings[i]);
            for x in moving.chain(structure.strings_to(&wire.label)) {
                x.check_assembly(&structure.id).map_err(invalid)?;
            }
            if component.strings.is_empty() {
                if let Some(post) = structure.post_at(&wire.label)
                    && let Some(Ok(spring)) =
                        crate::post::deflection::of_post(line, structure, post)
                {
                    return Ok(on_post_springs(post, wire, &spring, bundle));
                }
                let label = structure
                    .post_at(&wire.label)
                    .map_or_else(|| wire.label.clone(), |p| p.top.clone());
                return Ok(Holder {
                    fixed: vec![(label, v(wire.position), None)],
                    free: Vec::new(),
                    clamp: At::Fixed(0),
                    members: Vec::new(),
                    shape: Shape::Fixed,
                    estimate: false,
                    reports: true,
                    shared: false,
                    friction: None,
                });
            }
            // Other sections' clamps in the assembly are held where given.
            let mut fixed: Vec<(String, Vector3<f64>, Option<u32>)> = Vec::new();
            let mut free: Vec<(String, Vector3<f64>, Vector3<f64>)> = Vec::new();
            let mut shares = false;
            // (Only where a section does end: a wire point with a set no
            // section uses is free like any other.)
            let used = |set: u32| {
                line.sections.iter().any(|s| {
                    s.points
                        .iter()
                        .any(|q| q.structure == structure.id && q.set == set)
                })
            };
            for &w in &component.wires {
                let x = &structure.wires[w];
                if x.label != wire.label && x.set.is_some_and(used) {
                    fixed.push((x.label.clone(), v(x.position), x.set));
                    shares = true;
                } else {
                    // A counterweight hanging at it (per subconductor).
                    let hanging = Vector3::new(0.0, 0.0, -x.weight / bundle);
                    free.push((x.label.clone(), v(x.position), hanging));
                }
            }
            let mut at = |label: &str| -> Result<At, LineError> {
                if let Some(i) = free.iter().position(|f| f.0 == label) {
                    return Ok(At::Free(i));
                }
                if let Some(i) = fixed.iter().position(|f| f.0 == label) {
                    return Ok(At::Fixed(i));
                }
                let q = structure
                    .point(label)
                    .ok_or_else(|| invalid(format!("no point {label} on {}", structure.id)))?;
                fixed.push((q.label.clone(), v(q.position), None));
                Ok(At::Fixed(fixed.len() - 1))
            };
            let mut members = Vec::new();
            for &i in &component.strings {
                let st = &structure.strings[i];
                let (top, bottom) = (at(&st.top)?, at(&st.wire)?);
                members.push((st, top, bottom));
            }
            let clamp = At::Free(
                free.iter()
                    .position(|f| f.0 == wire.label)
                    .expect("the wire point is free"),
            );
            let mut members: Vec<Member> = members
                .into_iter()
                .map(|(st, top, bottom)| Member {
                    label: st.label.clone(),
                    top,
                    bottom,
                    length: structure.string_length(st).unwrap_or(0.0),
                    weight: st.weight / bundle,
                    wind_area: st.wind_area / bundle,
                    stiffness: st.stiffness.unwrap_or(line.defaults.insulator_stiffness),
                    // A hinged (braced) post pushes as well as pulls: a
                    // member both ways, flagged beyond its rating only.
                    compression: st
                        .compression
                        .or((st.post && st.hinged).then_some(f64::INFINITY)),
                    limits: st.limits(),
                    strain: st.strain,
                    orientation_deg: structure.orientation_deg,
                    hinged_post: st.post && st.hinged,
                })
                .collect();
            let from_structure = |m: &Member| matches!(m.top, At::Fixed(i) if fixed[i].2.is_none());
            // A hinged post whose members all stand on the structure and
            // hold the clamp, their bases on one line: it turns about that
            // line freely (2026-11-15).
            let pivots = middle
                && members.len() >= 2
                && members.iter().any(|m| {
                    structure
                        .string(&m.label)
                        .is_some_and(|s| s.post && s.hinged)
                })
                && members
                    .iter()
                    .all(|m| from_structure(m) && m.bottom == clamp)
                && {
                    let tops: Vec<Vector3<f64>> = members
                        .iter()
                        .map(|m| match m.top {
                            At::Fixed(i) => fixed[i].1,
                            At::Free(i) => free[i].1,
                        })
                        .collect();
                    pivot_axis(&tops).is_some()
                };
            let shape = match members.as_slice() {
                _ if pivots => Shape::Pivot,
                [m] if from_structure(m) && m.bottom == clamp => {
                    let top = match m.top {
                        At::Fixed(i) => fixed[i].1,
                        At::Free(_) => unreachable!(),
                    };
                    // Flagged a dead end (strain): a tension string even
                    // where the wire runs on.
                    let flagged = structure.string(&m.label).is_some_and(|s| s.strain);
                    if middle && !flagged && is_suspension(top, v(wire.position)) {
                        Shape::Suspension
                    } else {
                        Shape::Strain
                    }
                }
                [a, b]
                    if middle
                        && from_structure(a)
                        && from_structure(b)
                        && a.bottom == clamp
                        && b.bottom == clamp =>
                {
                    Shape::VString
                }
                _ => Shape::General,
            };
            // Dead ends as solved: flagged, a lone string treated as one,
            // or a string holding the clamp at a section's end (a TAK's
            // suspension string, its bottom the node, is not).
            for m in &mut members {
                m.strain |= shape == Shape::Strain || (!middle && m.bottom == clamp);
            }
            // A strain assembly given only as geometry, without a weight,
            // would line up with its conductor and lose the droop the data
            // shows (freed without weights, a 930-span comparison got worse:
            // median 1.1 → 4.2 cm): its weight is estimated from where the
            // data puts it. Without a weight is a resolved weight of 0, from
            // its own data or from an insulator giving 0 N, whether or not
            // it names one (2026-10-21: linked to 0 N catalogue entries, a
            // real line's strain strings lost the estimate, median sag
            // differences 0.7–2.4 cm → 2–9 cm); an insulator with a real
            // weight gives it.
            let estimate = shape == Shape::Strain && {
                let st = structure
                    .string(&members[0].label)
                    .expect("the holder's string");
                !st.strain && st.weight == 0.0
            };
            // A shared assembly's loads go with the first section through it
            // (solved together, with the one solving it: `Coupling::solvers`).
            let reports = !shares || {
                let sets: Vec<u32> = component
                    .wires
                    .iter()
                    .filter_map(|&w| structure.wires[w].set)
                    .collect();
                let first = line.sections.iter().find(|x| {
                    x.points
                        .iter()
                        .any(|q| q.structure == structure.id && sets.contains(&q.set))
                });
                first.is_none_or(|x| x.id == section.id)
            };
            // A pivoting post's hinge friction (decided 2026-11-15), per
            // subconductor as the model's loads.
            let friction = (shape == Shape::Pivot)
                .then(|| {
                    members.iter().find_map(|m| {
                        structure
                            .string(&m.label)
                            .filter(|s| s.post && s.hinged)
                            .and_then(|s| s.hinge_friction_nm)
                    })
                })
                .flatten()
                .map(|f| f / bundle);
            Ok(Holder {
                fixed,
                free,
                clamp,
                members,
                shape,
                estimate,
                reports,
                shared: shares,
                friction,
            })
        })
        .collect::<Result<_, _>>()?;
    // A place far away is no span ([`crate::LONGEST_SPAN`]).
    for (w, p) in holders.windows(2).zip(section.points.windows(2)) {
        let long = (plumb(&w[1]) - plumb(&w[0])).xy().norm();
        if long > crate::LONGEST_SPAN {
            return Err(invalid(format!(
                "{} and {} are {:.0} km apart: check the coordinates of both (east and north \
                 swapped?)",
                p[0].structure,
                p[1].structure,
                long / 1000.0
            )));
        }
    }
    Ok(holders)
}

/// How far the members standing for a post's springs reach, m: so long that
/// they keep their direction while the top moves (its force across turned by
/// u / 10 km).
const SPRING_REACH: f64 = 10_000.0;

/// The holder of a wire at the top of `post` that gives way as `spring` (per
/// subconductor of `bundle`): its clamp free, on one member along each of the
/// spring's axes without weight or wind, both ways, their far ends the
/// structure's, labelled with the post's base. Reported as one support at the
/// top ([`post_support`]).
fn on_post_springs(
    post: &crate::InsulatorString,
    wire: &crate::WirePoint,
    spring: &crate::post::deflection::Spring,
    bundle: f64,
) -> Holder {
    let top = v(wire.position);
    let [a, b] = spring.across_axes();
    let axes = [
        (a, spring.across),
        (b, spring.across),
        (v(spring.axis), spring.along),
    ];
    Holder {
        fixed: axes
            .iter()
            .map(|(d, _)| (post.top.clone(), top - d * SPRING_REACH, None))
            .collect(),
        free: vec![(wire.label.clone(), top, Vector3::zeros())],
        clamp: At::Free(0),
        members: axes
            .iter()
            .enumerate()
            .map(|(i, (_, k))| Member {
                label: post.label.clone(),
                top: At::Fixed(i),
                bottom: At::Free(0),
                length: SPRING_REACH,
                weight: 0.0,
                wind_area: 0.0,
                stiffness: k * SPRING_REACH / bundle,
                compression: Some(f64::INFINITY),
                limits: crate::StringLimits::default(),
                strain: false,
                orientation_deg: 0.0,
                hinged_post: false,
            })
            .collect(),
        shape: Shape::Post,
        estimate: false,
        reports: true,
        shared: false,
        friction: None,
    }
}

/// The load of a wire on a post that gives way, from its springs' (`loads`):
/// one support at the top as drawn, labelled with the base as a rigid post's,
/// with the moment of its force where the top moved to (`now`).
fn post_support(holder: &Holder, now: Vector3<f64>, loads: &[Support]) -> Vec<Support> {
    let given = holder.position(holder.clamp);
    let force: Vector3<f64> = loads.iter().map(|s| v(s.force)).sum();
    vec![Support {
        label: holder.fixed[0].0.clone(),
        at: p(given),
        force: p(force),
        moment: p((now - given).cross(&force)),
    }]
}

/// The holders as coupled: where the section solves a shared assembly
/// (`coupling.solvers` says which does, else the first through it), other
/// sections' clamps in it freed and pulled as `coupling.pulls` gives (the
/// whole bundle's pull of those wires on their clamp; without one, held
/// where given); where another section solves it, the clamp held where
/// `coupling.held` puts it.
fn pulled(layout: &[Holder], section: &Section, coupling: &Coupling) -> Vec<Holder> {
    let bundle = f64::from(section.bundle.max(1));
    layout
        .iter()
        .zip(&section.points)
        .map(|(h, point)| {
            let reports = match coupling.solvers.get(point) {
                Some(id) if h.shared => *id == section.id,
                _ => h.reports,
            };
            if h.shared
                && !reports
                && let Some(at) = coupling.held.get(point)
            {
                return Holder {
                    fixed: vec![(h.free[0].0.clone(), v(*at), Some(point.set))],
                    free: Vec::new(),
                    clamp: At::Fixed(0),
                    members: Vec::new(),
                    shape: Shape::Fixed,
                    estimate: false,
                    reports: false,
                    shared: true,
                    friction: None,
                };
            }
            let freed: Vec<(usize, Vector3<f64>)> = h
                .fixed
                .iter()
                .enumerate()
                .filter_map(|(i, (_, _, other))| {
                    let set = (*other)?;
                    let pull = coupling
                        .pulls
                        .get(&crate::SectionPoint::new(point.structure.clone(), set))?;
                    Some((i, v(*pull) / bundle))
                })
                .collect();
            if freed.is_empty() {
                return Holder {
                    reports,
                    ..h.clone()
                };
            }
            let mut out = Holder {
                reports,
                ..h.clone()
            };
            out.fixed.clear();
            let mut map_fixed = Vec::new();
            for (i, f) in h.fixed.iter().enumerate() {
                match freed.iter().find(|(j, _)| *j == i) {
                    Some((_, load)) => {
                        out.free.push((f.0.clone(), f.1, *load));
                        map_fixed.push(At::Free(out.free.len() - 1));
                    }
                    None => {
                        out.fixed.push(f.clone());
                        map_fixed.push(At::Fixed(out.fixed.len() - 1));
                    }
                }
            }
            let remap = |at: At| match at {
                At::Fixed(i) => map_fixed[i],
                free => free,
            };
            out.clamp = remap(h.clamp);
            for m in &mut out.members {
                m.top = remap(m.top);
                m.bottom = remap(m.bottom);
            }
            out
        })
        .collect()
}

/// How a section sharing assemblies with others is solved with them
/// ([`solve_coupled`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Coupling {
    /// The other sections' wires' pull on their clamps (the whole bundle's),
    /// by section point: on the assemblies this section solves.
    pub pulls: std::collections::BTreeMap<crate::SectionPoint, Point>,
    /// Where this section's clamps are held, by section point: on the
    /// assemblies another section solves.
    pub held: std::collections::BTreeMap<crate::SectionPoint, Point>,
    /// The section solving each shared assembly (its id), by the section
    /// points on it; an assembly not listed: the first section through it
    /// in the line's order.
    pub solvers: std::collections::BTreeMap<crate::SectionPoint, String>,
    /// The jumpers' load on clamps in the weather case, by section point
    /// (the whole bundle's, N, a force; [`crate::jumper::end_loads`], as
    /// the line's [`crate::JumperLoads`] says). None: from the jumpers,
    /// each taken as of this section's cable.
    pub jumpers: Option<JumperLoadMap>,
    /// The spacers this section holds as bars to fixed points (the other
    /// sections' span points), and the spacers' forces on its span points
    /// ([`solve_spacer_group`]).
    pub spacers: SpacerCoupling,
    /// The structure points holding it moved by these displacements
    /// (line axes, m; by structure and label), measured from the
    /// structures as strung: the structures' deflection (calculation
    /// levels 3 and 4, in active development). Empty: as given (the solve
    /// unchanged bit for bit).
    pub moved: PointMoves,
    /// The moves are the whole displacement from the structures as strung
    /// (the coupled solve of calculation levels 3 and 4): the line's
    /// reference state is not added ([`mod@crate::reference`]). False (the
    /// default): a reference state in use moves the points too.
    pub strung: bool,
    /// Also find its stiffness at those points
    /// ([`SectionShape::support_stiffness`]).
    pub stiffness: bool,
}

/// The spacers on a section in a pass of [`solve_spacer_group`] (the
/// whole bundle's values; the model of one subconductor takes its share).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpacerCoupling {
    /// The spacers it holds.
    pub holds: Vec<SpacerHold>,
    /// The force on each of its span points, by label, N.
    pub pulls: std::collections::BTreeMap<String, Point>,
}

/// A spacer held by a section: a bar from its span point `point` to a
/// fixed point `at` (the other end, where the other section puts it).
#[derive(Debug, Clone, PartialEq)]
pub struct SpacerHold {
    /// The spacer's id.
    pub id: String,
    /// The span point it is clamped at on this section.
    pub point: String,
    /// The other end.
    pub at: Point,
    /// Unstressed length, m.
    pub length: f64,
    /// Axial stiffness EA, N.
    pub stiffness: f64,
    /// It takes no compression.
    pub tension_only: bool,
    /// Its weight, N (half lands on this section's point).
    pub weight: f64,
    /// The wind on this end, N.
    pub wind: Point,
    /// The compression it may take, N (beyond: flagged).
    pub compression: Option<f64>,
}

/// A spacer as solved (reported by the section holding it).
#[derive(Debug, Clone, PartialEq)]
pub struct SpacerState {
    /// The spacer's id.
    pub id: String,
    /// Its ends: on this section, and the other.
    pub ends: [Point; 2],
    /// Axial force, N (tension positive; the whole bundle's).
    pub force: f64,
    /// The force it exerts on the other end, N.
    pub on_other: Point,
    /// Slack (tension only, pushed together).
    pub slack: bool,
    /// Beyond the compression it may take.
    pub over: bool,
}

/// The spacers in one subconductor's model (the share of each).
#[derive(Debug, Clone, Default)]
struct Extras {
    holds: Vec<SpacerHold>,
    pulls: Vec<(String, Vector3<f64>)>,
}

impl Extras {
    /// A section's share (`bundle` subconductors) of its spacers.
    fn of(spacers: &SpacerCoupling, bundle: f64) -> Self {
        Self {
            holds: spacers
                .holds
                .iter()
                .map(|h| SpacerHold {
                    stiffness: h.stiffness / bundle,
                    weight: h.weight / bundle,
                    wind: [0, 1, 2].map(|c| h.wind[c] / bundle),
                    ..h.clone()
                })
                .collect(),
            pulls: spacers
                .pulls
                .iter()
                .map(|(l, f)| (l.clone(), v(*f) / bundle))
                .collect(),
        }
    }
}

/// The line the members of an assembly turn about, from their tops (on the
/// structure): a point on it and its direction (unit), where every top lies
/// on the line through the two farthest apart (within 1 µm); none
/// otherwise (they hold the clamp in every direction) or where they meet in
/// one point.
pub(crate) fn pivot_axis(tops: &[Vector3<f64>]) -> Option<(Vector3<f64>, Vector3<f64>)> {
    let mut far = (0.0, 0, 0);
    for (i, a) in tops.iter().enumerate() {
        for (j, b) in tops.iter().enumerate().skip(i + 1) {
            let d = (b - a).norm();
            if d > far.0 {
                far = (d, i, j);
            }
        }
    }
    if far.0 < 1e-6 {
        return None;
    }
    let (origin, axis) = (tops[far.1], (tops[far.2] - tops[far.1]) / far.0);
    tops.iter()
        .all(|t| {
            let r = t - origin;
            (r - axis * r.dot(&axis)).norm() < 1e-6
        })
        .then_some((origin, axis))
}

/// A pivoting post's clamp ([`Shape::Pivot`]) turned about its axis back to
/// where the post is given to point, keeping its distance from the axis and
/// its place along it as solved (`position`): how it is held while the
/// section's length is shared out in the blocks — the clamped wire, not
/// the assembly, holds it along its free direction, and it swings there in
/// the solve that follows.
fn pivot_back(holder: &Holder, position: Vector3<f64>) -> Vector3<f64> {
    let tops: Vec<Vector3<f64>> = holder
        .members
        .iter()
        .map(|m| holder.position(m.top))
        .collect();
    let Some((origin, axis)) = pivot_axis(&tops) else {
        return position;
    };
    let r = position - origin;
    let radial = r - axis * r.dot(&axis);
    let given = holder.position(holder.clamp) - origin;
    let towards = given - axis * given.dot(&axis);
    if towards.norm() < 1e-9 {
        return position;
    }
    origin + axis * r.dot(&axis) + towards.normalize() * radial.norm()
}

/// The clamp's position to start from: plumb below a suspension string's
/// top, else where it is given.
fn plumb(holder: &Holder) -> Vector3<f64> {
    match (holder.shape, holder.single()) {
        (Shape::Suspension, Some(m)) => holder.position(m.top) - Vector3::new(0.0, 0.0, m.length),
        _ => holder.position(holder.clamp),
    }
}

/// Builds the finite-element model of a section in a weather state.
#[allow(clippy::too_many_arguments)]
fn build(
    section: &Section,
    layout: &[Holder],
    reference: &Reference,
    cable: &Cable,
    cases: Cases<'_>,
    with_loads: bool,
    extras: &Extras,
) -> Result<Built, LineError> {
    let invalid = |m: String| LineError::Invalid(format!("section {}: {m}", section.id));
    let ea = cable.axial_stiffness().si();
    // The section's case: the wind on the strings.
    let case = cases.base;
    let gravity = Vector3::new(0.0, 0.0, -cable.weight().si());
    let n = layout.len();

    let mut model = Model::default();
    let mut clamps = Vec::with_capacity(n);
    let mut members = Vec::with_capacity(n);
    let mut supports = Vec::with_capacity(n);
    let mut frees = Vec::with_capacity(n);
    let mut on_structure: Vec<Vec<usize>> = Vec::with_capacity(n);
    let mut free_labels: Vec<Vec<(String, usize)>> = Vec::with_capacity(n);
    // A section end next to a broken span holds no wire.
    let dead: Vec<bool> = (0..n)
        .map(|k| {
            let back = k.checked_sub(1).is_none_or(|s| cases.is_broken(s));
            let ahead = k + 1 >= n || cases.is_broken(k);
            !cases.broken.is_empty() && back && ahead
        })
        .collect();
    for (k, holder) in layout.iter().enumerate() {
        if dead[k] {
            // Out of the model: a node where the clamp was, for the
            // indices (nothing joins it).
            model.nodes.push(Node::fixed(reference.clamps[k]));
            clamps.push(model.nodes.len() - 1);
            supports.push(Vec::new());
            frees.push(Vec::new());
            on_structure.push(Vec::new());
            free_labels.push(Vec::new());
            members.push(Vec::new());
            continue;
        }
        // Free nodes start where given, moved with the clamp to where the
        // reference puts it.
        let shift = reference.clamps[k] - holder.position(holder.clamp);
        let fixed_nodes: Vec<usize> = holder
            .fixed
            .iter()
            .map(|(_, position, _)| {
                model.nodes.push(Node::fixed(*position));
                model.nodes.len() - 1
            })
            .collect();
        let free_nodes: Vec<usize> = holder
            .free
            .iter()
            .map(|(_, position, load)| {
                let mut node = Node::free(position + shift);
                node.load = *load;
                model.nodes.push(node);
                model.nodes.len() - 1
            })
            .collect();
        let node = |at: At| match at {
            At::Fixed(i) => fixed_nodes[i],
            At::Free(i) => free_nodes[i],
        };
        clamps.push(node(holder.clamp));
        supports.push(
            holder
                .fixed
                .iter()
                .zip(&fixed_nodes)
                .filter(|((_, _, other), _)| other.is_none())
                .map(|((label, _, _), &i)| (label.clone(), i))
                .collect(),
        );
        frees.push(free_nodes.clone());
        on_structure.push(fixed_nodes.clone());
        // (A post's top is its clamp, no wire point of an assembly.)
        let inner = match holder.shape {
            Shape::Post => &[],
            _ => &holder.free[..],
        };
        free_labels.push(
            inner
                .iter()
                .zip(&free_nodes)
                .map(|((label, _, _), &i)| (label.clone(), i))
                .collect(),
        );
        members.push(
            holder
                .members
                .iter()
                .map(|m| {
                    model.trusses.push(TrussElement {
                        i: node(m.top),
                        j: node(m.bottom),
                        unstressed_length: m.length,
                        axial_stiffness: m.stiffness,
                        tension_only: m.compression.is_none(),
                        weight: m.weight,
                    });
                    (m.label.clone(), model.trusses.len() - 1)
                })
                .collect(),
        );
    }

    // Wind on the strings: half of each string's on each of its ends, across
    // the line there. The half of an end on the structure goes to that
    // support's force (2026-12-24: it was left out before, not on the safe
    // side); another section's clamp takes its half in that section's solve.
    let mut top_wind: Vec<(usize, Vector3<f64>)> = Vec::new();
    for (k, holder) in layout.iter().enumerate() {
        if case.wind_pressure.si() <= 0.0 {
            break;
        }
        if dead[k] {
            continue;
        }
        let along = reference.clamps[(k + 1).min(n - 1)] - reference.clamps[k.saturating_sub(1)];
        let horizontal = along.xy();
        if horizontal.norm() == 0.0 {
            continue;
        }
        let transverse = Vector3::new(-horizontal.y, horizontal.x, 0.0) / horizontal.norm();
        // The local wind at this point (1 without).
        let local = cases.at_point(k);
        // A wind at an angle: the full pressure along where it blows (the
        // string's one area; Conservative for an inclined string).
        let oblique = cases.point_wind(k);
        for m in holder.members.iter().filter(|m| m.wind_area > 0.0) {
            let push = match oblique {
                Some(w) => w.towards * (0.5 * case.wind_pressure.si() * local * m.wind_area),
                None => {
                    transverse
                        * (0.5
                            * case.wind_pressure.si()
                            * local
                            * m.wind_area
                            * case.wind_from.to_left())
                }
            };
            for end in [m.top, m.bottom] {
                match end {
                    At::Free(i) => model.nodes[frees[k][i]].load += push,
                    At::Fixed(i) if holder.fixed[i].2.is_none() => {
                        top_wind.push((on_structure[k][i], push));
                    }
                    At::Fixed(_) => {}
                }
            }
        }
    }

    // Cable elements, split at point loads, span points and the ends of
    // spread loads along the reference shape.
    let element_budget = default_element_budget();
    let mut span_points: Vec<(String, usize)> = Vec::new();
    let mut span_elements = Vec::with_capacity(n - 1);
    for s in 0..n - 1 {
        if cases.is_broken(s) {
            // The wire is gone: no element, the objects on it fall with
            // it; its clamps are held by their strings alone.
            span_elements.push(Vec::new());
            continue;
        }
        // The span's own case (the section's, unless it has its own).
        let case = cases.of(s);
        let thermal = (cable.thermal_expansion()
            * (case.temperature.celsius() - reference.temperature))
            .exp();
        let length = reference.lengths[s] * thermal;
        let d = reference.clamps[s + 1] - reference.clamps[s];
        // Per unit of the element's (thermally longer or shorter)
        // unstressed length: the own weight spread over it, the span's
        // total weight unchanged.
        let scale = reference.weight_scale[s] / thermal;
        // Ice and wind per metre of the stretched wire.
        let (load, stretched) = span_loads_split(
            case,
            cable,
            d,
            scale,
            reference.loads_per,
            cases.span_wind(s),
        );
        // Some subconductors broken here (roadmap O22 item 7): the model
        // is one subconductor's share of the bundle, so this span carries
        // the share left of the stiffness, and of the weight and of the ice
        // and wind either the same share (the broken ones gone) or the
        // whole bundle's (hanging in the spacers of the wires left,
        // 2026-11-25); its length as cut. The objects on it stay (carried
        // by the wires left).
        let (kept, carried) = (cases.remaining(s), cases.carried(s));
        let (ea, gravity) = (ea * kept, gravity * carried);
        let (load, stretched) = (load * carried, stretched * carried);
        let shape_props = CableProperties {
            unstressed_length: reference.lengths[s],
            axial_stiffness: ea,
            load: gravity,
        };
        // (place along the wire, force, span point it is) — the span
        // points, with the forces of their objects.
        let mut sites: Vec<(f64, Vector3<f64>, Option<String>)> = Vec::new();
        // Spread loads: (from, to along the wire, per metre).
        let mut spread: Vec<(f64, f64, Vector3<f64>)> = Vec::new();
        // A load case's added weight on the span (2026-11-29): spread over
        // the whole of it, per metre of the wire as cut (as its own
        // weight), each subconductor's (the model is one).
        if let Some(w) = cases.weight(s) {
            spread.push((
                0.0,
                f64::INFINITY,
                Vector3::new(0.0, 0.0, -w * scale * carried),
            ));
        }
        let mut shape = None;
        let here = section.span_points.iter().any(|p| p.span == s);
        if with_loads && here {
            let solved = shape_props
                .solve(d, None, &element_budget)
                .map_err(|e| invalid(format!("span {s}: {e}")))?;
            // The wind across the span, from the case's side; at an angle:
            // along where it blows (the object's area as given).
            let horizontal = d.xy();
            let left = if let Some(w) = cases.span_wind(s) {
                w.towards
            } else if horizontal.norm() > 0.0 {
                Vector3::new(-horizontal.y, horizontal.x, 0.0) / horizontal.norm()
                    * case.wind_from.to_left()
            } else {
                Vector3::zeros()
            };
            let along = |place: &crate::SpanPlace| {
                shape_props.arc_length_at_fraction(
                    d,
                    &solved,
                    place.fraction_of(d.xy().norm()).clamp(0.0, 1.0),
                )
            };
            let bundle = f64::from(section.bundle.max(1));
            // The objects' constant forces (roadmap O22 item 7): along the
            // span's chord in plan, ahead; across it, to the right looking
            // ahead — whatever the wind's side.
            let ahead = if horizontal.norm() > 0.0 {
                Vector3::new(horizontal.x, horizontal.y, 0.0) / horizontal.norm()
            } else {
                Vector3::zeros()
            };
            let right = Vector3::new(ahead.y, -ahead.x, 0.0);
            sites = section
                .span_points
                .iter()
                .filter(|p| p.span == s)
                .map(|p| {
                    let [down, across] = p.object.as_ref().map_or([0.0; 2], |o| {
                        // One on each subconductor when ticked.
                        o.bundle_forces(case, cable.diameter.si(), section.bundle)
                    });
                    let constant = p.object.as_ref().map_or(Vector3::zeros(), |o| {
                        right * o.force_across + ahead * o.force_along
                    });
                    (
                        along(&p.at),
                        // The model is one subconductor: its share.
                        (left * across - Vector3::new(0.0, 0.0, down) + constant) / bundle,
                        Some(p.label.clone()),
                    )
                })
                .collect();
            // Their ends are points (sites already).
            for l in section.spread_loads().iter().filter(|l| l.span == s) {
                let (a0, b0) = (along(&l.start), along(&l.end));
                let (from, to) = (a0.min(b0), a0.max(b0));
                // Per metre of the wire as cut, its share: a weight on the
                // wire, kept as the wire grows or shrinks (as its own).
                // (Of a span with subconductors broken: the share left, or
                // all of it with the broken ones hanging in the spacers.)
                spread.push((
                    from,
                    to,
                    Vector3::new(0.0, 0.0, -l.load / bundle * scale * carried),
                ));
            }
            sites.sort_by(|a, b| a.0.total_cmp(&b.0));
            shape = Some(solved);
        }
        // The spread loads on a piece of wire from `a` to `b` along it:
        // each by the share of the piece it covers.
        let spread_on = |a: f64, b: f64| {
            let mut extra = Vector3::zeros();
            for (from, to, q) in &spread {
                let overlap = (b.min(*to) - a.max(*from)).max(0.0);
                if b > a {
                    extra += q * (overlap / (b - a));
                }
            }
            extra
        };
        let mut elements = Vec::new();
        let (mut prev_node, mut prev_s) = (clamps[s], 0.0);
        for (s0, force, point) in sites {
            if s0 - prev_s < 1e-6 || s0 < LUMP_AT_CLAMP {
                // Coincident with the previous point, or next to the clamp:
                // add to that node.
                model.nodes[prev_node].load += force;
                if let Some(label) = point {
                    span_points.push((label, prev_node));
                }
                continue;
            }
            if reference.lengths[s] - s0 < LUMP_AT_CLAMP {
                // Next to the ahead clamp: on it.
                model.nodes[clamps[s + 1]].load += force;
                if let Some(label) = point {
                    span_points.push((label, clamps[s + 1]));
                }
                continue;
            }
            let node = model.nodes.len();
            let start =
                reference.clamps[s] + shape_props.point_at(d, shape.as_ref().expect("solved"), s0);
            let mut site = Node::free(start);
            site.load = force;
            model.nodes.push(site);
            if let Some(label) = point {
                span_points.push((label, node));
            }
            elements.push(model.cables.len());
            model.cables.push(CableElement {
                i: prev_node,
                j: node,
                properties: CableProperties {
                    unstressed_length: (s0 - prev_s) * thermal,
                    axial_stiffness: ea,
                    load: load + spread_on(prev_s, s0),
                },
                stretched_load: stretched,
            });
            (prev_node, prev_s) = (node, s0);
        }
        elements.push(model.cables.len());
        model.cables.push(CableElement {
            i: prev_node,
            j: clamps[s + 1],
            properties: CableProperties {
                unstressed_length: length - prev_s * thermal,
                axial_stiffness: ea,
                load: load + spread_on(prev_s, reference.lengths[s]),
            },
            stretched_load: stretched,
        });
        span_elements.push(elements);
    }
    let spacers = spacer_bars(&mut model, &span_points, extras, &invalid)?;
    Ok(Built {
        model,
        clamps,
        span_elements,
        members,
        supports,
        free: free_labels,
        top_wind,
        spacers,
        span_points,
        dead,
        hinges: vec![None; n],
    })
}

/// The spacers of `extras` in a model: the forces on span points, and the
/// bars to fixed points with their weight (half on each end) and the wind
/// on this end.
fn spacer_bars(
    model: &mut Model,
    span_points: &[(String, usize)],
    extras: &Extras,
    invalid: &dyn Fn(String) -> LineError,
) -> Result<Vec<(SpacerHold, usize, usize)>, LineError> {
    let node_of = |label: &str| {
        span_points
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, n)| *n)
            .ok_or_else(|| invalid(format!("span point {label} not on the wire")))
    };
    for (label, f) in &extras.pulls {
        let n = node_of(label)?;
        model.nodes[n].load += f;
    }
    let mut out = Vec::new();
    for h in &extras.holds {
        let n = node_of(&h.point)?;
        model.nodes[n].load += v(h.wind);
        let fixed = model.nodes.len();
        model.nodes.push(Node::fixed(v(h.at)));
        model.trusses.push(TrussElement {
            i: n,
            j: fixed,
            unstressed_length: h.length,
            axial_stiffness: h.stiffness,
            tension_only: h.tension_only,
            weight: h.weight,
        });
        out.push((h.clone(), model.trusses.len() - 1, fixed));
    }
    Ok(out)
}

/// Builds and solves a section model.
fn solve_built(
    section: &Section,
    layout: &[Holder],
    reference: &Reference,
    cable: &Cable,
    cases: Cases<'_>,
    budget: &Budget,
    loads: Option<&Extras>,
) -> Result<(Built, ohl_wirefe::Solution), LineError> {
    let none = Extras::default();
    let built = build(
        section,
        layout,
        reference,
        cable,
        cases,
        loads.is_some(),
        loads.unwrap_or(&none),
    )?;
    // A pivoting post with a hinge friction: stick and slip (2026-11-15);
    // without, one solve as before.
    if layout.iter().any(|h| h.friction.is_some()) {
        return with_hinge_friction(section, layout, built, budget);
    }
    let solution = built
        .model
        .solve(budget)
        .map_err(|e| LineError::Invalid(format!("section {}: {e}", section.id)))?;
    Ok((built, solution))
}

/// Weights of the strain assemblies given without one: in the stringing
/// state (still air at the stringing temperature) with those clamps held
/// where the data puts them, the weight W at which each member is in
/// equilibrium there, pinned at its top: the moment of the wires' pull F at
/// the clamp balances that of W at the member's middle,
/// \\( r \\times F + \\tfrac{r}{2} \\times (0, 0, -W) = 0 \\), r from top to
/// clamp (least squares; never below 0). Its unstressed length is the
/// data's less its stretch under that pull. Freed, the member stays where
/// the data puts it in that state and moves with the weather in the others.
///
/// Expected cost: one more stringing reference and one section solve
/// (a few ms); only for sections with such strings.
fn estimate_strain_weights(
    section: &Section,
    mut layout: Vec<Holder>,
    cable: &Cable,
    budget: &Budget,
) -> Result<(Vec<Holder>, Vec<Option<f64>>), LineError> {
    let mut estimated = vec![None; layout.len()];
    if !layout.iter().any(|h| h.estimate) {
        return Ok((layout, estimated));
    }
    // Those clamps held where the data puts them.
    let held: Vec<Holder> = layout
        .iter()
        .map(|h| {
            if h.estimate {
                Holder {
                    fixed: vec![(String::new(), h.position(h.clamp), Some(0))],
                    free: Vec::new(),
                    clamp: At::Fixed(0),
                    members: Vec::new(),
                    shape: Shape::Fixed,
                    estimate: false,
                    reports: false,
                    shared: false,
                    friction: None,
                }
            } else {
                h.clone()
            }
        })
        .collect();
    // The stringing state as given (every span at the stringing tension,
    // as before the sheave model: the data keep their meaning).
    let reference = reference(section, &held, cable, budget)?;
    let case = WeatherCase::still(
        "stringing",
        ohl_core::units::Temperature::from_celsius(reference.temperature),
    );
    let (built, solution) = solve_built(
        section,
        &held,
        &reference,
        cable,
        Cases::one(&case),
        budget,
        Some(&Extras::default()),
    )?;
    for (k, holder) in layout.iter_mut().enumerate() {
        if !holder.estimate {
            continue;
        }
        let (top, initial) = (
            holder.position(holder.members[0].top),
            holder.position(holder.clamp),
        );
        let member = &mut holder.members[0];
        // The wires' pull on the clamp: the support's reaction, reversed.
        let pull = -solution.reactions[built.clamps[k]];
        let r = initial - top;
        let moment = r.cross(&pull);
        let per_newton = (r / 2.0).cross(&Vector3::new(0.0, 0.0, -1.0));
        let norm = per_newton.norm_squared();
        member.weight = if norm > 0.0 {
            (-moment.dot(&per_newton) / norm).max(0.0)
        } else {
            0.0
        };
        // The data's length is the loaded one: unstressed, the member is
        // shorter by its stretch (5 mm on a 5 m string at 50 kN; left in,
        // the slack cut short tight spans' tension by up to 4 % on a real
        // line).
        let force = pull.dot(&r.normalize()) + member.weight / 2.0 * (-r.z / r.norm());
        member.length /= 1.0 + force.max(0.0) / member.stiffness;
        holder.estimate = false;
        estimated[k] = Some(member.weight * f64::from(section.bundle.max(1)));
    }
    Ok((layout, estimated))
}

/// The passes of the stringing reference's fixed point ([`reference`])
/// taken in any case, as before 2026-12-09.
const REFERENCE_PASSES: usize = 20;

/// The most passes of the stringing reference's fixed point: further
/// passes past [`REFERENCE_PASSES`] are taken only while the clamps move
/// less in each than in the one before (a pass is one stringing solve of
/// the section: milliseconds on a short section).
const REFERENCE_MAX_PASSES: usize = 200;

/// Stringing reference. For a tension, every span is sagged to that
/// horizontal tension with the clamps at their **equilibrium** positions:
/// plumb strings are not in equilibrium at a line angle (a 10° angle pulled
/// a string sideways and cut a 25 kN stringing to 23.1 kN in testing). Fixed
/// point: sag between the current clamps, solve, move the clamps, repeat
/// until they move less than 1 µm. Exit clause: after
/// [`REFERENCE_PASSES`] passes, on only while each pass moves the clamps
/// less than the one before, at most [`REFERENCE_MAX_PASSES`], a steady
/// settling jumping ahead ([`steady_ratio`]); else refused, naming the
/// clamp and its last move. (Until 2026-12-09 it
/// stopped at 20 passes: single short spans between two strain assemblies
/// settle by a factor of only 0.61–0.81 per pass and were refused while
/// still settling; every section that settles in 20 passes is solved as
/// before, the passes being the same.)
///
/// During sagging each suspension clamp keeps its plumb position along the
/// line and only swings transversely: with equal tensions the longitudinal
/// pulls cancel at any longitudinal position, so that direction is neutral
/// and the iteration crept ~3 mm per pass without settling (traced). The
/// crew fixes it by clamping in plumb along the line.
fn reference(
    section: &Section,
    layout: &[Holder],
    cable: &Cable,
    budget: &Budget,
) -> Result<Reference, LineError> {
    let invalid = |m: String| LineError::Invalid(format!("section {}: {m}", section.id));
    let mut clamps: Vec<Vector3<f64>> = layout.iter().map(plumb).collect();
    if let Stringing::UnstressedLengths {
        lengths,
        temperature,
        ..
    } = &section.stringing
    {
        return Ok(Reference {
            clamps,
            lengths: lengths.clone(),
            temperature: *temperature,
            weight_scale: vec![1.0; lengths.len()],
            loads_per: crate::LoadsPer::default(),
            blocks: crate::InTheBlocks::default(),
        });
    }
    // The value as an initial one: a value in a final condition is worked
    // back to its initial tension before ([`final_stringing::as_strung`]).
    let temperature = section.stringing.temperature();
    let horizontal_tension = final_stringing::asked_tension(section, &clamps, cable)?;
    let ea = cable.axial_stiffness().si();
    let gravity = Vector3::new(0.0, 0.0, -cable.weight().si());
    let case = WeatherCase::still(
        "stringing",
        ohl_core::units::Temperature::from_celsius(temperature),
    );
    // The worst clamp's move in the last pass, and which clamp.
    let mut last: Option<(f64, usize)> = None;
    // The worst moves since the first passes or the last jump ahead.
    let mut steady: Vec<f64> = Vec::new();
    // Why it did not settle: in how many passes, the last move and where,
    // the move before when it no longer shrank.
    let unsettled = |passes: usize, (moved, at): (f64, usize), before: Option<f64>| {
        let point = section.points.get(at).map_or_else(
            || format!("point {at}"),
            |p| format!("{} set {}", p.structure, p.set),
        );
        invalid(format!(
            "stringing equilibrium did not settle in {passes} passes: the clamp at {point} still \
             moved {:.4} mm in the last pass{} — check the strings there (lengths, weights) and \
             the points its spans run between; the section is not solved",
            moved * 1e3,
            before.map_or_else(String::new, |b| format!(
                ", no less than in the pass before ({:.4} mm)",
                b * 1e3
            ))
        ))
    };
    for pass in 1..=REFERENCE_MAX_PASSES {
        let lengths = (0..clamps.len() - 1)
            .map(|s| {
                CableProperties::unstressed_length_for_tension(
                    clamps[s + 1] - clamps[s],
                    horizontal_tension,
                    ea,
                    gravity,
                    budget,
                )
                .map_err(|e| invalid(format!("span {s}: {e}")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let reference = Reference {
            clamps: clamps.clone(),
            weight_scale: vec![1.0; lengths.len()],
            lengths,
            temperature,
            loads_per: crate::LoadsPer::default(),
            blocks: crate::InTheBlocks::default(),
        };
        let (built, solved) = solve_built(
            section,
            layout,
            &reference,
            cable,
            Cases::one(&case),
            budget,
            None,
        )
        .map_err(|e| invalid(format!("stringing: {e}")))?;
        let previous = clamps.clone();
        clamps = settled(layout, &clamps, &built, &solved);
        // Converged when the clamps used for the next pass (after the
        // transverse-only projection) stop moving.
        let (moved, at) = clamps
            .iter()
            .zip(&previous)
            .map(|(new, old)| (new - old).norm())
            .enumerate()
            .fold((0.0, 0), |(m, k), (i, d)| {
                let w = worst(m, d);
                if w > m { (w, i) } else { (m, k) }
            });
        #[cfg(test)]
        REFERENCE_MOVES.with(|m| {
            let mut m = m.borrow_mut();
            if pass == 1 {
                m.push(Vec::new());
            }
            if let Some(v) = m.last_mut() {
                v.push(moved);
            }
        });
        match next_pass(pass, moved, last.map(|(m, _)| m)) {
            Pass::Settled => return Ok(reference),
            Pass::NotShrinking(before) => {
                return Err(unsettled(pass, (moved, at), Some(before)));
            }
            Pass::Again => {}
        }
        last = Some((moved, at));
        // Past the first passes, a steady settling jumps ahead to where it
        // tends ([`steady_ratio`]): each clamp moved on by its last move
        // times ρ / (1 − ρ), the sum of the moves still to come (Aitken's
        // Δ² extrapolation; 2026-12-09: an invented span of 35 m, 30 m
        // steep, between two weightless strain strings settled by 0.989
        // per pass, still 0.3 mm a pass after 200). The pass after a jump
        // is not compared with the one before; the clamps are taken as
        // settled only when a pass moves them less than 1 µm, as always.
        if pass >= REFERENCE_PASSES {
            steady.push(moved);
            if let Some(rho) = steady_ratio(&steady) {
                let ahead = rho / (1.0 - rho);
                for (c, p) in clamps.iter_mut().zip(&previous) {
                    *c += (*c - p) * ahead;
                }
                steady.clear();
                last = None;
            }
        }
    }
    Err(unsettled(
        REFERENCE_MAX_PASSES,
        last.unwrap_or((f64::INFINITY, 0)),
        None,
    ))
}

#[cfg(test)]
thread_local! {
    /// The clamps' largest move in each pass of each stringing reference
    /// worked out on this thread ([`reference`]; tests).
    pub(crate) static REFERENCE_MOVES: std::cell::RefCell<Vec<Vec<f64>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The factor ρ by which the stringing reference's passes settle when it
/// is steady: the worst move of the last pass ρ times that of the one
/// before, and that one about ρ times the one before it (within 0.01),
/// 0 < ρ ≤ 0.995 (a jump of at most 199 times the last move); none
/// otherwise (fewer than three moves, or not steady).
fn steady_ratio(moves: &[f64]) -> Option<f64> {
    let n = moves.len();
    if n < 3 {
        return None;
    }
    let (a, b, c) = (moves[n - 3], moves[n - 2], moves[n - 1]);
    if !(a > 0.0 && b > 0.0 && c.is_finite()) {
        return None;
    }
    let (before, rho) = (b / a, c / b);
    (rho > 0.0 && rho <= 0.995 && (rho - before).abs() <= 0.01).then_some(rho)
}

/// What a pass of the stringing reference's fixed point ([`reference`])
/// leads to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pass {
    /// The clamps moved less than 1 µm: settled.
    Settled,
    /// Another pass.
    Again,
    /// Past [`REFERENCE_PASSES`], the clamps moved no less than in the pass
    /// before (this move): it does not settle.
    NotShrinking(f64),
}

/// After pass `pass` (from 1) in which the clamps moved `moved` at most (m;
/// infinite for a pass that went wrong), `before` in the pass before: settled
/// under 1 µm; past [`REFERENCE_PASSES`] on only while each pass moves the
/// clamps less than the one before (a slow settling; 2026-12-09: single spans
/// of 34–43 m between two strain assemblies moved 0.61–0.81 times as much as
/// in the pass before, 2–60 µm still at pass 20). [`REFERENCE_MAX_PASSES`]
/// is the caller's.
fn next_pass(pass: usize, moved: f64, before: Option<f64>) -> Pass {
    if moved < 1e-6 {
        return Pass::Settled;
    }
    match before {
        Some(b)
            if pass >= REFERENCE_PASSES
                && moved.partial_cmp(&b) != Some(std::cmp::Ordering::Less) =>
        {
            Pass::NotShrinking(b)
        }
        _ => Pass::Again,
    }
}

/// The larger of two distances, NaN counting as infinite (a pass that went
/// wrong never looks settled).
fn worst(m: f64, d: f64) -> f64 {
    if d.is_nan() { f64::INFINITY } else { m.max(d) }
}

/// The clamps for the next pass of a fixed point: the solved positions,
/// with suspension and V-strings swung back across the line — along it the
/// pulls of equal tensions cancel at any position (a neutral direction the
/// iteration would creep along), and the crew clamps in plumb along it.
fn settled(
    layout: &[Holder],
    clamps: &[Vector3<f64>],
    built: &Built,
    solution: &ohl_wirefe::Solution,
) -> Vec<Vector3<f64>> {
    let n = clamps.len();
    (0..n)
        .map(|k| {
            let position = solution.positions[built.clamps[k]];
            // Line direction at the clamp: the bisector of the two spans'
            // horizontal directions (where their equal pulls cancel).
            let unit = |a: usize, b: usize| {
                let d = (clamps[b] - clamps[a]).xy();
                if d.norm() > 0.0 { d.normalize() } else { d }
            };
            let along = unit(k.saturating_sub(1), k) + unit(k, (k + 1).min(n - 1));
            let along = Vector3::new(along.x, along.y, 0.0).normalize();
            let holder = &layout[k];
            let middle = k > 0 && k + 1 < n;
            match holder.shape {
                Shape::Suspension => {
                    let top = holder.position(holder.members[0].top);
                    let swing = position - top;
                    let transverse_only = swing - along * swing.dot(&along);
                    top + transverse_only * (swing.norm() / transverse_only.norm())
                }
                // A V-string swings freely along the line, about the axis
                // through its leg tops: the same neutral direction, removed
                // by rotating the clamp about that axis back into the plane
                // across the line.
                Shape::VString => {
                    let tops = [0, 1].map(|i| holder.position(holder.members[i].top));
                    let axis = (tops[1] - tops[0]).normalize();
                    let centre = (tops[0] + tops[1]) / 2.0;
                    let r = position - centre;
                    let radial = r - axis * r.dot(&axis);
                    let along = (along - axis * along.dot(&axis)).normalize();
                    let across = radial - along * radial.dot(&along);
                    centre + axis * r.dot(&axis) + across * (radial.norm() / across.norm())
                }
                // A pivoting post: turned back about its axis to where it
                // is given to point (the crew clamps it there).
                Shape::Pivot => pivot_back(holder, position),
                // Strings hanging from strings: where the assembly hangs
                // under the clamp's load with its part along the line taken
                // away (the same neutral direction).
                Shape::General if middle => {
                    across_only(built, solution, k, along).unwrap_or(position)
                }
                _ => position,
            }
        })
        .collect()
}

/// The wires' pull on the clamp of section point `k` in a solution (per
/// subconductor): what balances the strings, the loads and the support
/// there.
/// The loads on the structure of a holder that lost its wire (a section
/// end next to a broken span, [`solve_section_broken`]): its strings
/// hang under their own weight, shared equally by its structure points,
/// with the wind on them across the line (as on the strings of the
/// section, full on the tops). Simplification: the share is exact for
/// one string (it hangs plumb), and for strings alike side by side; the
/// broken wire's piece left hanging from the clamp is not counted (it
/// lies on the ground).
fn hanging_loads(
    holder: &Holder,
    reference: &Reference,
    k: usize,
    cases: Cases<'_>,
    bundle: f64,
) -> Vec<Support> {
    let tops: Vec<&(String, Vector3<f64>, Option<u32>)> = holder
        .fixed
        .iter()
        .filter(|(_, _, o)| o.is_none())
        .collect();
    if tops.is_empty() {
        return Vec::new();
    }
    if holder.shape == Shape::Post {
        return post_support(holder, holder.position(holder.clamp), &[]);
    }
    let case = cases.base;
    let n = reference.clamps.len();
    let along = reference.clamps[(k + 1).min(n - 1)] - reference.clamps[k.saturating_sub(1)];
    let h = along.xy();
    let left = if h.norm() > 0.0 {
        Vector3::new(-h.y, h.x, 0.0) / h.norm()
    } else {
        Vector3::zeros()
    };
    let weight: f64 = holder.members.iter().map(|m| m.weight).sum();
    let area: f64 = holder.members.iter().map(|m| m.wind_area).sum();
    let wind = match cases.point_wind(k) {
        Some(w) => w.towards * (case.wind_pressure.si() * cases.at_point(k) * area),
        None => {
            left * (case.wind_pressure.si() * cases.at_point(k) * area * case.wind_from.to_left())
        }
    };
    let share = 1.0 / tops.len() as f64;
    tops.iter()
        .map(|(label, at, _)| Support {
            label: label.clone(),
            at: p(*at),
            // On the structure: the weight down, the wind's push.
            force: p((Vector3::new(0.0, 0.0, -weight) + wind) * share * bundle),
            moment: [0.0; 3],
        })
        .collect()
}

fn clamp_pull(built: &Built, solution: &ohl_wirefe::Solution, k: usize) -> Vector3<f64> {
    let c = built.clamps[k];
    let node = &built.model.nodes[c];
    if node.fixed {
        return -solution.reactions[c];
    }
    let mut on_clamp = node.load;
    for (_, t) in &built.members[k] {
        let truss = &built.model.trusses[*t];
        if truss.i != c && truss.j != c {
            continue;
        }
        let other = if truss.i == c { truss.j } else { truss.i };
        let d = solution.positions[other] - solution.positions[c];
        on_clamp += d.normalize() * solution.truss_forces[*t];
        on_clamp.z -= truss.weight / 2.0;
    }
    // A sticking hinge's bar holds the clamp too (a slipping one's force
    // is in the node's load).
    if let Some(h) = built.hinges[k].as_ref().filter(|h| h.stuck) {
        on_clamp += h.force;
    }
    -on_clamp
}

/// Where a holder's clamp hangs under the wires' pull in a solution
/// (`k`: its section point), less that pull's part along the line: the
/// assembly alone, from its solved shape, under its own loads and that
/// pull. None if it does not solve.
fn across_only(
    built: &Built,
    solution: &ohl_wirefe::Solution,
    k: usize,
    along: Vector3<f64>,
) -> Option<Vector3<f64>> {
    hung(built, solution, k, along, 0.0)
}

/// Where a holder's clamp hangs under the wires' pull in a solution, its
/// part along the line (unit `along`) replaced by `along_pull` (N per
/// subconductor): the assembly alone, from its solved shape, under its own
/// loads and that pull. None if it does not solve.
fn hung(
    built: &Built,
    solution: &ohl_wirefe::Solution,
    k: usize,
    along: Vector3<f64>,
    along_pull: f64,
) -> Option<Vector3<f64>> {
    let c = built.clamps[k];
    let trusses: Vec<usize> = built.members[k].iter().map(|(_, t)| *t).collect();
    let pull = clamp_pull(built, solution, k);
    let pull = pull - along * (pull.dot(&along) - along_pull);
    // The assembly alone: its nodes (renumbered), its strings.
    let mut nodes: Vec<usize> = Vec::new();
    for &t in &trusses {
        for i in [built.model.trusses[t].i, built.model.trusses[t].j] {
            if !nodes.contains(&i) {
                nodes.push(i);
            }
        }
    }
    let index = |i: usize| nodes.iter().position(|&n| n == i).expect("listed");
    let mut model = Model::default();
    for &i in &nodes {
        let mut node = built.model.nodes[i];
        node.position = solution.positions[i];
        if i == c {
            node.load += pull;
        }
        model.nodes.push(node);
    }
    for &t in &trusses {
        let mut truss = built.model.trusses[t];
        (truss.i, truss.j) = (index(truss.i), index(truss.j));
        model.trusses.push(truss);
    }
    let solved = model.solve(&default_fe_budget()).ok()?;
    Some(solved.positions[index(c)])
}

/// The horizontal tension giving sag `sag` (m) in span `span` between the
/// `clamps` (none: in the ruling span \\( \sqrt{\sum S^3 / \sum S} \\), level),
/// for weight `w` (N/m) ([`ohl_sagtension::catenary::tension_for_sag`]).
pub(crate) fn tension_for_sag(
    clamps: &[Vector3<f64>],
    span: Option<usize>,
    sag: f64,
    w: f64,
) -> Result<f64, String> {
    use ohl_core::units::{ForcePerLength, Length};
    use ohl_sagtension::catenary::{SpanGeometry, default_solver_budget};
    let spans: Vec<SpanGeometry> = clamps
        .windows(2)
        .map(|c| SpanGeometry {
            span: Length::from_si((c[1] - c[0]).xy().norm()),
            rise: Length::from_si(c[1].z - c[0].z),
        })
        .collect();
    let geometry = match span {
        Some(k) => *spans.get(k).ok_or_else(|| format!("no span {}", k + 1))?,
        None => SpanGeometry::level(
            ohl_sagtension::section::ruling_span(&spans).map_err(|e| e.to_string())?,
        ),
    };
    ohl_sagtension::catenary::tension_for_sag(
        geometry,
        ForcePerLength::from_si(w),
        Length::from_si(sag),
        &default_solver_budget(),
    )
    .map(|c| c.horizontal_tension.si())
    .map_err(|e| e.to_string())
}

/// A section in the blocks in a weather case: its unstressed length (the
/// sum of the reference lengths) shared out between the spans — the wire
/// rolls over the suspension clamps (point loads are left out of the
/// sharing):
///
/// - over frictionless sheaves (the default, [`crate::InTheBlocks`]): the
///   wire's tension equal on both sides of each ([`over_sheaves`]), the
///   strings swung to the sheaves' resultant, along the line too;
/// - simplified: all spans the same horizontal tension, the strings plumb
///   along the line. Bisection on the tension; exit clause: 200 steps.
///
/// Where the passes do not settle — a string the wire nearly or completely
/// lifts: each pass throws it back to where it was two passes before — the
/// clamps and the sharing are solved together ([`lifted::balanced`],
/// decision 2026-12-17).
fn rolled(
    section: &Section,
    layout: &[Holder],
    reference: &Reference,
    cable: &Cable,
    cases: Cases<'_>,
    budget: &Budget,
) -> Result<Reference, LineError> {
    // The section's case in every span (times the spans' local winds).
    let cases = cases.for_rolling();
    // The clamps settle where the shared-out lengths put them (strings
    // swing across the line more under ice or wind at line angles, which
    // changes the chords; over sheaves along it too): fixed point, exit
    // clause [`ROLLING_PASSES`].
    // First guess 20 kN: the bracket widens from there; later passes start
    // from the tension found.
    let (mut r, mut h, mut pulls) = shared_out(
        section,
        reference,
        &reference.clamps,
        cable,
        cases,
        20_000.0,
        budget,
    )?;
    let mut last = None;
    for _ in 0..ROLLING_PASSES {
        let (built, solved) = solve_built(section, layout, &r, cable, cases, budget, None)?;
        let clamps = match &pulls {
            None => settled(layout, &r.clamps, &built, &solved),
            Some(p) => settled_over_sheaves(layout, &r.clamps, &built, &solved, p),
        };
        let moves: Vec<f64> = clamps
            .iter()
            .zip(&r.clamps)
            .map(|(a, b)| (a - b).norm())
            .collect();
        if moves.iter().copied().fold(0.0, worst) < 1e-6 {
            return Ok(r);
        }
        last = Some(lifted::LastPass {
            built,
            solved,
            moved: moves,
        });
        (r, h, pulls) = shared_out(section, reference, &clamps, cable, cases, h, budget)?;
    }
    let last = last.expect("a pass was made");
    lifted::balanced(section, layout, reference, cable, cases, budget, &last)
}

/// The passes of [`rolled`] before the clamps and the sharing are solved
/// together ([`lifted::balanced`]).
const ROLLING_PASSES: usize = 20;

/// [`settled`] for a section rolled over sheaves: every clamp in the
/// middle of the section hangs where its assembly balances the wires'
/// pull — across the line as solved, along it the sheaves' (`pulls`, per
/// section point, [`over_sheaves`]): the equal tension on both sides of
/// a sheave leaves a pull along the line on inclined or unequal spans,
/// which swings the string towards the span with the larger horizontal
/// tension until it balances.
fn settled_over_sheaves(
    layout: &[Holder],
    clamps: &[Vector3<f64>],
    built: &Built,
    solution: &ohl_wirefe::Solution,
    pulls: &[Vector3<f64>],
) -> Vec<Vector3<f64>> {
    let n = clamps.len();
    (0..n)
        .map(|k| {
            let position = solution.positions[built.clamps[k]];
            let middle = k > 0 && k + 1 < n;
            match layout[k].shape {
                // A pivoting post has nothing in its assembly holding it
                // along its free direction (2026-11-15): solved alone under
                // the sheave's pull it would turn without end (the rolling
                // did not settle). Held where it is given to point while
                // the length is shared out; the clamped wire holds it in
                // the solve that follows, where it swings.
                Shape::Pivot => pivot_back(&layout[k], position),
                Shape::Suspension | Shape::VString | Shape::Post | Shape::General if middle => {
                    let unit = |a: usize, b: usize| {
                        let d = (clamps[b] - clamps[a]).xy();
                        if d.norm() > 0.0 { d.normalize() } else { d }
                    };
                    let along = unit(k - 1, k) + unit(k, k + 1);
                    let along = Vector3::new(along.x, along.y, 0.0).normalize();
                    hung(built, solution, k, along, pulls[k].dot(&along)).unwrap_or(position)
                }
                _ => position,
            }
        })
        .collect()
}

/// The wires' pulls on the clamps over sheaves, per section point
/// (none: the equal-H model).
type SheavePulls = Option<Vec<Vector3<f64>>>;

/// The reference's unstressed length shared out between the spans between
/// `clamps` so that all have the same horizontal tension in `case` (found
/// from `guess`, N); with that tension. Over sheaves (the reference's
/// [`crate::InTheBlocks`]) that sharing is the start of [`over_sheaves`],
/// whose first span's tension and pulls on the clamps come with it.
fn shared_out(
    section: &Section,
    reference: &Reference,
    clamps: &[Vector3<f64>],
    cable: &Cable,
    cases: Cases<'_>,
    guess: f64,
    budget: &Budget,
) -> Result<(Reference, f64, SheavePulls), LineError> {
    // One temperature for the section (its case's); each span its load.
    let case = cases.base;
    let invalid = |m: String| LineError::Invalid(format!("section {}: rolling: {m}", section.id));
    let ea = cable.axial_stiffness().si();
    let thermal =
        (cable.thermal_expansion() * (case.temperature.celsius() - reference.temperature)).exp();
    let total: f64 = reference.lengths.iter().sum();
    let chords: Vec<Vector3<f64>> = clamps.windows(2).map(|c| c[1] - c[0]).collect();
    // Each span's stretch under its ice and wind (per stretched metre: per
    // unit unstressed length times the stretch), updated by every
    // evaluation; `moved` its largest change in the last one.
    let stretches = std::cell::RefCell::new(vec![1.0; chords.len()]);
    let moved = std::cell::Cell::new(0.0_f64);
    let element_budget = ohl_wirefe::catenary_element::default_element_budget();
    // Unstressed lengths at the reference temperature for tension `h`.
    let lengths = |h: f64| -> Result<Vec<f64>, LineError> {
        moved.set(0.0);
        chords
            .iter()
            .enumerate()
            .map(|(s, d)| {
                let at = |e: ohl_wirefe::ElementError| invalid(format!("span {s}: {e}"));
                let (own, stretched) = span_loads_split(
                    cases.of(s),
                    cable,
                    *d,
                    reference.weight_scale[s] / thermal,
                    reference.loads_per,
                    cases.span_wind(s),
                );
                let k = stretches.borrow()[s];
                let load = own + stretched * k;
                let l = CableProperties::unstressed_length_for_tension(*d, h, ea, load, budget)
                    .map_err(at)?;
                if stretched != Vector3::zeros() {
                    let props = CableProperties {
                        unstressed_length: l,
                        axial_stiffness: ea,
                        load,
                    };
                    let state = props.solve(*d, None, &element_budget).map_err(at)?;
                    let next = props.stretched_length(&state) / l;
                    if (next - k).abs() > moved.get() || next.is_nan() {
                        moved.set((next - k).abs());
                    }
                    stretches.borrow_mut()[s] = next;
                }
                Ok(l / thermal)
            })
            .collect()
    };
    let excess = |h: f64| -> Result<f64, LineError> { Ok(lengths(h)?.iter().sum::<f64>() - total) };
    // Longer wire for a lower tension: bracket around the guess (within
    // `spread`), then a bracketed secant (Illinois): a few steps instead of
    // ~45 halvings.
    let mut steps = 0;
    let mut search = |guess: f64, spread: f64| -> Result<f64, LineError> {
        let mut step = || {
            steps += 1;
            if steps > 200 {
                Err(invalid("no common tension found in 200 steps".into()))
            } else {
                Ok(())
            }
        };
        let (mut lo, mut hi) = (guess / spread, guess * spread);
        let mut f_lo = excess(lo)?;
        while f_lo < 0.0 {
            step()?;
            (hi, lo) = (lo, lo / 2.0);
            f_lo = excess(lo)?;
        }
        let mut f_hi = excess(hi)?;
        while f_hi > 0.0 {
            step()?;
            (lo, f_lo, hi) = (hi, f_hi, hi * 2.0);
            f_hi = excess(hi)?;
        }
        let mut side = 0;
        let mut h = 0.5 * (lo + hi);
        while hi - lo > 1e-9 * hi {
            step()?;
            h = (lo * f_hi - hi * f_lo) / (f_hi - f_lo);
            if !(lo < h && h < hi) {
                h = 0.5 * (lo + hi);
            }
            let f = excess(h)?;
            if f.abs() < 1e-12 * total {
                break;
            }
            if f > 0.0 {
                (lo, f_lo) = (h, f);
                if side == 1 {
                    f_hi /= 2.0;
                }
                side = 1;
            } else {
                (hi, f_hi) = (h, f);
                if side == -1 {
                    f_lo /= 2.0;
                }
                side = -1;
            }
        }
        Ok(h)
    };
    // The stretches follow the search; once a search ends where they no
    // longer change, the lengths are those of the ice and wind on the
    // stretched spans (a fixed point: searched again from there, close by,
    // until then; exit clause [`ohl_wirefe::model::STRETCH_PASSES`]).
    let mut h = search(guess, 1.2)?;
    for _ in 0..ohl_wirefe::model::STRETCH_PASSES {
        let found = lengths(h)?;
        if moved.get() <= ohl_wirefe::model::STRETCH_TOLERANCE {
            if reference.blocks == crate::InTheBlocks::Sheaves {
                let stretches = stretches.borrow().clone();
                let (r, h, pulls) = over_sheaves(
                    section, reference, clamps, cable, cases, h, stretches, budget,
                )?;
                return Ok((r, h, Some(pulls)));
            }
            return Ok((
                Reference {
                    clamps: clamps.to_vec(),
                    lengths: found,
                    temperature: reference.temperature,
                    weight_scale: reference.weight_scale.clone(),
                    loads_per: reference.loads_per,
                    blocks: reference.blocks,
                },
                h,
                None,
            ));
        }
        h = search(h, 1.0 + 1e-4)?;
    }
    Err(invalid(format!(
        "the spans' stretch under ice and wind did not settle in {} passes (still changing by \
         {:.3e})",
        ohl_wirefe::model::STRETCH_PASSES,
        moved.get()
    )))
}

/// A span of chord `chord` and load `load` per metre far too slack at
/// horizontal tension `h`: the catenary parameter \\( H/q \\) below half
/// the span's extent across its load (\\( 2H < q\,S \\), a sag over a
/// quarter of the span), the non-linear section's "too slack" rule
/// (`ohl_sagtension`). A zero load is never far too slack.
fn far_too_slack(h: f64, load: Vector3<f64>, chord: Vector3<f64>) -> bool {
    let q = load.norm();
    let along = load / q;
    let across = (chord - along * chord.dot(&along)).norm();
    2.0 * h < q * across
}

/// The reference's unstressed length shared out between the spans between
/// `clamps` over frictionless sheaves in `case` ([`ohl_sagtension::sheaves`],
/// decision 2026-10-25): the wire's tension (along it, at the
/// clamp: |force| of the span's catenary there, with its load — own
/// weight, ice, wind) equal on both sides of every suspension clamp. One
/// unknown, the first span's horizontal tension (from `guess`, the
/// equal-H tension), each next span's from the equal tension, the
/// section's length the residual; the spans' stretch under ice and wind
/// (`stretches`, from the equal-H sharing) a fixed point around it (exit
/// clause [`ohl_wirefe::model::STRETCH_PASSES`]). With the first span's
/// tension and the wires' pull on each clamp (per section point). A span
/// trial whose element fails while far too slack (2H below its load per
/// metre times its extent across that load) answers "too slack", so the
/// search climbs back from a probe far below the root (decision
/// 2026-12-13); any other failure stays an error.
///
/// Simplification: the wire runs over the sheave at the clamp point (the
/// sheave's size left out) and the sheaves have no friction.
#[allow(clippy::too_many_arguments)]
fn over_sheaves(
    section: &Section,
    reference: &Reference,
    clamps: &[Vector3<f64>],
    cable: &Cable,
    cases: Cases<'_>,
    guess: f64,
    mut stretches: Vec<f64>,
    budget: &Budget,
) -> Result<(Reference, f64, Vec<Vector3<f64>>), LineError> {
    use ohl_sagtension::sheaves::{ShareError, SheaveSpan, share};
    let case = cases.base;
    let invalid = |m: String| {
        LineError::Invalid(format!(
            "section {}: rolling over the sheaves: {m}",
            section.id
        ))
    };
    let ea = cable.axial_stiffness().si();
    let thermal =
        (cable.thermal_expansion() * (case.temperature.celsius() - reference.temperature)).exp();
    let total: f64 = reference.lengths.iter().sum();
    let chords: Vec<Vector3<f64>> = clamps.windows(2).map(|c| c[1] - c[0]).collect();
    let n_spans = |c: &[Vector3<f64>]| c.len().saturating_sub(1);
    let element_budget = ohl_wirefe::catenary_element::default_element_budget();
    // Each span's last length (a start for the next: the tensions tried
    // lie close together).
    let last: std::cell::RefCell<Vec<Option<f64>>> =
        std::cell::RefCell::new(vec![None; n_spans(clamps)]);
    // Span `s`'s load: its own (per unstressed metre) and the part per
    // stretched metre (ice and wind with the loads per stretched metre).
    let loads = |s: usize| {
        span_loads_split(
            cases.of(s),
            cable,
            chords[s],
            reference.weight_scale[s] / thermal,
            reference.loads_per,
            cases.span_wind(s),
        )
    };
    // A trial of span `s` failing far too slack is too slack, not an
    // error: the sharing's search moves back up (a probe of it far below
    // the root, the element failing near zero tension).
    let far_too_slack = |s: usize, h: f64, k: f64| {
        let (own, stretched) = loads(s);
        far_too_slack(h, own + stretched * k, chords[s])
    };
    // Span `s` at horizontal tension `h` with stretch `k`: its element and
    // state, and whether it carries loads per stretched metre.
    let span = |s: usize, h: f64, k: f64| {
        let at = |e: ohl_wirefe::ElementError| invalid(format!("span {}: {e}", s + 1));
        let d = chords[s];
        let (own, stretched) = loads(s);
        let load = own + stretched * k;
        let element = |l: f64| CableProperties {
            unstressed_length: l,
            axial_stiffness: ea,
            load,
        };
        // A secant on the length from the last one (2–4 element solves),
        // else the bracketed search (exact either way: to 1e-12 of H).
        let near = last.borrow()[s].and_then(|start| {
            let mut a = (start, element(start).solve(d, None, &element_budget).ok()?);
            if (a.1.horizontal - h).abs() <= 1e-12 * h {
                return Some(a);
            }
            let b0 = start * (1.0 + 1e-7);
            let mut b = (b0, element(b0).solve(d, None, &element_budget).ok()?);
            for _ in 0..20 {
                let (fa, fb) = (a.1.horizontal - h, b.1.horizontal - h);
                if (fb).abs() <= 1e-12 * h {
                    return Some(b);
                }
                if fb == fa {
                    return None;
                }
                let next = b.0 - fb * (b.0 - a.0) / (fb - fa);
                if !(next > 0.0 && (next - start).abs() < 1e-2 * start) {
                    return None;
                }
                a = b;
                b = (next, element(next).solve(d, None, &element_budget).ok()?);
            }
            None
        });
        let (l, state) = match near {
            Some(found) => found,
            None => {
                let l = CableProperties::unstressed_length_for_tension(d, h, ea, load, budget)
                    .map_err(at)?;
                (l, element(l).solve(d, None, &element_budget).map_err(at)?)
            }
        };
        last.borrow_mut()[s] = Some(l);
        Ok::<_, LineError>((element(l), state, stretched != Vector3::zeros()))
    };
    let n = chords.len();
    let mut h1 = guess;
    for _ in 0..ohl_wirefe::model::STRETCH_PASSES {
        let hs = share(
            n,
            total,
            h1,
            |s, h| {
                let (props, state, _) = match span(s, h, stretches[s]) {
                    Ok(found) => found,
                    Err(_) if far_too_slack(s, h, stretches[s]) => return Ok(None),
                    Err(e) => return Err(e),
                };
                Ok(Some(SheaveSpan {
                    unstressed: props.unstressed_length / thermal,
                    tension_start: state.tension_i,
                    tension_end: state.tension_j,
                }))
            },
            budget,
        )
        .map_err(|e| match e {
            ShareError::Span(e) => e,
            other => invalid(other.to_string()),
        })?;
        let mut lengths = Vec::with_capacity(n);
        let mut pulls = vec![Vector3::zeros(); n + 1];
        let mut moved: f64 = 0.0;
        for (s, &h) in hs.iter().enumerate() {
            let (props, state, per_stretched) = span(s, h, stretches[s])?;
            lengths.push(props.unstressed_length / thermal);
            pulls[s] += state.force_i;
            pulls[s + 1] += state.force_j;
            if per_stretched {
                let next = props.stretched_length(&state) / props.unstressed_length;
                moved = if next.is_nan() {
                    f64::INFINITY
                } else {
                    moved.max((next - stretches[s]).abs())
                };
                stretches[s] = next;
            }
        }
        if moved <= ohl_wirefe::model::STRETCH_TOLERANCE {
            return Ok((
                Reference {
                    clamps: clamps.to_vec(),
                    lengths,
                    temperature: reference.temperature,
                    weight_scale: reference.weight_scale.clone(),
                    loads_per: reference.loads_per,
                    blocks: reference.blocks,
                },
                hs[0],
                pulls,
            ));
        }
        h1 = hs[0];
    }
    Err(invalid(format!(
        "the spans' stretch under ice and wind did not settle in {} passes",
        ohl_wirefe::model::STRETCH_PASSES
    )))
}

/// The unstressed length of each span (m) and their temperature (°C) at
/// the section's stringing condition, on the current geometry: what a
/// section in the blocks is clipped in with.
pub fn clip_lengths(
    line: &Line,
    section: &Section,
    cable: &Cable,
) -> Result<(Vec<f64>, f64), LineError> {
    if let Some(line) = line.for_section_alone(section) {
        return clip_lengths(&line, section, cable);
    }
    let budget = default_fe_budget();
    let cable = &*line.bimetallic.apply(cable);
    let cable = &*strung_cable(section, cable)?;
    // A value in a final condition: the initial cut lengths, worked back.
    let prepared = memo::prepared(line, section, cable, &budget)?;
    let (section, layout) = (&*prepared.as_strung(section), &prepared.layout);
    let mut r = prepared.reference.clone();
    r.loads_per = line.solver.loads_per;
    r.blocks = line.solver.blocks;
    let r = in_the_blocks_at_stringing(section, layout, &r, cable, &budget)?;
    Ok((r.lengths, r.temperature))
}

/// A section in the blocks at its stringing condition (still air at the
/// reference's temperature): over sheaves, the reference's length shared
/// out by them ([`rolled`]: every span at the given tension with the
/// strings plumb gives the section's length, the sheaves then pass the
/// tension along the wire, so the spans' horizontal tensions differ a
/// little from the given one on unequal or inclined spans); simplified, or
/// clipped in, or of one span: the reference as it is.
fn in_the_blocks_at_stringing(
    section: &Section,
    layout: &[Holder],
    reference: &Reference,
    cable: &Cable,
    budget: &Budget,
) -> Result<Reference, LineError> {
    if reference.blocks == crate::InTheBlocks::EqualH
        || section.stringing.clipped()
        || reference.lengths.len() < 2
    {
        return Ok(reference.clone());
    }
    let still = WeatherCase::still(
        "stringing",
        ohl_core::units::Temperature::from_celsius(reference.temperature),
    );
    rolled(
        section,
        layout,
        reference,
        cable,
        Cases::one(&still),
        budget,
    )
}

/// The cable as strung in `section`: its own weight per metre of
/// unstressed cable at the section's stringing temperature (decision
/// 2026-10-21). The data sheet's weight is at its reference temperature
/// ([`Cable::mass_reference_temperature`], 20 °C unless the cable gives
/// one); at the stringing temperature \\( t_s \\) a metre of the cable holds
/// \\( w_{ref}\\, e^{-\alpha (t_s - t_{ref})} \\) (the multiplicative thermal
/// form of the linear finite elements), or
/// \\( w_{ref} (1 + \varepsilon(0, t_{ref})) / (1 + \varepsilon(0, t_s)) \\)
/// in the additive strain form of the stress-strain curves (the ruling-span
/// method, and the finite elements of a cable with curves). From there the
/// calculations conserve it. The cable returned gives its mass at
/// \\( t_s \\): applied again, nothing changes.
pub fn strung_cable<'a>(
    section: &Section,
    cable: &'a Cable,
) -> Result<std::borrow::Cow<'a, Cable>, LineError> {
    use ohl_core::units::Temperature;
    let t = Temperature::from_celsius(section.stringing.temperature());
    if cable.reference_temperature == Some(t) {
        return Ok(std::borrow::Cow::Borrowed(cable));
    }
    let additive =
        section.calculation.method() == crate::condition::Method::Rs || curves_of(cable).is_some();
    let factor = if additive {
        ohl_cables::mechanics::Mechanics::from_cable(cable)
            .and_then(|m| m.weight_factor(cable.mass_reference_temperature(), t))
            .map_err(|e| LineError::Invalid(format!("section {}: {e}", section.id)))?
    } else {
        cable.weight_factor_at(t)
    };
    Ok(std::borrow::Cow::Owned(cable.with_mass_at(t, factor)))
}

/// Solves one section of a line in a weather case.
///
/// Expected cost: one Newton solve of 3 × (suspension clamps + load points)
/// unknowns, typically well under 10 ms.
pub fn solve_section(
    line: &Line,
    section: &Section,
    cable: &Cable,
    case: &WeatherCase,
    budget: &Budget,
) -> Result<SectionShape, LineError> {
    solve_section_coupled(line, section, cable, case, budget, &Coupling::default())
}

/// [`solve_section`] sharing assemblies with other sections (a TAK:
/// [`solve_coupled`]).
pub fn solve_section_coupled(
    line: &Line,
    section: &Section,
    cable: &Cable,
    case: &WeatherCase,
    budget: &Budget,
    coupling: &Coupling,
) -> Result<SectionShape, LineError> {
    if let Some(line) = line.for_section_alone(section) {
        return solve_section_coupled(&line, section, cable, case, budget, coupling);
    }
    let against = against_the_line(line, section);
    solve_section_coupled_side(line, section, cable, case, budget, coupling, against)
}

/// [`solve_section_coupled`] with whether the section runs against the
/// line ([`against_the_line`]) given: worked out once for every section of
/// a line solve (2026-10-26: the line's routes made once, not once per
/// section).
pub(crate) fn solve_section_coupled_side(
    line: &Line,
    section: &Section,
    cable: &Cable,
    case: &WeatherCase,
    budget: &Budget,
    coupling: &Coupling,
    against: bool,
) -> Result<SectionShape, LineError> {
    // The wind's side is the line's: a section whose points run against
    // the line's direction is solved with the side swapped, so its spans
    // blow to the same side as those entered along it.
    let flipped;
    let case = if against {
        flipped = WeatherCase {
            wind_from: case.wind_from.opposite(),
            ..case.clone()
        };
        &flipped
    } else {
        case
    };
    solve_cases(line, section, cable, Cases::one(case), budget, coupling)
}

/// Solves one section of a line with a weather case per span
/// ([`SpanCases`]): the spans with their own case loaded by it, the others
/// by the section's case. With every span in the section's case, the
/// same as [`solve_section`] bit for bit.
///
/// Spans in different cases need the finite-element method: a section
/// solved by the ruling span (one horizontal tension for all spans) with
/// cases that differ is an error.
///
/// Expected cost: as [`solve_section`].
pub fn solve_section_span_cases(
    line: &Line,
    section: &Section,
    cable: &Cable,
    cases: &SpanCases,
    budget: &Budget,
) -> Result<SectionShape, LineError> {
    solve_section_span_cases_coupled(line, section, cable, cases, budget, &Coupling::default())
}

/// [`solve_section_span_cases`] sharing assemblies with other sections.
pub fn solve_section_span_cases_coupled(
    line: &Line,
    section: &Section,
    cable: &Cable,
    cases: &SpanCases,
    budget: &Budget,
    coupling: &Coupling,
) -> Result<SectionShape, LineError> {
    if let Some(line) = line.for_section_alone(section) {
        return solve_section_span_cases_coupled(&line, section, cable, cases, budget, coupling);
    }
    if section.calculation.method() == crate::condition::Method::Rs && !cases.is_uniform() {
        return Err(LineError::Invalid(format!(
            "section {}: spans in different weather cases need the finite-element method \
             (the ruling span has one tension for all spans)",
            section.id
        )));
    }
    // The wind's side is the line's (as [`solve_section_coupled`]).
    let flipped;
    let cases = if against_the_line(line, section) {
        flipped = cases.flipped();
        &flipped
    } else {
        cases
    };
    solve_cases(
        line,
        section,
        cable,
        Cases::of_spans(cases),
        budget,
        coupling,
    )
}

/// Solves one section of a line in a weather case with the wire of span
/// `span` (0 = first) gone: a **broken wire** (roadmap O9, decided
/// 2026-10-19 and 2026-10-25), for the security loads of the design
/// codes.
///
/// The model: the section as it is in the case — its unstressed lengths
/// those of the whole section in the case's condition (a section in the
/// blocks rolled in the case before the break, then held in its clamps)
/// — with no element in the broken span. Its two clamps are then each a
/// free end held by its strings alone: a suspension string at the back
/// end swings towards the spans left behind it (the one at the ahead
/// end ahead) until the string, its weight and the remaining span's pull
/// are in equilibrium; the remaining spans of each piece re-solve with
/// the new clamp positions (each span its own tension), the other wires
/// as they are. A section end next to the broken span (its first or last
/// point) holds no wire any more: its strings hang under their own
/// weight ([`SectionShape::attachment_loads`] there: that weight and the
/// wind on them). A bundle's broken wire is the whole phase (every
/// subconductor of the bundle in that span; the solve follows one
/// subconductor for the bundle), the conservative reading.
///
/// Left out (Simplification): the dynamic impact of the break (the
/// static state after it is solved); the broken pieces lying on the
/// ground; the objects on the broken span (they fall with it). Refused:
/// a span the section does not have, the ruling-span method (it has one
/// tension for every span), a spacer or a jumper hanging on a span point
/// of the broken span. The jumpers on the clamps take their loads of the
/// whole line (the jumpers at the broken span's ends as if it held).
///
/// Expected cost: as [`solve_section`] (the swing of the strings may take
/// a few more Newton iterations).
pub fn solve_section_broken(
    line: &Line,
    section: &Section,
    cable: &Cable,
    case: &WeatherCase,
    span: usize,
    budget: &Budget,
    coupling: &Coupling,
) -> Result<SectionShape, LineError> {
    solve_section_broken_spans(line, section, cable, case, &[span], budget, coupling)
}

/// [`solve_section_broken`] with the wires of several spans `spans` (0 =
/// first) gone together in one solve (decided 2026-11-03: a load case may
/// break several wires at once): no element in any of them; a point
/// between two broken spans holds no wire (its strings hang under their
/// own weight, as a section end next to a broken span). Each piece of
/// the section left between broken spans re-solves with its clamps held
/// by their strings. Refused as there, for every span listed; a span
/// given twice counts once.
///
/// Expected cost: as [`solve_section`].
pub fn solve_section_broken_spans(
    line: &Line,
    section: &Section,
    cable: &Cable,
    case: &WeatherCase,
    spans: &[usize],
    budget: &Budget,
    coupling: &Coupling,
) -> Result<SectionShape, LineError> {
    let breaks: Vec<Break> = spans.iter().map(|&s| Break::whole(s)).collect();
    solve_section_breaks(line, section, cable, case, &breaks, budget, coupling)
}

/// A span of a section with its wire broken ([`solve_section_breaks`]):
/// the whole phase, or some subconductors of its bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Break {
    /// The span (0 = the section's first).
    pub span: usize,
    /// How many subconductors of the bundle are broken there (1 to the
    /// bundle's number); none, or all of them: the whole phase.
    pub subconductors: Option<u32>,
    /// Some subconductors broken: the broken ones taken as **hanging in
    /// the spacers** of the wires left (2026-11-25) — their weight, ice and
    /// wind carried by the wires left, their own tension none — instead of
    /// gone from the span (false). Hanging gives the larger tension of the
    /// wires left and the larger vertical loads; gone the larger unbalance
    /// along the line. Ignored for the whole phase.
    pub hanging: bool,
}

impl Break {
    /// The whole phase broken in span `span` (0 = first).
    pub fn whole(span: usize) -> Self {
        Self {
            span,
            subconductors: None,
            hanging: false,
        }
    }
}

/// What the flags of a span with `broken` of its `bundle` subconductors
/// broken say (span from 0). The state solved is the static one after the
/// break, the broken subconductors either **gone from the span** — the
/// least pull left in the span, so the larger unbalance on the structures
/// — or **hanging in the spacers** of the wires left (`hanging`,
/// 2026-11-25) — their weight, ice and wind on the wires left, so the
/// larger tension of those and the larger vertical loads. A load case
/// solves both, each its own case (`ohl_loads::expand_cases`); a solve of
/// one reading alone says what the other covers.
pub fn partial_break_flag(span: usize, broken: u32, bundle: u32, hanging: bool) -> String {
    if hanging {
        format!(
            "span {}: {broken} of {bundle} subconductors broken — the static state after the \
             break, the broken ones hanging in the spacers of the wires left (their weight, ice \
             and wind carried by the wires left, their own tension none: conservative for the \
             tension of the wires left and the vertical loads); the tension reported is the \
             wires left's; the larger unbalance next to the break is the other reading's (the \
             broken ones gone)",
            span + 1
        )
    } else {
        format!(
            "span {}: {broken} of {bundle} subconductors broken — the static state after the \
             break, the broken ones gone from the span (the least pull left: the larger \
             unbalance next to the break); the larger tension of the wires left and the larger \
             vertical loads are the other reading's (the broken ones hanging in the spacers)",
            span + 1
        )
    }
}

/// [`solve_section_broken_spans`] with, per span, the whole phase or
/// **some subconductors of the bundle** broken (roadmap O22 item 7,
/// 2026-11-11). A whole break is as there (bit for bit: `subconductors`
/// none, or the bundle's number). With k of the n subconductors broken
/// the span keeps its wire: one element with the share r = (n − k)/n of
/// the axial stiffness, of the own weight and of the spread, ice and wind
/// loads, its unstressed length as cut; the objects on its span points
/// stay (carried by the wires left). Stress-strain curves take that
/// span's tension per wire left (the element's ÷ r), as do the tensions
/// reported for it ([`SpanShape::horizontal_tension`],
/// [`SpanShape::max_tension`]); the end pulls are the whole bundle's. A
/// section in the blocks rolls before the break, as for a whole one.
///
/// Two readings, both conservative for what they bound
/// ([`Break::hanging`], 2026-11-25): the broken subconductors **gone**
/// from the span (weight and loads the share left: the least pull left
/// in it, so the larger unbalance on the structures — still smaller than
/// the whole phase broken, the default), or **hanging** in the spacers of
/// the wires left (weight and loads the whole bundle's, their own tension
/// none: the larger tension of the wires left and the larger vertical
/// loads); a load case solves both, each its own case. Flagged on the
/// span ([`partial_break_flag`]). Refused: 0 subconductors, more than the bundle has, and
/// what a whole break refuses (the ruling-span method; a spacer or a
/// jumper on a span point of the span). A span given twice takes its
/// larger break.
///
/// Expected cost: as [`solve_section`].
pub fn solve_section_breaks(
    line: &Line,
    section: &Section,
    cable: &Cable,
    case: &WeatherCase,
    breaks: &[Break],
    budget: &Budget,
    coupling: &Coupling,
) -> Result<SectionShape, LineError> {
    if let Some(line) = line.for_section_alone(section) {
        return solve_section_breaks(&line, section, cable, case, breaks, budget, coupling);
    }
    let invalid = |m: String| LineError::Invalid(format!("section {}: {m}", section.id));
    let count = section.points.len().saturating_sub(1);
    let bundle = section.bundle.max(1);
    // Per span, the subconductors broken (the bundle's number: all) and
    // whether hanging.
    let mut by_span: std::collections::BTreeMap<usize, u32> = Default::default();
    let mut hanging: std::collections::BTreeSet<usize> = Default::default();
    for b in breaks {
        let k = b.subconductors.unwrap_or(bundle);
        if k == 0 || k > bundle {
            return Err(invalid(format!(
                "span {}: {k} subconductors broken of a bundle of {bundle} (1 to {bundle}; none \
                 given: the whole phase)",
                b.span + 1
            )));
        }
        let most = by_span.entry(b.span).or_insert(k);
        *most = (*most).max(k);
        if b.hanging {
            hanging.insert(b.span);
        }
    }
    let broken: Vec<usize> = by_span
        .iter()
        .filter(|(_, k)| **k == bundle)
        .map(|(s, _)| *s)
        .collect();
    let partial: Vec<(usize, f64, f64)> = by_span
        .iter()
        .filter(|(_, k)| **k < bundle)
        .map(|(s, k)| {
            let left = f64::from(bundle - k) / f64::from(bundle);
            (*s, left, if hanging.contains(s) { 1.0 } else { left })
        })
        .collect();
    if by_span.is_empty() {
        return Err(invalid("no span to break".into()));
    }
    for &span in by_span.keys() {
        if span >= count {
            return Err(invalid(format!(
                "no span {} to break (it has {count})",
                span + 1
            )));
        }
    }
    if section.calculation.method() == crate::condition::Method::Rs {
        return Err(invalid(
            "a broken wire needs the finite-element method (the ruling span has one tension \
             for all spans)"
                .into(),
        ));
    }
    for &span in by_span.keys() {
        let on_broken: Vec<&str> = section
            .span_points
            .iter()
            .filter(|p| p.span == span)
            .map(|p| p.label.as_str())
            .collect();
        let here = |r: &crate::SpanPointRef| {
            r.section == section.id && on_broken.contains(&r.point.as_str())
        };
        let held = on_broken.iter().any(|label| {
            coupling.spacers.holds.iter().any(|h| h.point == *label)
                || coupling.spacers.pulls.contains_key(*label)
        }) || line.spacers.iter().any(|x| here(&x.a) || here(&x.b))
            || line.jumpers.iter().any(|j| {
                j.taps()
                    .any(|t| matches!(t, crate::Tap::Span(r) if here(r)))
            });
        if held {
            return Err(invalid(format!(
                "span {}: a spacer or a jumper hangs on its span points ({}): a broken wire \
                 there is not modelled",
                span + 1,
                on_broken.join(", ")
            )));
        }
    }
    // The wind's side is the line's (as [`solve_section_coupled`]).
    let flipped;
    let case = if against_the_line(line, section) {
        flipped = WeatherCase {
            wind_from: case.wind_from.opposite(),
            ..case.clone()
        };
        &flipped
    } else {
        case
    };
    let cases = Cases {
        broken: &broken,
        partial: &partial,
        ..Cases::one(case)
    };
    solve_cases(line, section, cable, cases, budget, coupling)
}

/// Solves every section of `line` in `case` ([`solve_line_with`]), the
/// wire of span `span` (0 = first) of section `section` broken
/// ([`solve_section_broken`]): the other sections as they are, the broken
/// one on its own (a section sharing strings with others, a TAK, is
/// broken with the others held as solved whole — Simplification). One
/// result per section, in order. Err: no section `section`.
///
/// Expected cost: one line solve and one more section solve.
pub fn solve_line_broken(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    section: &str,
    span: usize,
    budget: &Budget,
) -> Result<Vec<Result<SectionShape, LineError>>, LineError> {
    solve_line_broken_spans(line, library, case, &[(section, vec![span])], budget)
}

/// [`solve_line_broken`] with several wires broken together (decided
/// 2026-11-03): per section listed, its spans (0 = first) broken in one
/// solve ([`solve_section_broken_spans`]); the other sections as they
/// are. A section listed twice has its spans joined. One result per
/// section, in order. Err: a section not in the line.
///
/// Expected cost: one line solve and one more section solve per section
/// listed.
pub fn solve_line_broken_spans(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    broken: &[(&str, Vec<usize>)],
    budget: &Budget,
) -> Result<Vec<Result<SectionShape, LineError>>, LineError> {
    let breaks: Vec<(&str, Vec<Break>)> = broken
        .iter()
        .map(|(section, spans)| (*section, spans.iter().map(|&s| Break::whole(s)).collect()))
        .collect();
    solve_line_breaks(line, library, case, &breaks, budget)
}

/// [`solve_line_broken_spans`] with, per span, the whole phase or some
/// subconductors of the bundle broken ([`solve_section_breaks`], roadmap
/// O22 item 7).
///
/// Expected cost: as there.
pub fn solve_line_breaks(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    broken: &[(&str, Vec<Break>)],
    budget: &Budget,
) -> Result<Vec<Result<SectionShape, LineError>>, LineError> {
    solve_line_breaks_based(line, library, case, broken, budget, &Coupling::default())
}

/// [`solve_line_breaks`], every section solve carrying `base`'s moved
/// structure points and stiffness ([`coupled::carried`]: a broken wire in
/// the coupled solve of calculation level 3, the whole line — the other
/// phases on the same structures hold them, [`flexible`]). With the
/// default: [`solve_line_breaks`] bit for bit.
pub(crate) fn solve_line_breaks_based(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    broken: &[(&str, Vec<Break>)],
    budget: &Budget,
    base: &Coupling,
) -> Result<Vec<Result<SectionShape, LineError>>, LineError> {
    let mut by_section: std::collections::BTreeMap<usize, Vec<Break>> = Default::default();
    for (section, spans) in broken {
        let k = line
            .sections
            .iter()
            .position(|s| s.id == *section)
            .ok_or_else(|| {
                LineError::Invalid(format!("no section {section} to break a wire of"))
            })?;
        by_section.entry(k).or_default().extend(spans);
    }
    // Each section under its routes' parameters (as `solve_line_based`).
    // A set's part (its sections' indices in the line, `at`): the
    // broken sections it holds.
    Ok(crate::parameters::per_set(line, |line, at| {
        let mut results = solve_line_based(line, library, case, budget, base);
        let jumpers = crate::jumper::end_loads(line, case, |id| library.get(id));
        let coupling = Coupling {
            jumpers: Some(jumpers),
            ..coupled::carried(base)
        };
        for (k, &whole) in at.iter().enumerate() {
            let Some(spans) = by_section.get(&whole) else {
                continue;
            };
            let s = &line.sections[k];
            results[k] = match library.get(&s.cable) {
                Some(cable) => solve_section_breaks(line, s, cable, case, spans, budget, &coupling),
                None => Err(LineError::Invalid(format!(
                    "section {}: wire type {} is not in the wire library",
                    s.id, s.cable
                ))),
            };
        }
        results
    }))
}

/// A section in its spans' cases (the wind's side already the line's).
fn solve_cases(
    line: &Line,
    section: &Section,
    cable: &Cable,
    cases: Cases<'_>,
    budget: &Budget,
    coupling: &Coupling,
) -> Result<SectionShape, LineError> {
    use crate::condition::{Condition, Method};
    // Places given by station: as fractions of their spans.
    let section = &*line.section_with_fractions(section);
    // Its local winds (roadmap O15): each span's case with its factor.
    let local = LocalWinds::of(section, cable, cases);
    let cases = match &local {
        Some(l) => l.apply(cases),
        None => cases,
    };
    // The ruling span has one tension for all spans: the case's wind
    // times the largest local factor of the section (on the safe side for
    // the tension; Simplification for the spans with less).
    let rs_case = cases
        .base
        .with_wind_factor(section.largest_wind_factor())
        .with_ice_factor(section.largest_ice_factor());
    // A wind at an angle: the ruling span's one load the largest span's
    // (Conservative, 2026-11-15).
    let rs_case = if section.calculation.method() == Method::Rs && rs_case.oblique().is_some() {
        ruling_span_oblique(line, section, cable, &rs_case, budget)?
    } else {
        rs_case
    };
    // The line's bimetallic model for cables that do not give their own.
    let own = &*line.bimetallic.apply(cable);
    // Its own weight per metre at the stringing temperature; the jumpers
    // take theirs at their own temperature.
    let cable = &*strung_cable(section, own)?;
    let calc = section.calculation;
    let solve = |final_state: Option<&FinalState>| match calc.method() {
        Method::Fe => solve_fe(
            line,
            section,
            cable,
            own,
            cases,
            final_state,
            budget,
            coupling,
        ),
        // Uniform cases only (checked by the callers).
        Method::Rs => solve_rs(line, section, cable, &rs_case, final_state, budget),
    };
    match calc.condition() {
        Condition::Initial => solve(None),
        Condition::Creep => solve(Some(&memo::final_state(
            line,
            section,
            cable,
            Condition::Creep,
            budget,
        )?)),
        Condition::Load => solve(Some(&memo::final_state(
            line,
            section,
            cable,
            Condition::Load,
            budget,
        )?)),
        Condition::MaxSag => {
            // Whichever of the two sags more in this weather case.
            let max_sag = |s: &SectionShape| s.spans.iter().map(|x| x.sag).fold(0.0, f64::max);
            // Only the conditions whose weather case is given; any other
            // failure is the section's.
            let cases = &line.condition_cases;
            let shapes: Vec<SectionShape> = [
                (Condition::Creep, cases.creep.is_some()),
                (Condition::Load, !cases.loads.is_empty()),
            ]
            .into_iter()
            .filter(|(_, given)| *given)
            .map(|(c, _)| solve(Some(&memo::final_state(line, section, cable, c, budget)?)))
            .collect::<Result<_, _>>()?;
            shapes
                .into_iter()
                .max_by(|a, b| max_sag(a).total_cmp(&max_sag(b)))
                .ok_or_else(|| {
                    LineError::Invalid(format!(
                        "section {}: Max Sag needs the weather cases for final after creep or \
                         after load (Criteria › Creep-Stretch)",
                        section.id
                    ))
                })
        }
    }
}

/// A weather case with a wind at an angle as the ruling-span method takes
/// it (one load for every span of the section): the wind across the line
/// whose resultant per metre is the **largest** of the spans' — each
/// span's wind at an angle on its chord by the law, with its vertical part
/// and its friction ([`oblique_span_load`]) — so that the tension is at
/// least the largest span's (Conservative; the plane of the load and the
/// longitudinal parts are left out: Simplification, the finite elements
/// give them).
fn ruling_span_oblique(
    line: &Line,
    section: &Section,
    cable: &Cable,
    case: &WeatherCase,
    budget: &Budget,
) -> Result<WeatherCase, LineError> {
    let prepared = memo::prepared(line, section, cable, budget)?;
    let clamps = &prepared.reference.clamps;
    let wind = WireWind::of(line, section, clamps);
    let load = case.wire_load(cable.diameter, cable.weight());
    let (v, qd) = (load.vertical.si(), load.horizontal.si());
    let largest = clamps
        .windows(2)
        .enumerate()
        .filter_map(|(s, c)| {
            let w = wind.span(case, s)?;
            Some(oblique_span_load(case, cable, c[1] - c[0], &w).norm())
        })
        .fold(0.0_f64, f64::max);
    let across = (largest * largest - v * v).max(0.0).sqrt();
    let factor = if qd > 0.0 { across / qd } else { 0.0 };
    Ok(WeatherCase {
        wind_direction: None,
        wind_pressure: ohl_core::units::Stress::from_si(case.wind_pressure.si() * factor),
        ..case.clone()
    })
}

/// Passes of the secant iteration on the stress-strain curves (exit
/// clause; it converges in 3–6).
const CURVE_PASSES: usize = 30;

/// Finite-element solution of a section in `case`, in the permanent
/// state `final_state` (none: initial).
///
/// Cables with stress-strain curves (non-linear model): the elements stay
/// elastic catenaries with the cable's EA, and each span's unstressed
/// length is set so that, at the span's mean tension, its length is the
/// curves' in the case's material state (initial, after creep or after
/// load: the permanent set comes with it) — a secant iteration on the
/// spans' tensions, re-solved until those lengths stop changing
/// (\\( 10^{-9} \\) relative, at most [`CURVE_PASSES`] solves). The stringing
/// state fixes each span's length at zero strain. Other cables: linear,
/// longer by the final state's permanent stretch.
#[allow(clippy::too_many_arguments)]
fn solve_fe(
    line: &Line,
    section: &Section,
    cable: &Cable,
    jumper_cable: &Cable,
    cases: Cases<'_>,
    final_state: Option<&FinalState>,
    budget: &Budget,
    coupling: &Coupling,
) -> Result<SectionShape, LineError> {
    // The section's case: the jumpers, the rolling, the core branch.
    let case = cases.base;
    // The same in every weather case: from the memo once worked out.
    let prepared = memo::prepared(line, section, cable, budget)?;
    let (layout, estimated_weights) = (prepared.layout.clone(), prepared.weights.clone());
    let mut reference = prepared.reference.clone();
    // The ice and wind per stretched or unstretched metre (the line's
    // calculation options, 2026-10-21).
    reference.loads_per = line.solver.loads_per;
    // How it rolls in the blocks (2026-10-25).
    reference.blocks = line.solver.blocks;
    // A wind at an angle (2026-11-15): the line's direction at its spans
    // and points (none for cases across: those solve as before).
    let oblique = (cases.wind.is_none() && cases.any_oblique())
        .then(|| WireWind::of(line, section, &reference.clamps));
    let cases = match &oblique {
        Some(w) => Cases {
            wind: Some(w),
            ..cases
        },
        None => cases,
    };
    // In the weather case, other sections' clamps in the assemblies pulled
    // as given (held in the stringing state).
    let mut loaded = pulled(&layout, section, coupling);
    // Its structure points moved by the structures' deflection — the
    // coupled solve's, else the line's reference state in use (none: as
    // given).
    support::move_points(&mut loaded, section, line, coupling);
    // The jumpers hanging on its clamps, in the weather case (as the
    // line's calculation options say).
    let estimated;
    let jumpers: &JumperLoadMap = match &coupling.jumpers {
        Some(j) => j,
        None => {
            estimated = crate::jumper::end_loads_on(line, case, &section.cable, jumper_cable);
            &estimated
        }
    };
    let bundle = f64::from(section.bundle.max(1));
    // A clamp fixed to the structure (a wire point without strings, a
    // post's top) passes the jumpers' load straight to it: added to its
    // support's force (the whole bundle's) — it was left out before
    // 2026-11-14, not on the safe side.
    let mut on_fixed: Vec<Vector3<f64>> = vec![Vector3::zeros(); section.points.len()];
    for (k, (h, point)) in loaded.iter_mut().zip(&section.points).enumerate() {
        let Some(f) = jumpers.get(&LoadAt::Clamp(point.clone())) else {
            continue;
        };
        let f = Vector3::new(f[0], f[1], f[2]);
        match h.clamp {
            At::Free(i) => h.free[i].2 += f / bundle,
            At::Fixed(_) => on_fixed[k] = f,
        }
    }
    // (A gap-type conductor: with its outer strands unloaded in this
    // section's stringing state.)
    let curves = match curves_of(cable) {
        Some(_) if cable.is_gap() => Some(memo::gap_mechanics(&prepared, || {
            Ok(strung_section(line, section, cable, budget)?.0.mechanics)
        })?),
        other => other,
    };
    // Curves: each span's tension in the stringing state (still air at the
    // reference temperature), where the reference lengths are cut.
    // (The same in every weather case: from the memo once worked out.)
    let strung = match &curves {
        Some(_) => Some(memo::stringing(
            &prepared,
            &(reference.loads_per, reference.blocks),
            || {
                let stringing = WeatherCase::still(
                    "stringing",
                    ohl_core::units::Temperature::from_celsius(reference.temperature),
                );
                // In the blocks over sheaves the spans' lengths at
                // stringing are the sheaves' sharing of the reference's.
                let at_stringing =
                    in_the_blocks_at_stringing(section, &layout, &reference, cable, budget)?;
                let (b, sol) = solve_built(
                    section,
                    &layout,
                    &at_stringing,
                    cable,
                    Cases::one(&stringing),
                    budget,
                    None,
                )?;
                Ok(span_tensions(&b, &sol))
            },
        )?),
        None => None,
    };
    // Linear: stretched before rolling: in the blocks, the longer wire is
    // shared out again so that the spans keep one horizontal tension.
    // (Curves: their permanent set is in the material state; the creep at
    // elevated temperature lengthens them in the secant below.)
    let stretch = match (&curves, final_state) {
        (None, Some(f)) => f.lengthening(),
        _ => 0.0,
    };
    if stretch != 0.0 {
        reference.lengthen(|_| 1.0 + stretch);
    }
    // Curves: the creep at elevated temperature, a lengthening on top of
    // the material state.
    let hot = match (&curves, final_state) {
        (Some(_), Some(f)) => f.hot_creep,
        _ => 0.0,
    };
    if !section.stringing.clipped() && reference.lengths.len() > 1 {
        reference = rolled(section, &loaded, &reference, cable, cases, budget)?;
    }
    // The spacers it holds and is pulled by (its subconductor's share),
    // and the jumpers hanging on taps on its span points.
    let mut extras = Extras::of(&coupling.spacers, bundle);
    for (at, f) in jumpers.iter() {
        if let LoadAt::Span(r) = at
            && r.section == section.id
        {
            extras.pulls.push((r.point.clone(), v(*f) / bundle));
        }
    }
    let (mut built, mut solution) = solve_built(
        section,
        &loaded,
        &reference,
        cable,
        cases,
        budget,
        Some(&extras),
    )?;
    // Linear bimetallic cables: whether the section is on its core branch.
    let mut on_core_branch = false;
    if let (Some(m), Some(strung)) = (&curves, &strung) {
        use ohl_cables::mechanics::MaterialState;
        use ohl_core::units::{Force, Temperature};
        let material = final_state.map_or(MaterialState::Initial, |f| f.material.clone());
        let ea = cable.axial_stiffness().si();
        // Each span at its own case's temperature.
        let t_strung = reference.temperature;
        let thermal = |s: usize| {
            (cable.thermal_expansion() * (cases.of(s).temperature.celsius() - t_strung)).exp()
        };
        let t_ref = Temperature::from_celsius(reference.temperature);
        let strain = |t: f64, at: Temperature, state: &MaterialState| {
            m.strain(Force::from_si(t), at, state)
                .map_err(|e| LineError::Invalid(format!("section {}: {e}", section.id)))
        };
        // Physical length per unit reference length at stringing, and the
        // curves' strain there (the zero-strain length between them).
        let at_stringing: Vec<(f64, f64)> = strung
            .iter()
            .map(|&t| Ok((1.0 + t / ea, strain(t, t_ref, &MaterialState::Initial)?)))
            .collect::<Result<_, LineError>>()?;
        let base = reference.clone();
        let mut factors = vec![1.0; base.lengths.len()];
        let mut settled = false;
        for _ in 0..CURVE_PASSES {
            // Per wire (a span with subconductors broken: its element
            // carries the share left; its EA has the same share, so the
            // elastic strain is the wire's tension over the wire's EA).
            let tensions = wire_tensions(&built, &solution, cases);
            let mut change: f64 = 0.0;
            for (s, &t) in tensions.iter().enumerate() {
                let (stretched, eps_ref) = at_stringing[s];
                let eps = strain(t, cases.of(s).temperature, &material)?;
                let k = stretched * (1.0 + eps) * (1.0 + hot)
                    / ((1.0 + eps_ref) * thermal(s) * (1.0 + t / ea));
                change = change.max(((k - factors[s]) / factors[s]).abs());
                factors[s] = k;
            }
            if change < 1e-9 {
                settled = true;
                break;
            }
            reference = base.clone();
            reference.lengthen(|s| factors[s]);
            (built, solution) = solve_built(
                section,
                &loaded,
                &reference,
                cable,
                cases,
                budget,
                Some(&extras),
            )?;
        }
        if !settled {
            return Err(LineError::Invalid(format!(
                "section {}: the stress-strain iteration did not settle in {CURVE_PASSES} solves",
                section.id
            )));
        }
    } else if let Some((core, offset)) = core_branch(cable, cases, &reference, &built, &solution) {
        // Bimetallic cables without curves: past the transition, outer
        // strands limited in compression leave the core alone
        // ([`core_branch`]).
        on_core_branch = true;
        reference.lengthen(|_| 1.0 + offset);
        (built, solution) = solve_built(
            section,
            &loaded,
            &reference,
            &core,
            cases,
            budget,
            Some(&extras),
        )?;
    }
    let pos = &solution.positions;
    let mut spans = Vec::with_capacity(built.span_elements.len());
    for (s, elements) in built.span_elements.iter().enumerate() {
        let (a, b) = (pos[built.clamps[s]], pos[built.clamps[s + 1]]);
        if elements.is_empty() {
            // The broken span: no wire (no points, no tension).
            spans.push(SpanShape {
                points: Vec::new(),
                horizontal_tension: 0.0,
                max_tension: 0.0,
                mid_point: p((a + b) / 2.0),
                low_point: p(if a.z < b.z { a } else { b }),
                sag: 0.0,
                surface_radius: 0.0,
                polyline_error: 0.0,
                end_pulls: [[0.0; 3]; 2],
            });
            continue;
        }
        let chord = b - a;
        let horizontal = chord.xy().norm();
        let mut points: Vec<Vector3<f64>> = Vec::new();
        let mut max_tension: f64 = 0.0;
        let mut off: f64 = 0.0;
        for &e in elements {
            let element = &built.model.cables[e];
            let state = &solution.cables[e];
            max_tension = max_tension.max(state.tension_i).max(state.tension_j);
            let d = pos[element.j] - pos[element.i];
            // As solved: its ice and wind per stretched metre included.
            let props = solution.cable_properties(&built.model, e);
            let samples = props.shape(d, state, 64);
            // Each element a catenary of its own H and load.
            off = off.max(polyline_error(
                &samples,
                state.horizontal / props.load.norm(),
            ));
            let skip = usize::from(!points.is_empty());
            points.extend(samples.into_iter().skip(skip).map(|q| pos[element.i] + q));
        }
        // Mid-point at half the horizontal clamp distance (interpolated).
        let along = |q: &Vector3<f64>| (q - a).xy().dot(&chord.xy()) / horizontal;
        let half = horizontal / 2.0;
        let mid = points
            .windows(2)
            .find(|w| along(&w[0]) <= half && half <= along(&w[1]))
            .map(|w| {
                let (t0, t1) = (along(&w[0]), along(&w[1]));
                let f = if t1 > t0 {
                    (half - t0) / (t1 - t0)
                } else {
                    0.0
                };
                w[0] + (w[1] - w[0]) * f
            })
            .unwrap_or(a + chord / 2.0);
        let low = *points
            .iter()
            .min_by(|x, y| x.z.total_cmp(&y.z))
            .expect("points");
        let sag = crate::jumper::sag_below_chord(&points, a, b);
        // Per wire: with subconductors broken the element carries the
        // share of the bundle left.
        let left = cases.remaining(s);
        spans.push(SpanShape {
            surface_radius: cases.of(s).iced_diameter(cable.diameter).si() / 2.0,
            polyline_error: off,
            points: points.iter().map(|q| p(*q)).collect(),
            horizontal_tension: solution.cables[elements[0]].horizontal / left,
            max_tension: max_tension / left,
            mid_point: p(mid),
            low_point: p(low),
            sag,
            // The whole bundle's (the model is one subconductor).
            end_pulls: {
                let n = f64::from(section.bundle.max(1));
                let last = elements[elements.len() - 1];
                [
                    p(solution.cables[elements[0]].force_i * n),
                    p(solution.cables[last].force_j * n),
                ]
            },
        });
    }
    // Forces of the whole bundle (the model is one subconductor).
    let bundle = f64::from(section.bundle.max(1));
    let mut flags = Vec::new();
    let strings: Vec<Vec<StringState>> = built
        .members
        .iter()
        .zip(&loaded)
        .enumerate()
        .map(|(k, (trusses, holder))| {
            // (A post that gives way: its springs are no strings.)
            let trusses = match holder.shape {
                Shape::Post => &[],
                _ => &trusses[..],
            };
            trusses
                .iter()
                .zip(&holder.members)
                .map(|((label, t), m)| {
                    let truss = &built.model.trusses[*t];
                    let force = solution.truss_forces[*t] * bundle;
                    let (top, bottom) = (pos[truss.i], pos[truss.j]);
                    let slack = truss.tension_only
                        && (bottom - top).norm() < truss.unstressed_length * (1.0 - 1e-9);
                    let over = m.compression.is_some_and(|c| -force > c);
                    if over {
                        flags.push(format!(
                            "{} string {label}: {:.0} N of compression, more than the {:.0} N it may take",
                            section.points[k].structure,
                            -force,
                            m.compression.unwrap_or(0.0)
                        ));
                    }
                    StringState {
                        label: label.clone(),
                        top: p(top),
                        bottom: p(bottom),
                        force,
                        slack,
                        over,
                        limits: m.limits,
                        strain: m.strain,
                        swing: crate::swing(m.orientation_deg, p(top), p(bottom)),
                    }
                })
                .collect()
        })
        .collect();
    let spacer_states: Vec<SpacerState> = built
        .spacers
        .iter()
        .map(|(h, truss, fixed)| {
            let element = &built.model.trusses[*truss];
            let (here, there) = (pos[element.i], pos[*fixed]);
            // The whole bundle's.
            let force = solution.truss_forces[*truss] * bundle;
            let towards = there - here;
            let u = if towards.norm() > 0.0 {
                towards / towards.norm()
            } else {
                Vector3::zeros()
            };
            let slack = h.tension_only && force <= 0.0 && towards.norm() < h.length;
            let over = h.compression.is_some_and(|c| -force > c);
            if over {
                flags.push(format!(
                    "spacer {}: {:.0} N of compression, more than the {:.0} N it may take",
                    h.id,
                    -force,
                    h.compression.unwrap_or(0.0)
                ));
            }
            SpacerState {
                id: h.id.clone(),
                ends: [p(here), p(there)],
                force,
                // Tension pulls the other end towards this one.
                on_other: p(-u * force),
                slack,
                over,
            }
        })
        .collect();
    // States beyond the stress-strain curves' range (2026-10-22): the
    // strain at each span's largest tension, in the case's material state.
    if let Some(m) = &curves {
        use ohl_cables::mechanics::MaterialState;
        use ohl_core::units::{Force, Temperature};
        let material = final_state.map_or(MaterialState::Initial, |f| f.material.clone());
        for (k, span) in spans.iter().enumerate() {
            let at = Temperature::from_celsius(cases.of(k).temperature.celsius());
            if let Ok(e) = m.strain(Force::from_si(span.max_tension), at, &material) {
                for r in m.beyond_range(e, at) {
                    flags.push(format!("span {}: stress-strain {r}", k + 1));
                }
            }
        }
    }
    // Bimetallic cables: the spans past the knee point (roadmap O22
    // item 1), at each span's mean tension.
    flags.extend(knee_flags_fe(
        cable,
        curves.as_ref(),
        final_state,
        cases,
        reference.temperature,
        on_core_branch,
        &wire_tensions(&built, &solution, cases),
    ));
    // Above the wire's strength (decided 2026-10-22).
    flags.extend(rts_flags(&spans, cable));
    // What the permanent state says of itself (the creep at elevated
    // temperature: the user's law, or none).
    flags.extend(final_state.iter().flat_map(|f| f.notes.iter().cloned()));
    // The suspension strings the wire lifts (decision 2026-12-17).
    let lifted = lifted::lifted_strings(section, &loaded, &built, &solution, bundle, budget);
    flags.extend(lifted.iter().map(LiftedString::flag));
    for k in cases.broken {
        flags.push(format!("span {}: the wire broken (roadmap O9)", k + 1));
    }
    let n = section.bundle.max(1);
    for (k, left, carried) in cases.partial {
        let broken = n - (left * f64::from(n)).round() as u32;
        flags.push(partial_break_flag(*k, broken, n, carried > left));
    }
    // Its stiffness at its structure points, when asked (calculation
    // levels 3 and 4).
    let support_stiffness = if coupling.stiffness {
        match support::stiffness(&built, &solution, &loaded, section, bundle) {
            Ok(k) => Some(k),
            Err(e) => {
                flags.push(format!("support stiffness not found: {e}"));
                None
            }
        }
    } else {
        None
    };
    Ok(SectionShape {
        support_stiffness,
        broken: cases.broken.first().copied(),
        broken_spans: cases.broken.to_vec(),
        section: section.id.clone(),
        clamps: built.clamps.iter().map(|&c| p(pos[c])).collect(),
        spans,
        strings,
        iterations: solution.iterations,
        estimated_weights,
        attachment_loads: built
            .supports
            .iter()
            .zip(&loaded)
            .zip(&built.dead)
            .enumerate()
            .map(|(k, ((nodes, holder), dead))| {
                if !holder.reports {
                    return Vec::new();
                }
                if *dead {
                    return hanging_loads(holder, &reference, k, cases, bundle);
                }
                // A hinge holding its post by friction (2026-11-15): in the
                // model a force across the post at the clamp; on the
                // structure it is the post's base's, with its moment there
                // (the force reversed, carried down the post).
                let hinge = built.hinges[k].as_ref();
                let supports: Vec<Support> = nodes
                    .iter()
                    .map(|(label, n)| {
                        let mut force = -solution.reactions[*n] * bundle;
                        for (_, push) in built.top_wind.iter().filter(|(at, _)| at == n) {
                            force += push * bundle;
                        }
                        let mut moment = Vector3::zeros();
                        if *n == built.clamps[k] {
                            force += on_fixed[k];
                        }
                        if let Some(h) = hinge.filter(|h| h.base == *label) {
                            let lever = pos[built.clamps[k]] - h.base_at;
                            force -= h.force * bundle;
                            moment -= lever.cross(&h.force) * bundle;
                        }
                        Support {
                            label: label.clone(),
                            at: p(pos[*n]),
                            force: p(force),
                            moment: p(moment),
                        }
                    })
                    .collect();
                match holder.shape {
                    Shape::Post => post_support(holder, pos[built.clamps[k]], &supports),
                    _ => supports,
                }
            })
            .collect(),
        flags,
        lifted,
        pulls: (0..built.clamps.len())
            .map(|k| p(clamp_pull(&built, &solution, k) * bundle))
            .collect(),
        nodes: built
            .free
            .iter()
            .map(|nodes| {
                nodes
                    .iter()
                    .map(|(label, n)| (label.clone(), p(pos[*n])))
                    .collect()
            })
            .collect(),
        span_points: built
            .span_points
            .iter()
            .map(|(label, n)| (label.clone(), p(pos[*n])))
            .collect(),
        spacers: spacer_states,
        hinges: built
            .hinges
            .iter()
            .map(|h| {
                h.as_ref().map(|h| HingeState {
                    post: h.post.clone(),
                    base: h.base.clone(),
                    moment: h.moment.abs() * bundle,
                    stuck: h.stuck,
                    turn_deg: h.turn.to_degrees(),
                })
            })
            .collect(),
    })
}

/// The flags of the spans of a bimetallic cable past its knee point in
/// the finite-element solution ([`crate::bimetallic::past_knee_flag`]),
/// from each span's mean tension `tensions` (N; 0: a broken span, no
/// flag) at its own case's temperature:
///
/// - with curves, the outer strands' state of the curves in the case's
///   material state ([`ohl_cables::mechanics::Mechanics::outer_state`]);
/// - without, on the core branch ([`core_branch`], one per section) every
///   span at its limit or slack; else the closed form of the composite
///   ([`crate::bimetallic::linear_outer_state`], from the stringing
///   temperature `strung_at`, °C).
fn knee_flags_fe(
    cable: &Cable,
    curves: Option<&ohl_cables::mechanics::Mechanics>,
    final_state: Option<&FinalState>,
    cases: Cases<'_>,
    strung_at: f64,
    on_core_branch: bool,
    tensions: &[f64],
) -> Vec<String> {
    use ohl_cables::mechanics::{MaterialState, OuterState};
    // (A gap type is past its knee above its stringing temperature by its
    // nature: said once per line, not per span.)
    if cable.core.is_none() || cable.is_gap() {
        return Vec::new();
    }
    let material = final_state.map_or(MaterialState::Initial, |f| f.material.clone());
    let state_of = |s: usize, tension: f64| -> Option<OuterState> {
        let temperature = cases.of(s).temperature;
        match curves {
            Some(m) => m
                .outer_state(
                    ohl_core::units::Force::from_si(tension),
                    temperature,
                    &material,
                )
                .ok()
                .flatten(),
            None if on_core_branch => {
                let limit = cable.outer_compression_limit_with_curves();
                Some(if limit > 0.0 {
                    OuterState::AtLimit(limit / cable.area().si())
                } else {
                    OuterState::Slack
                })
            }
            None => crate::bimetallic::linear_outer_state(
                cable,
                tension,
                temperature.celsius() - strung_at,
            ),
        }
    };
    tensions
        .iter()
        .enumerate()
        .filter(|(_, t)| **t > 0.0)
        .filter_map(|(s, &t)| crate::bimetallic::past_knee_flag(s, state_of(s, t)?))
        .collect()
}

/// The core branch of a bimetallic cable, when its outer strands are in
/// more compression than they may carry (the cable's bimetallic
/// behaviour) at the mean tension of the composite solution: the
/// cable as the core alone (outer strands without stiffness: the core's
/// \\( EA \\) and expansion), and the extra strain of the outer strands'
/// constant compressive load \\( L \\): \\( \varepsilon = (T + L) / EA_c +
/// \alpha_c \Delta t \\). One branch per section (its tension varies
/// little).
fn core_branch(
    cable: &Cable,
    cases: Cases<'_>,
    reference: &Reference,
    built: &Built,
    solution: &ohl_wirefe::Solution,
) -> Option<(Cable, f64)> {
    let case = cases.base;
    // The same limit as the ruling-span path and the jumpers (curves
    // included).
    let limit = cable.outer_compression_limit_with_curves();
    let core_part = cable.core.as_ref()?;
    if !limit.is_finite() {
        return None;
    }
    // Per wire: a span with subconductors broken carries the share left.
    let elements: Vec<(usize, f64)> = built
        .span_elements
        .iter()
        .enumerate()
        .flat_map(|(s, elements)| elements.iter().map(move |&e| (e, cases.remaining(s))))
        .collect();
    let tension = elements
        .iter()
        .map(|&(e, left)| {
            0.5 * (solution.cables[e].tension_i + solution.cables[e].tension_j) / left
        })
        .sum::<f64>()
        / elements.len().max(1) as f64;
    let dt = case.temperature.celsius() - reference.temperature;
    let strain = tension / cable.axial_stiffness().si() + cable.thermal_expansion() * dt;
    let outer = cable.outer.axial_stiffness().si() * (strain - cable.outer.thermal_expansion * dt);
    if outer >= -limit {
        return None;
    }
    let mut core = cable.clone();
    core.outer.modulus = ohl_core::units::Stress::ZERO;
    Some((core, limit / core_part.axial_stiffness().si()))
}

/// Per section of `line` (by id), whether it runs against the line's
/// direction (its first to last wire point against the direction, at
/// their middle, of the alignment its spans are measured on
/// (each span on the first alignment holding both its structures, the
/// section on the one holding most of its spans), the routes made once):
/// the sections solved with the wind's side swapped. A section whose
/// answer differs between two versions of a line is solved again (its
/// wind's side).
///
/// The same answer as asking each section's alignment for its nearest
/// segment, found through a grid of the routes' segments (country server,
/// phase 3: the whole line's sections against thousands of segments were
/// seconds): the nearest segment of the alignment is the same one (the
/// first of the nearest in its order), its distance worked out the same
/// way.
pub fn sections_against_the_line(line: &Line) -> std::collections::BTreeMap<String, bool> {
    Sides::of(line).against()
}

/// One section's wind side: whether it runs against the line, the middle
/// of its ends (none: an end not found), its distance to the segment its
/// side is taken from (infinite: none), the alignment its spans are
/// measured on ([`measured_on`]) and whether the side is taken from it
/// (else, it having no segment or none being given, from the nearest
/// segment of every alignment).
#[derive(Debug, Clone, Copy, PartialEq)]
struct SideOf {
    against: bool,
    mid: Option<[f64; 2]>,
    dist: f64,
    on: Option<usize>,
    from_on: bool,
}

/// The wind sides of a line's sections ([`sections_against_the_line`]),
/// kept up to date through edits (country server, phase 3): an edit moving
/// a route's points works out again only the sections whose nearest
/// segment may change — those whose middle is as near to a segment that
/// changed as to their nearest one — and those whose ends moved.
///
/// The route views ([`Line::alignment_views`]) and the alignments holding
/// each structure are kept with them (O17, C1's question 1, decided
/// 2026-12-10): an edit makes again only the views it can reach
/// ([`Sides::update`]).
#[derive(Debug, Clone)]
pub struct Sides {
    grid: SegmentGrid,
    /// The route views of the line as it is now.
    views: std::sync::Arc<Vec<crate::route::AlignmentView>>,
    /// The views holding each structure ([`holding_of`] the views).
    holding: std::sync::Arc<Holding>,
    /// The structures' places, for the views made again one by one.
    places: crate::route::StructurePlaces,
    /// The views the last update made again (every one: made whole).
    remade: Vec<usize>,
    of: std::collections::HashMap<String, SideOf>,
    /// The sections' middles in the grid's cells.
    mids: std::collections::HashMap<(i64, i64), std::collections::BTreeSet<String>>,
    /// At least every section's distance to its nearest segment (up to
    /// [`Sides::FAR`]).
    reach: f64,
    /// The sections farther than [`Sides::FAR`] from every segment (or with
    /// none): worked out again whenever a segment changes.
    far: std::collections::BTreeSet<String>,
}

impl Sides {
    /// Sections farther than this from every route segment are worked out
    /// again whenever a segment changes, m.
    const FAR: f64 = 20_000.0;

    /// The sides of every section of `line`.
    pub fn of(line: &Line) -> Self {
        let views = line.views();
        let holding = line.holding_in(&views);
        let mut sides = Self {
            grid: SegmentGrid::of(line),
            views: views.clone(),
            holding: holding.clone(),
            places: crate::route::StructurePlaces::of(line),
            remade: Vec::new(),
            of: Default::default(),
            mids: Default::default(),
            reach: 0.0,
            far: Default::default(),
        };
        let mut structures: std::collections::HashMap<&str, &crate::Structure> =
            std::collections::HashMap::with_capacity(line.structures.len());
        for s in &line.structures {
            structures.entry(s.id.as_str()).or_insert(s);
        }
        let wire =
            |p: &crate::SectionPoint| structures.get(p.structure.as_str())?.wire_at_set(p.set);
        for s in &line.sections {
            let ends = (|| Some((wire(s.points.first()?)?, wire(s.points.last()?)?)))();
            let on = measured_on(s, &holding);
            let side = sides.side_of(ends.map(|(a, b)| (a.position, b.position)), on);
            // (Of an id given twice, the last: as a map of them keeps it.)
            sides.remove(&s.id);
            sides.put(&s.id, side);
        }
        sides
    }

    /// Whether each section runs against the line (by id).
    pub fn against(&self) -> std::collections::BTreeMap<String, bool> {
        self.of
            .iter()
            .map(|(id, s)| (id.clone(), s.against))
            .collect()
    }

    /// The side of a section with wire ends `ends`, its spans measured on
    /// alignment `on` ([`measured_on`]).
    fn side_of(&self, ends: Option<(crate::Point, crate::Point)>, on: Option<usize>) -> SideOf {
        let Some((a, b)) = ends else {
            return SideOf {
                against: false,
                mid: None,
                dist: f64::INFINITY,
                on,
                from_on: false,
            };
        };
        let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
        let own = on.and_then(|k| self.grid.nearest(mid, Some(k)));
        let from_on = own.is_some();
        match own.or_else(|| self.grid.nearest(mid, None)) {
            Some((dist, d)) => SideOf {
                against: (b[0] - a[0]) * d[0] + (b[1] - a[1]) * d[1] < 0.0,
                mid: Some(mid),
                dist,
                on,
                from_on,
            },
            None => SideOf {
                against: false,
                mid: Some(mid),
                dist: f64::INFINITY,
                on,
                from_on,
            },
        }
    }

    fn cell(&self, at: [f64; 2]) -> (i64, i64) {
        (
            (at[0] / self.grid.cell).floor() as i64,
            (at[1] / self.grid.cell).floor() as i64,
        )
    }

    fn put(&mut self, id: &str, side: SideOf) {
        if let Some(m) = side.mid {
            if side.dist > Self::FAR {
                self.far.insert(id.to_owned());
            } else {
                self.reach = self.reach.max(side.dist);
            }
            let c = self.cell(m);
            self.mids.entry(c).or_default().insert(id.to_owned());
        }
        self.of.insert(id.to_owned(), side);
    }

    fn remove(&mut self, id: &str) -> Option<SideOf> {
        let side = self.of.remove(id)?;
        if let Some(m) = side.mid {
            let c = self.cell(m);
            if let Some(ids) = self.mids.get_mut(&c) {
                ids.remove(id);
                if ids.is_empty() {
                    self.mids.remove(&c);
                }
            }
            self.far.remove(id);
        }
        Some(side)
    }

    /// Each section's middle of its ends and the alignment it is measured
    /// on, as text (by id): the tests' check that what is kept equals what
    /// is worked out from scratch.
    #[doc(hidden)]
    pub fn debug_state(&self) -> std::collections::BTreeMap<String, String> {
        self.of
            .iter()
            .map(|(k, v)| (k.clone(), format!("{:?} {:?}", v.mid, v.on)))
            .collect()
    }

    /// The views (indices) the last [`Sides::update`] made again: for the
    /// measurements.
    #[doc(hidden)]
    pub fn remade(&self) -> &[usize] {
        &self.remade
    }

    /// The route views kept ([`Line::alignment_views`] of the line as it
    /// is now).
    pub fn views(&self) -> &std::sync::Arc<Vec<crate::route::AlignmentView>> {
        &self.views
    }

    /// Whether the route views kept, and the alignments holding each
    /// structure, are those of `line` made whole
    /// ([`Line::alignment_views`]): the tests' and the session's check of
    /// what is kept.
    #[doc(hidden)]
    pub fn check_views(&self, line: &Line) -> Result<(), String> {
        let whole = line.alignment_views_searched();
        if *self.views != whole {
            let k = (0..whole.len().max(self.views.len()))
                .find(|&k| self.views.get(k) != whole.get(k))
                .unwrap_or(0);
            return Err(format!(
                "the route views kept differ from those made whole (alignment {k}: kept {:?}, whole {:?})",
                self.views.get(k).map(|v| (&v.id, &v.structures, &v.away)),
                whole.get(k).map(|v| (&v.id, &v.structures, &v.away)),
            ));
        }
        if *self.holding != holding_of(&whole) {
            return Err("the alignments holding the structures kept differ".into());
        }
        Ok(())
    }

    /// Brings the sides up to date with `line` (indexed by `index`) after
    /// an edit: `before` gives each object the edit changed as it was —
    /// its kind, id, the object and its place in its list (none: added) —
    /// as for [`views_may_change`]; `moved`: the sections changed, added,
    /// deleted or through a structure changed. Gives the sections of
    /// `line` whose side differs from before (or that are new).
    ///
    /// The alignment a section's spans are measured on
    /// can change for sections far from the edit (a structure moved off an
    /// alignment takes off the run of towers reached through it: roadmap
    /// O35). After an edit that may change which structures the alignments
    /// hold ([`views_may_change`]) only the route views it can reach are
    /// made again (O17, C1's question 1, decided 2026-12-10: those of the
    /// alignments a structure changed was or may now be on, the
    /// alignments holding a structure of a section changed, an alignment
    /// changed and those of its route, the alignments through a point
    /// changed and those of their routes), each on its own
    /// (`Line::alignment_views_at`: the same views as the whole line's,
    /// bit for bit), and only the sections through a structure whose
    /// alignments changed are worked out again. An alignment added,
    /// deleted or put in another place, or an edit reaching more than
    /// half of them, makes every view again. After any other edit (a
    /// tension, a wire type, a structure's type: decided 2026-12-06,
    /// roadmap O35) every section keeps the alignment it is measured on
    /// and only the sections `moved` are worked out again.
    pub fn update<'a>(
        &mut self,
        line: &Line,
        index: &crate::index::LineIndex,
        moved: &std::collections::BTreeSet<String>,
        before: impl IntoIterator<
            Item = (
                crate::index::Of,
                &'a str,
                Option<(&'a crate::index::Item, usize)>,
            ),
        >,
    ) -> std::collections::BTreeSet<String> {
        use crate::index::Of;
        type Key = ((usize, usize), [u64; 2], [u64; 2]);
        let key = |s: &Segment| -> Key { (s.0, s.1.map(f64::to_bits), s.2.map(f64::to_bits)) };
        let before: Vec<Changed<'_>> = before.into_iter().collect();
        let routes = before
            .iter()
            .any(|(of, ..)| matches!(of, Of::Route | Of::Alignment | Of::AlignmentPoint));
        let grid = routes.then(|| SegmentGrid::of(line));
        for (of, id, _) in &before {
            if *of == Of::Structure {
                match index.structure(line, id) {
                    Some(s) => self.places.put(id, s.position),
                    None => self.places.remove(id),
                }
            }
        }
        let mut todo = moved.clone();
        self.remade.clear();
        match self.reach(line, index, &before, grid.as_ref().unwrap_or(&self.grid)) {
            Reach::Nothing => {}
            Reach::Whole => {
                self.remade.extend(0..line.alignments.len());
                let views = std::sync::Arc::new(line.alignment_views_searched());
                self.holding = std::sync::Arc::new(holding_of(&views));
                self.views = views;
                for s in &line.sections {
                    let on = measured_on(s, &self.holding);
                    if self.of.get(&s.id).is_none_or(|x| x.on != on) {
                        todo.insert(s.id.clone());
                    }
                }
            }
            Reach::These(ks) => {
                let ks: Vec<usize> = ks.into_iter().collect();
                let made = line.alignment_views_at(&ks, index, &self.places);
                self.remade.clone_from(&ks);
                let views = std::sync::Arc::make_mut(&mut self.views);
                let holding = std::sync::Arc::make_mut(&mut self.holding);
                // The alignments of each structure touched, as they were.
                let mut was: std::collections::HashMap<String, Vec<usize>> = Default::default();
                for (&k, view) in ks.iter().zip(made) {
                    let old = std::mem::replace(&mut views[k], view);
                    for id in &old.structures {
                        was.entry(id.clone())
                            .or_insert_with(|| holding.get(id).cloned().unwrap_or_default());
                        if let Some(v) = holding.get_mut(id) {
                            v.retain(|x| *x != k);
                            if v.is_empty() {
                                holding.remove(id);
                            }
                        }
                    }
                    for id in &views[k].structures {
                        was.entry(id.clone())
                            .or_insert_with(|| holding.get(id).cloned().unwrap_or_default());
                        let v = holding.entry(id.clone()).or_default();
                        if let Err(at) = v.binary_search(&k) {
                            v.insert(at, k);
                        }
                    }
                }
                // The sections through a structure whose alignments
                // changed: their alignment worked out again.
                for (id, old) in was {
                    if holding.get(&id).map_or(&[][..], Vec::as_slice) == old.as_slice() {
                        continue;
                    }
                    for sid in index.referrers_of(Of::Structure, &id, Of::Section) {
                        if let Some(s) = index.section(line, sid)
                            && self
                                .of
                                .get(sid)
                                .is_none_or(|x| x.on != measured_on(s, holding))
                        {
                            todo.insert(sid.clone());
                        }
                    }
                }
            }
        }
        if let Some(grid) = grid {
            // Those whose alignment had no segment: it may have now.
            todo.extend(
                self.of
                    .iter()
                    .filter(|(_, x)| x.on.is_some() && !x.from_on)
                    .map(|(id, _)| id.clone()),
            );
            let old: std::collections::HashSet<Key> = self.grid.segments.iter().map(key).collect();
            let new: std::collections::HashSet<Key> = grid.segments.iter().map(key).collect();
            let changed: Vec<([f64; 2], [f64; 2], f64)> = self
                .grid
                .segments
                .iter()
                .filter(|s| !new.contains(&key(s)))
                .chain(grid.segments.iter().filter(|s| !old.contains(&key(s))))
                .map(|s| (s.1, s.2, s.3))
                .collect();
            if !changed.is_empty() {
                todo.extend(self.far.iter().cloned());
                for (w0, [dx, dy], len2) in changed {
                    let mut near = |id: &String| {
                        let side = self.of[id];
                        let Some(m) = side.mid else { return };
                        let t =
                            (((m[0] - w0[0]) * dx + (m[1] - w0[1]) * dy) / len2).clamp(0.0, 1.0);
                        let dist = (m[0] - w0[0] - t * dx).hypot(m[1] - w0[1] - t * dy);
                        if dist <= side.dist {
                            todo.insert(id.clone());
                        }
                    };
                    let (w1, r) = ([w0[0] + dx, w0[1] + dy], self.reach);
                    let lo = [0, 1].map(|k| w0[k].min(w1[k]) - r);
                    let hi = [0, 1].map(|k| w0[k].max(w1[k]) + r);
                    // The sections in the cells around it, or every one
                    // where that is less to look at.
                    let most = self.mids.len() as u64;
                    match Cells::touched(lo, hi, self.grid.cell, most) {
                        Some(cells) => cells
                            .iter()
                            .filter_map(|c| self.mids.get(&c))
                            .flatten()
                            .for_each(&mut near),
                        None => self.mids.values().flatten().for_each(&mut near),
                    }
                }
            }
            self.grid = grid;
        }
        let mut out = std::collections::BTreeSet::new();
        for id in todo {
            let old = self.remove(&id);
            let Some(s) = index.section(line, &id) else {
                continue;
            };
            let ends = (|| {
                Some((
                    index.wire_point(line, s.points.first()?)?.position,
                    index.wire_point(line, s.points.last()?)?.position,
                ))
            })();
            let on = measured_on(s, &self.holding);
            let side = self.side_of(ends, on);
            if old.map(|o| o.against) != Some(side.against) {
                out.insert(id.clone());
            }
            self.put(&id, side);
        }
        out
    }
}

/// An object an edit changed as it was: its kind, id, the object and its
/// place in its list (none: added).
type Changed<'a> = (
    crate::index::Of,
    &'a str,
    Option<(&'a crate::index::Item, usize)>,
);

/// Which route views an edit can change ([`Sides::reach`]).
#[derive(Debug, Clone, PartialEq)]
enum Reach {
    /// None.
    Nothing,
    /// Those of these alignments (indices in the line's list).
    These(std::collections::BTreeSet<usize>),
    /// Any (every view made again).
    Whole,
}

impl Sides {
    /// The route views an edit can change (O17, C1's question 1, decided
    /// 2026-12-10), the kept views and holding being those of the line
    /// before it: `before` as for [`Sides::update`], `line` (indexed by
    /// `index`) after it, `grid` its routes' segments.
    ///
    /// A view is made of its alignment and points, the structures on it
    /// and their spans. A structure is on an alignment tied to one of its
    /// points, as the nearest alignment of a route it gives, within
    /// [`crate::route::NEAR_ALIGNMENT`] of a free point, or reached along
    /// it by a span from a structure on it; what stands on no alignment
    /// changes no view. So the views an edit changes are among: for a
    /// structure moved, added, deleted, put in another place of the list
    /// or given other routes, those holding it before and those it may be
    /// on now (tied to one of their points, of a route it gives, within
    /// reach of its place when it gives none); for a section through
    /// other structures (or added, deleted, put in another place), those
    /// holding any of its structures before (a run of towers reached
    /// through a span starts at a structure on the alignment before the
    /// edit); for an alignment changed in its place, it and the
    /// alignments of its route before and after (the nearest alignment of
    /// a route); for a point, the alignments through it and those of
    /// their routes; for a route, its alignments.
    fn reach(
        &self,
        line: &Line,
        index: &crate::index::LineIndex,
        before: &[Changed<'_>],
        grid: &SegmentGrid,
    ) -> Reach {
        use crate::index::{Item, Of};
        let n = line.alignments.len();
        if self.views.len() != n {
            return Reach::Whole;
        }
        let finite = |p: crate::Point| p.iter().all(|v| v.is_finite());
        let mut ks = std::collections::BTreeSet::new();
        let of_route = |r: &str, ks: &mut std::collections::BTreeSet<usize>| {
            ks.extend(
                index
                    .referrers_of(Of::Route, r, Of::Alignment)
                    .filter_map(|id| index.position(Of::Alignment, id)),
            );
        };
        let held = |id: &str, ks: &mut std::collections::BTreeSet<usize>| {
            ks.extend(self.holding.get(id).into_iter().flatten().copied());
        };
        let mut any = false;
        for &(of, id, was) in before {
            match of {
                Of::Jumper | Of::Spacer => {}
                Of::Route => {
                    any = true;
                    of_route(id, &mut ks);
                }
                Of::Alignment => {
                    any = true;
                    let (Some((Item::Alignment(old), k0)), Some(k1)) =
                        (was, index.position(Of::Alignment, id))
                    else {
                        return Reach::Whole;
                    };
                    if k0 != k1 {
                        return Reach::Whole;
                    }
                    ks.insert(k1);
                    of_route(&old.route, &mut ks);
                    of_route(&line.alignments[k1].route, &mut ks);
                }
                Of::AlignmentPoint => {
                    any = true;
                    for a in index.referrers_of(Of::AlignmentPoint, id, Of::Alignment) {
                        if let Some(k) = index.position(Of::Alignment, a) {
                            ks.insert(k);
                            of_route(&line.alignments[k].route, &mut ks);
                        }
                    }
                }
                Of::Structure => {
                    let old = match was {
                        Some((Item::Structure(s), k0)) => Some((s, k0)),
                        Some(_) => return Reach::Whole,
                        None => None,
                    };
                    let now = index
                        .position(Of::Structure, id)
                        .map(|k| (&line.structures[k], k));
                    if let (Some((a, k0)), Some((b, k1))) = (old, now)
                        && k0 == k1
                        && a.position == b.position
                        && a.routes == b.routes
                    {
                        continue;
                    }
                    any = true;
                    if let Some((a, _)) = old {
                        if !finite(a.position) {
                            return Reach::Whole;
                        }
                        held(id, &mut ks);
                    }
                    if let Some((s, _)) = now {
                        if !finite(s.position) {
                            return Reach::Whole;
                        }
                        for p in index.referrers_of(Of::Structure, id, Of::AlignmentPoint) {
                            ks.extend(
                                index
                                    .referrers_of(Of::AlignmentPoint, p, Of::Alignment)
                                    .filter_map(|a| index.position(Of::Alignment, a)),
                            );
                        }
                        if s.routes.is_empty() {
                            ks.extend(
                                grid.alignments_near(
                                    s.position,
                                    crate::route::NEAR_ALIGNMENT + 1.0,
                                ),
                            );
                        } else {
                            for r in &s.routes {
                                of_route(r, &mut ks);
                            }
                        }
                    }
                }
                Of::Section => {
                    let old = match was {
                        Some((Item::Section(s), k0)) => Some((&**s, k0)),
                        Some(_) => return Reach::Whole,
                        None => None,
                    };
                    let now = index
                        .position(Of::Section, id)
                        .map(|k| (&line.sections[k], k));
                    if let (Some((a, k0)), Some((b, k1))) = (old, now)
                        && k0 == k1
                        && a.points
                            .iter()
                            .map(|p| &p.structure)
                            .eq(b.points.iter().map(|p| &p.structure))
                    {
                        continue;
                    }
                    any = true;
                    for (s, _) in old.into_iter().chain(now) {
                        for p in &s.points {
                            held(&p.structure, &mut ks);
                        }
                    }
                }
            }
        }
        if !any {
            Reach::Nothing
        } else if ks.len() > 64 && 2 * ks.len() > n {
            Reach::Whole
        } else {
            Reach::These(ks)
        }
    }
}

/// Whether an edit may change which structures the alignments hold
/// ([`Line::alignment_views`]), and so the alignment a section's spans are
/// measured on (`measured_on`): `before` gives each object the edit
/// changed as it was — its kind, id, the object and its place in its list
/// (none: added) — and `line`, indexed by `index`, is the line after it.
/// A route, alignment or alignment point changed; a structure added,
/// deleted, put in another place of the list, moved or given other routes;
/// a section added, deleted, put in another place or through other
/// structures — yes. Anything else (a tension, a wire type, a structure's
/// type, a jumper, a spacer) — no (roadmap O35, decided 2026-12-06).
pub fn views_may_change<'a>(
    line: &Line,
    index: &crate::index::LineIndex,
    before: impl IntoIterator<
        Item = (
            crate::index::Of,
            &'a str,
            Option<(&'a crate::index::Item, usize)>,
        ),
    >,
) -> bool {
    use crate::index::{Item, Of};
    before.into_iter().any(|(of, id, was)| {
        let now = || Some((index.get(line, of, id)?, index.position(of, id)?));
        match of {
            Of::Route | Of::Alignment | Of::AlignmentPoint => true,
            Of::Jumper | Of::Spacer => false,
            Of::Structure | Of::Section => {
                let (Some((old, k0)), Some((new, k1))) = (was, now()) else {
                    return true;
                };
                k0 != k1
                    || match (old, &new) {
                        (Item::Structure(a), Item::Structure(b)) => {
                            a.position != b.position || a.routes != b.routes
                        }
                        (Item::Section(a), Item::Section(b)) => !a
                            .points
                            .iter()
                            .map(|p| &p.structure)
                            .eq(b.points.iter().map(|p| &p.structure)),
                        _ => true,
                    }
            }
        }
    })
}

/// A segment of a route's centreline: (alignment, segment) order, start,
/// delta, length², length.
type Segment = ((usize, usize), [f64; 2], [f64; 2], f64, f64);

/// The routes' centreline segments (each alignment's points, as
/// [`Line::alignment_views`] gives them) in square cells, to find the
/// nearest to a point without measuring every one.
#[derive(Debug, Clone)]
struct SegmentGrid {
    /// (alignment, segment) order, start, delta, length², length.
    segments: Vec<Segment>,
    /// The alignments without a segment or with a point not a finite
    /// number ([`SegmentGrid::alignments_near`] gives them always).
    bare: Vec<usize>,
    /// The segments of more than [`SegmentGrid::MOST`] cells, in none of
    /// them: every search looks at them.
    long: Vec<u32>,
    cell: f64,
    cells: std::collections::HashMap<(i64, i64), Vec<u32>>,
    /// The cells' range.
    min: (i64, i64),
    max: (i64, i64),
}

impl SegmentGrid {
    /// Cell side, m.
    const CELL: f64 = 1000.0;
    /// The most cells a segment is entered in: a longer one (some 60 km
    /// slantwise; one point left in another country: millions of cells) is
    /// always looked at instead (2026-12-24).
    const MOST: u64 = 4096;

    fn of(line: &Line) -> Self {
        let mut points: std::collections::HashMap<&str, &crate::AlignmentPoint> =
            std::collections::HashMap::with_capacity(line.alignment_points.len());
        for p in &line.alignment_points {
            points.entry(p.id.as_str()).or_insert(p);
        }
        let mut grid = Self {
            segments: Vec::new(),
            bare: Vec::new(),
            long: Vec::new(),
            cell: Self::CELL,
            cells: Default::default(),
            min: (i64::MAX, i64::MAX),
            max: (i64::MIN, i64::MIN),
        };
        for (k, a) in line.alignments.iter().enumerate() {
            let pts: Vec<crate::Point> = a
                .points
                .iter()
                .filter_map(|id| points.get(id.as_str()).map(|p| p.position))
                .collect();
            let first = grid.segments.len();
            for (j, w) in pts.windows(2).enumerate() {
                let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let len2 = dx * dx + dy * dy;
                if len2 <= 0.0 {
                    continue;
                }
                let n = grid.segments.len() as u32;
                grid.segments
                    .push(((k, j), [w[0][0], w[0][1]], [dx, dy], len2, len2.sqrt()));
                let lo = [w[0][0].min(w[1][0]), w[0][1].min(w[1][1])];
                let hi = [w[0][0].max(w[1][0]), w[0][1].max(w[1][1])];
                let Some(cells) = Cells::touched(lo, hi, grid.cell, Self::MOST) else {
                    grid.long.push(n);
                    continue;
                };
                grid.min = (grid.min.0.min(cells.x[0]), grid.min.1.min(cells.y[0]));
                grid.max = (grid.max.0.max(cells.x[1]), grid.max.1.max(cells.y[1]));
                for c in cells.iter() {
                    grid.cells.entry(c).or_default().push(n);
                }
            }
            if grid.segments.len() == first
                || pts.iter().any(|p| !(p[0].is_finite() && p[1].is_finite()))
            {
                grid.bare.push(k);
            }
        }
        grid
    }

    /// The alignments with a segment in the cells within `reach` of `at`
    /// (some farther), and those without a segment or with a point not a
    /// finite number: every alignment within `reach` of `at` among them.
    fn alignments_near(&self, at: [f64; 3], reach: f64) -> std::collections::BTreeSet<usize> {
        let mut out: std::collections::BTreeSet<usize> = self.bare.iter().copied().collect();
        let alignment = |n: &u32| self.segments[*n as usize].0.0;
        out.extend(self.long.iter().map(alignment));
        let (lo, hi) = (at.map(|x| x - reach), at.map(|x| x + reach));
        match Cells::touched([lo[0], lo[1]], [hi[0], hi[1]], self.cell, Self::MOST) {
            Some(cells) => {
                for ns in cells.iter().filter_map(|c| self.cells.get(&c)) {
                    out.extend(ns.iter().map(alignment));
                }
            }
            None => out.extend(self.segments.iter().map(|s| s.0.0)),
        }
        out
    }

    /// The distance to the nearest segment to `at` and its direction (the
    /// first in the routes' order of those nearest), as
    /// `Line::direction_at_in`; with `only`, of that alignment's segments
    /// alone (as [`direction_on`]).
    fn nearest(&self, at: [f64; 2], only: Option<usize>) -> Option<(f64, [f64; 2])> {
        if self.segments.is_empty() {
            return None;
        }
        let c = (
            (at[0] / self.cell).floor() as i64,
            (at[1] / self.cell).floor() as i64,
        );
        type Best = Option<(f64, (usize, usize), usize)>;
        let mut best: Best = None;
        let measure = |n: usize, best: &mut Best| {
            let (order, w0, [dx, dy], len2, _) = self.segments[n];
            if only.is_some_and(|k| order.0 != k) {
                return;
            }
            let t = (((at[0] - w0[0]) * dx + (at[1] - w0[1]) * dy) / len2).clamp(0.0, 1.0);
            let dist = (at[0] - w0[0] - t * dx).hypot(at[1] - w0[1] - t * dy);
            if best.is_none_or(|b| dist < b.0 || (dist == b.0 && order < b.1)) {
                *best = Some((dist, order, n));
            }
        };
        for &n in &self.long {
            measure(n as usize, &mut best);
        }
        // Rings of cells around `at` until nothing farther can be nearer.
        let reach = [
            c.0.saturating_sub(self.min.0),
            self.max.0.saturating_sub(c.0),
            c.1.saturating_sub(self.min.1),
            self.max.1.saturating_sub(c.1),
        ]
        .into_iter()
        .max()
        .unwrap_or(0)
        .max(0);
        let mut looked = 0;
        for r in 0..=reach {
            // More cells looked at than there are segments (a place far
            // from the one asked for): every segment measured instead.
            if looked > self.segments.len() {
                for n in 0..self.segments.len() {
                    measure(n, &mut best);
                }
                break;
            }
            looked += 1 + 8 * r as usize;
            for c in ring(c, r) {
                for &n in self.cells.get(&c).into_iter().flatten() {
                    measure(n as usize, &mut best);
                }
            }
            // A segment not seen has its nearest point (and the cell it
            // is in) outside the cells seen: at least as far as their
            // border (less a micrometre for the rounding of the cells'
            // numbers). Nearer than that, the nearest and every one as
            // near are known.
            let border = [
                at[0] - (c.0 as f64 - r as f64) * self.cell,
                (c.0 as f64 + (r + 1) as f64) * self.cell - at[0],
                at[1] - (c.1 as f64 - r as f64) * self.cell,
                (c.1 as f64 + (r + 1) as f64) * self.cell - at[1],
            ]
            .into_iter()
            .fold(f64::INFINITY, f64::min)
                - 1e-6;
            if best.is_some_and(|b| b.0 < border) {
                break;
            }
        }
        let (dist, _, n) = best?;
        let (_, _, [dx, dy], _, len) = self.segments[n];
        Some((dist, [dx / len, dy / len]))
    }
}

/// The answer of [`sections_against_the_line`] as it was worked out
/// before (every section against every segment): the tests' reference.
#[cfg(test)]
pub(crate) fn sections_against_the_line_reference(
    line: &Line,
) -> std::collections::BTreeMap<String, bool> {
    let views = line.alignment_views_searched();
    line.sections
        .iter()
        .map(|s| (s.id.clone(), against_in(line, s, &views)))
        .collect()
}

/// The route views holding each structure, by structure id: their
/// indices in the views ([`Line::alignment_views`]), in order.
pub(crate) type Holding = std::collections::HashMap<String, Vec<usize>>;

/// [`Holding`] of the route views `views`.
pub(crate) fn holding_of(views: &[crate::route::AlignmentView]) -> Holding {
    let mut out = Holding::new();
    for (k, v) in views.iter().enumerate() {
        for s in &v.structures {
            let ks = out.entry(s.clone()).or_default();
            if ks.last() != Some(&k) {
                ks.push(k);
            }
        }
    }
    out
}

impl Line {
    /// [`holding_of`] the route views `views`: kept while a solve's lookups
    /// are open and `views` are theirs ([`crate::lookups`]), else made now.
    pub(crate) fn holding_in(
        &self,
        views: &[crate::route::AlignmentView],
    ) -> std::sync::Arc<Holding> {
        if let Some(Some(h)) = crate::lookups::with(self, |l| l.holding(views)) {
            return h;
        }
        std::sync::Arc::new(holding_of(views))
    }
}

/// The alignment a section's spans are measured on (its index in the route
/// views; roadmap O35, decided 2026-12-06): each span on the first
/// alignment holding both its structures, as [`Line::span_stations`]
/// measures it; the section on the alignment holding the most of its
/// spans (of as many, the first in the line's order). None when no
/// alignment holds a span of it.
pub(crate) fn measured_on(section: &Section, holding: &Holding) -> Option<usize> {
    let mut count: Vec<(usize, usize)> = Vec::new();
    for w in section.points.windows(2) {
        let (a, b) = (w[0].structure.as_str(), w[1].structure.as_str());
        if a == b {
            continue;
        }
        let (Some(ka), Some(kb)) = (holding.get(a), holding.get(b)) else {
            continue;
        };
        // (Both in order: the first in both.)
        let Some(&k) = ka.iter().find(|k| kb.contains(k)) else {
            continue;
        };
        match count.iter_mut().find(|c| c.0 == k) {
            Some(c) => c.1 += 1,
            None => count.push((k, 1)),
        }
    }
    count
        .into_iter()
        .max_by(|x, y| x.1.cmp(&y.1).then(y.0.cmp(&x.0)))
        .map(|c| c.0)
}

/// The unit direction ahead of the segment of route view `views[k]`
/// nearest to `at` (plan; the first of the nearest in its order); none:
/// no such view or no segment.
fn direction_on(views: &[crate::route::AlignmentView], k: usize, at: [f64; 2]) -> Option<[f64; 2]> {
    let mut best: Option<(f64, [f64; 2])> = None;
    for w in crate::route::positions(&views.get(k)?.alignment).windows(2) {
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let len2 = dx * dx + dy * dy;
        if len2 <= 0.0 {
            continue;
        }
        let len = len2.sqrt();
        let t = (((at[0] - w[0][0]) * dx + (at[1] - w[0][1]) * dy) / len2).clamp(0.0, 1.0);
        let dist = (at[0] - w[0][0] - t * dx).hypot(at[1] - w[0][1] - t * dy);
        if best.is_none_or(|b| dist < b.0) {
            best = Some((dist, [dx / len, dy / len]));
        }
    }
    best.map(|b| b.1)
}

/// [`against_the_line`] on the routes `views` ([`Line::alignment_views`]
/// made once for many sections).
///
/// The direction is that of the alignment the section's spans are
/// measured on ([`measured_on`]; decided 2026-12-06, roadmap O35), at its
/// segment nearest to the middle of the section's ends: at a junction a
/// section takes the side of the alignment it runs along, not that of a
/// branch nearer to its middle. A section none of whose spans is on an
/// alignment (or whose alignment has no segment) takes the nearest
/// segment of every alignment ([`Line::direction_at_in`]), as before.
pub(crate) fn against_in(
    line: &Line,
    section: &Section,
    views: &[crate::route::AlignmentView],
) -> bool {
    let ends = (section.points.first(), section.points.last());
    let (Some(a), Some(b)) = ends else {
        return false;
    };
    let (Some(a), Some(b)) = (line.wire_point(a), line.wire_point(b)) else {
        return false;
    };
    let (a, b) = (a.position, b.position);
    let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
    measured_on(section, &line.holding_in(views))
        .and_then(|k| direction_on(views, k, mid))
        .or_else(|| line.direction_at_in(views, mid))
        .is_some_and(|d| (b[0] - a[0]) * d[0] + (b[1] - a[1]) * d[1] < 0.0)
}

/// Whether a section's points run against the line's direction (its first
/// to last wire point, against the direction at their middle of the
/// alignment its spans are measured on: [`against_in`]).
fn against_the_line(line: &Line, section: &Section) -> bool {
    against_in(line, section, &line.views())
}

impl Line {
    /// The line's direction a jumper's wind is taken across at `at` (plan;
    /// its middle): that of the alignment the sections it joins are
    /// measured on (`measured_on`; roadmap O35, decided 2026-12-06), at
    /// its segment nearest to `at` — its `from` end's section (through a
    /// wire point, or the one a tap hangs on), else, that one on none, its
    /// `to` end's (of two on different alignments, the first). None of
    /// them on an alignment, or that alignment without a segment: the
    /// nearest segment of every alignment ([`Line::direction_at`]), as
    /// before. The sections joined take the same side
    /// ([`sections_against_the_line`]).
    pub fn jumper_direction(&self, jumper: &crate::Jumper, at: [f64; 2]) -> Option<[f64; 2]> {
        let views = self.views();
        self.jumper_direction_in(&views, &self.holding_in(&views), jumper, at)
    }

    /// [`Self::jumper_direction`] on the routes `views` and their holding
    /// ([`holding_of`]), made once for many jumpers.
    pub(crate) fn jumper_direction_in(
        &self,
        views: &[crate::route::AlignmentView],
        holding: &Holding,
        jumper: &crate::Jumper,
        at: [f64; 2],
    ) -> Option<[f64; 2]> {
        let on = |end: &crate::JumperEnd| {
            self.end_section(end, 0)
                .and_then(|s| measured_on(s, holding))
        };
        on(&jumper.from)
            .or_else(|| on(&jumper.to))
            .and_then(|k| direction_on(views, k, at))
            .or_else(|| self.direction_at_in(views, at))
    }
}

/// Solves one section (it need not be the line's own: a section being
/// edited) with the default exit clauses; its cable from `library`.
pub fn solve_one(
    line: &Line,
    section: &Section,
    library: &ohl_cables::Library,
    case: &WeatherCase,
) -> Result<SectionShape, LineError> {
    let cable = library.get(&section.cable).ok_or_else(|| {
        LineError::Invalid(format!(
            "section {}: wire type {} is not in the wire library",
            section.id, section.cable
        ))
    })?;
    solve_section(line, section, cable, case, &default_fe_budget())
}

/// Solves every section; returns one result per section, in order.
/// Sections sharing an assembly are solved together ([`solve_coupled`]).
pub fn solve_line(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
) -> Vec<Result<SectionShape, LineError>> {
    solve_line_with(line, library, case, &default_fe_budget())
}

/// [`solve_line`] with the exit clauses of `budget` for each solve. The
/// jumpers on the clamps as the line's [`crate::JumperLoads`] says: their
/// estimated loads, or their own pull ([`jumper_pull`]).
pub fn solve_line_with(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    budget: &Budget,
) -> Vec<Result<SectionShape, LineError>> {
    solve_line_based(line, library, case, budget, &Coupling::default())
}

/// [`solve_line_with`], every section solve carrying `base`'s moved
/// structure points and stiffness ([`coupled::carried`]: the coupled
/// solve of calculation level 3, [`flexible`]). With the default: the
/// same calls as [`solve_line_with`] always made (bit for bit).
///
/// Each section under its routes' parameters ([`crate::parameters::per_set`]:
/// the line once per parameter set its sections take, each section's result
/// from its governing set); a line whose routes carry no parameters of
/// their own (or the line's) solved as before, bit for bit.
fn solve_line_based(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    budget: &Budget,
    base: &Coupling,
) -> Vec<Result<SectionShape, LineError>> {
    crate::parameters::per_set(line, |line, _| {
        crate::lookups::indexed(line, Some(library), || {
            solve_line_indexed(line, library, case, budget, base)
        })
    })
}

/// Every section of `line` in its case of `cases` ([`LineCases`]): one
/// result per section, in order. With one case for all
/// ([`LineCases::is_uniform`]): [`solve_line_with`] bit for bit.
///
/// Expected cost: as [`solve_line_with`]; with jumpers, their estimate
/// once per different case.
pub fn solve_line_cases(
    line: &Line,
    library: &ohl_cables::Library,
    cases: &LineCases,
    budget: &Budget,
) -> Vec<Result<SectionShape, LineError>> {
    solve_line_cases_based(line, library, cases, budget, &Coupling::default())
}

/// [`solve_line_cases`] carrying `base` ([`solve_line_based`]; one case:
/// that, bit for bit).
pub(crate) fn solve_line_cases_based(
    line: &Line,
    library: &ohl_cables::Library,
    cases: &LineCases,
    budget: &Budget,
    base: &Coupling,
) -> Vec<Result<SectionShape, LineError>> {
    let cased = cases.borrowed();
    if cased.own.is_none() {
        return solve_line_based(line, library, &cases.base, budget, base);
    }
    // Each section under its routes' parameters (as `solve_line_based`).
    // A set's part (its sections' indices in the line, `at`): each of
    // its sections in its own case.
    crate::parameters::per_set(line, |line, at| {
        if at.iter().enumerate().all(|(k, &w)| k == w) {
            return solve_line_cases_indexed(line, library, &cased, budget, base);
        }
        let part = LineCases {
            base: cases.base.clone(),
            sections: at
                .iter()
                .enumerate()
                .filter_map(|(k, w)| cases.sections.get(w).map(|c| (k, c.clone())))
                .collect(),
        };
        solve_line_cases_indexed(line, library, &part.borrowed(), budget, base)
    })
}

/// [`solve_line_cases_based`] for cases of their own, on a line whose
/// sections take one parameter set.
fn solve_line_cases_indexed(
    line: &Line,
    library: &ohl_cables::Library,
    cased: &Cased<'_>,
    budget: &Budget,
    base: &Coupling,
) -> Vec<Result<SectionShape, LineError>> {
    crate::lookups::indexed(line, Some(library), || {
        let estimate = cased.end_loads(line, library);
        let mut results =
            coupled::solve_sections_cased(line, library, *cased, budget, &estimate, base);
        if needs_pull(line) || may_be_taut(line, &results) {
            coupled::jumper_pull_cased(
                line,
                library,
                *cased,
                budget,
                &estimate,
                (*estimate).clone(),
                &mut results,
                None,
                base,
            );
        }
        results
    })
}

/// [`solve_line_based`] with the line's lookups open ([`crate::lookups`]).
fn solve_line_indexed(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    budget: &Budget,
    base: &Coupling,
) -> Vec<Result<SectionShape, LineError>> {
    let estimate = crate::jumper::end_loads_of(line, case, library);
    let mut results = coupled::solve_sections_based(line, library, case, budget, &estimate, base);
    if needs_pull(line) || may_be_taut(line, &results) {
        coupled::jumper_pull_based(
            line,
            library,
            case,
            budget,
            &estimate,
            (*estimate).clone(),
            &mut results,
            None,
            base,
        );
    }
    results
}

#[cfg(test)]
mod lifted_tests;
#[cfg(test)]
mod sheave_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod span_tests;

#[cfg(test)]
mod spacer_tests;

#[cfg(test)]
mod span_case_tests;

#[cfg(test)]
mod local_tests;

#[cfg(test)]
mod wind_direction_tests;

#[cfg(test)]
mod final_stringing_tests;

#[cfg(test)]
mod point_force_tests;

#[cfg(test)]
mod hot_creep_tests;

#[cfg(test)]
mod gap_tests;
#[cfg(test)]
mod support_tests;

#[cfg(test)]
mod flexible_tests;

#[cfg(test)]
mod pivot_tests;

/// The two-span line of the local tests (for other modules' tests).
#[cfg(test)]
pub(crate) fn local_tests_fixture() -> (Line, ohl_cables::Cable) {
    local_tests::two_spans()
}
