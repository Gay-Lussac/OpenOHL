// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Jumpers (DESIGN_GOALS §12): slack cables connecting two attachment
//! points — the ends of two sections at a dead-end structure, or a tap from
//! a branch to a through wire at a Y pylon.
//!
//! - **Ends**: the solved clamp position of each end when the attachment is
//!   a point of a solved section (strain assemblies settle with their
//!   conductor, so the jumper follows them), otherwise the attachment's
//!   wire point.
//! - **Cable**: one exact elastic catenary element carrying the weather
//!   load (weight, ice, wind horizontal and perpendicular to the jumper's
//!   chord). Its unstressed length is the given cut length, or the length
//!   that gives the given sag in still air, scaled by
//!   \\( e^{\alpha \Delta t} \\) from its temperature.
//! - **Support string** (optional): a tension-only string from a point on
//!   the structure holding the jumper at a fraction of its length; the
//!   jumper is then two elements and the clamp is found by the Newton
//!   solver of `ohl-wirefe`.
//! - **Support clamps** (optional, [`crate::JumperClamp`]): clamps on the
//!   jumper hanging on a structure's strings (an I or a V). A clamp is a
//!   short straight rigid piece of the jumper, held at its middle: free to
//!   swing and turn, the jumper leaving it in the direction it enters.
//!   Always solved as the rod below (also with EI = 0 or hinged ends);
//!   each string is rigid and tension-only.
//!
//! - **Bending stiffness** (default): where a jumper leaves the end clamp
//!   of a section, the clamp holds it along the conductor's axis (the
//!   span's tangent at the clamp, continued) and the cable's bending
//!   stiffness carries that direction into the jumper; the jumper then
//!   cannot swing in the wind as if hinged at its ends. Solved as an
//!   inextensible elastic rod (`rod`); the support string, if any, is
//!   rigid. An end that is not a section's end (a tap on a through wire)
//!   stays hinged; with both ends hinged, or EI = 0, the jumper is the
//!   catenary element above.
//!
//! A jumper's tension (a few hundred N) is negligible for the sections it
//! connects, so sections are solved first and jumpers between their
//! solved ends.

use std::collections::BTreeMap;

use nalgebra::Vector3;
use ohl_cables::Cable;
use ohl_core::budget::Budget;
use ohl_weather::WeatherCase;
use ohl_wirefe::catenary_element::default_element_budget;
use ohl_wirefe::{CableElement, CableProperties, Model, Node, TrussElement, default_fe_budget};

use crate::rod::{Rod, RodHold, RodShape, RodString};

mod balance;
mod cuts;
mod on_springs;
mod riser;
use crate::solve::{SectionShape, p, v, wire_load_in_line_wind};
use crate::{Jumper, Line, LineError, Point, SectionPoint};
pub use balance::{EndLoads, EndRest, wind_at_top};
pub use cuts::{
    CUT_BYTES_PER_ENTRY, CUT_METHOD, CUTS_AT_LEAST, CUTS_MOST, CUTS_PER_JUMPER, CutKey, CutsKept,
    CutsTaken, cuts_kept, cuts_memory, cuts_most, know_cuts, set_cuts_most, take_cuts,
};

/// Lengths of a still-air jumper for its sag between two points, kept by
/// their exact inputs (an estimate made again after every edit, the same
/// every time).
static SAG_LENGTHS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<[u64; 12], Option<f64>>>,
> = std::sync::OnceLock::new();

/// [`length_for_sag`] (200 iterations at most), kept in [`SAG_LENGTHS`]
/// by its inputs bit for bit: the same length as solving it again.
fn sag_length(props: CableProperties, a: Point, b: Point, sag: f64) -> Option<f64> {
    let key = [
        props.unstressed_length.to_bits(),
        props.axial_stiffness.to_bits(),
        props.load.x.to_bits(),
        props.load.y.to_bits(),
        props.load.z.to_bits(),
        a[0].to_bits(),
        a[1].to_bits(),
        a[2].to_bits(),
        b[0].to_bits(),
        b[1].to_bits(),
        b[2].to_bits(),
        sag.to_bits(),
    ];
    let lengths = SAG_LENGTHS.get_or_init(Default::default);
    if let Ok(m) = lengths.lock()
        && let Some((_, l)) = m.get_key_value(&key)
    {
        return *l;
    }
    let budget = Budget::new().max_iterations(200);
    let l = length_for_sag(props, v(a), v(b), sag, &budget).ok();
    if let Ok(mut m) = lengths.lock() {
        if m.len() >= MAX_SAG_LENGTHS {
            m.clear();
        }
        m.insert(key, l);
    }
    l
}

/// Still-air lengths kept at most (then forgotten all at once): more than
/// a whole country's jumpers (43 041 on the synthetic one of 12 000
/// pylons; O42, 2026-11-19: 20 000 made every case's update work them all
/// out again there), about 100 bytes each.
const MAX_SAG_LENGTHS: usize = 200_000;

/// The estimated load each jumper hangs on its ends in weather case
/// `case` (the whole bundle's, N, as a force vector), by section point:
/// the weight, ice and wind (across the line from the case's side, as on
/// the jumper itself) of the jumper between that end and its first
/// support (half the jumper without supports). The jumper's length is its
/// cut length, else its chord between the wire points in still air
/// lengthened by its sag (`L ≈ c + 8 s² / 3c`). `cable` gives a jumper's
/// cable (none: the jumper is left out). The sections ending there carry
/// it at their clamps in that case ([`crate::solve::Coupling::jumpers`]),
/// or the jumper's own pull ([`crate::JumperLoads::Pull`],
/// [`JumperShape::end_forces`]).
pub fn end_loads<'a>(
    line: &Line,
    case: &WeatherCase,
    cable: impl Fn(&str) -> Option<&'a Cable>,
) -> crate::solve::JumperLoadMap {
    if line.jumpers.is_empty() {
        return crate::solve::JumperLoadMap::new();
    }
    // The routes, once for every jumper (their direction).
    let views = line.views();
    let holding = line.holding_in(&views);
    end_loads_over(
        line,
        case,
        cable,
        &end_loads_order(line),
        Some((views.as_slice(), &*holding)),
        None,
    )
}

/// What [`end_loads`] takes from one jumper (the whole bundle's, N).
#[derive(Debug, Clone)]
struct OwnEstimate {
    /// On its two ends.
    ends: [Point; 2],
    /// On the sections' clamps its helping strings hang from.
    chained: Vec<(SectionPoint, Point)>,
}

/// [`end_loads`], each jumper's own part, by its index (none: its cable or
/// an end missing).
fn own_estimates(
    line: &Line,
    case: &WeatherCase,
    library: &ohl_cables::Library,
) -> Vec<Option<OwnEstimate>> {
    let mut own = vec![None; line.jumpers.len()];
    let views = line.views();
    let holding = line.holding_in(&views);
    end_loads_over(
        line,
        case,
        |id| library.get(id),
        &end_loads_order(line),
        Some((views.as_slice(), &*holding)),
        Some(&mut own),
    );
    own
}

/// The order [`end_loads`] takes the jumpers in: those hanging on other
/// jumpers first (their loads go on those); the line's order when they
/// hang on each other in a ring.
fn end_loads_order(line: &Line) -> Vec<usize> {
    match line.jumper_order() {
        Ok(levels) => levels.into_iter().rev().flatten().collect(),
        Err(_) => (0..line.jumpers.len()).collect(),
    }
}

/// [`end_loads`] of the jumpers `order` alone (indices in the line's
/// list, in [`end_loads_order`]'s order); `direction`: the line's route
/// views and the structures they hold, to find each jumper's direction
/// along the line (none: no direction, the case's wind across each
/// jumper's chord — the same loads in still air, a wind of nought, but
/// for the sign of a zero); `own`: each jumper's part, by its index, put
/// there too.
fn end_loads_over<'a>(
    line: &Line,
    case: &WeatherCase,
    cable: impl Fn(&str) -> Option<&'a Cable>,
    order: &[usize],
    direction: Option<(&[crate::route::AlignmentView], &crate::solve::Holding)>,
    mut own: Option<&mut Vec<Option<OwnEstimate>>>,
) -> crate::solve::JumperLoadMap {
    use crate::solve::LoadAt;
    let mut out = crate::solve::JumperLoadMap::new();
    for &k in order {
        let j = &line.jumpers[k];
        let Some(c) = cable(&j.cable) else {
            continue;
        };
        // The local wind at its structures (roadmap O15), a load case's
        // own weather on the spans at its ends.
        let case = &jumper_case(line, j, case, c);
        let c = &cut_cable(c, j);
        let (Some(a), Some(b)) = (
            approximate_end(line, &j.from, 0),
            approximate_end(line, &j.to, 0),
        ) else {
            continue;
        };
        let chord = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
        // Given by its sag: the length giving it between the wire points in
        // still air (as the jumper is cut).
        let from_sag = |sag: f64| {
            let props = CableProperties {
                unstressed_length: 1.0,
                axial_stiffness: c.axial_stiffness().si(),
                load: Vector3::new(0.0, 0.0, -c.weight().si()),
            };
            sag_length(props, a, b, sag)
        };
        let length = match (j.length, j.sag) {
            _ if j.rigid => chord,
            (Some(l), _) => l,
            (None, Some(s)) if chord > 1e-6 => {
                from_sag(s).unwrap_or(chord + 8.0 * s * s / (3.0 * chord))
            }
            _ => chord,
        };
        // Per metre: its weight, ice and the wind across the line at its
        // middle (as the jumper is solved).
        let d = v(b) - v(a);
        let along = direction.and_then(|(views, holding)| {
            line.jumper_direction_in(
                views,
                holding,
                j,
                [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])],
            )
        });
        let q = wire_load_in_line_wind(case, c, d, along, &line.solver.wind);
        let bundle = f64::from(line.jumper_bundle(j).count.max(1));
        // The supports' places along it, from `from`.
        let mut at: Vec<f64> = j.supports().iter().map(|c| c.at).collect();
        if let Some(sp) = &j.support() {
            at.push(sp.fraction);
        }
        let first = at.iter().copied().fold(1.0_f64, f64::min).clamp(0.0, 1.0);
        let last = at.iter().copied().fold(0.0_f64, f64::max).clamp(0.0, 1.0);
        let (from, to) = if at.is_empty() {
            (0.5, 0.5)
        } else {
            (first / 2.0, (1.0 - last) / 2.0)
        };
        // Its objects, and the jumpers hanging on its points: shared
        // between an end and its first support (the other end without
        // supports) by where they are.
        let horizontal = d.xy().norm();
        let mut loads = object_loads(
            j,
            c,
            case,
            length,
            horizontal,
            towards_on_objects(line, j, case, along, d),
            line.jumper_bundle(j).count,
        );
        for p in &j.points {
            if let Some(f) = out.get(&LoadAt::Jumper(j.id.clone(), p.label.clone())) {
                loads.push((place_fraction(&p.at, length, horizontal), v(*f)));
            }
        }
        let mut ends = [Vector3::zeros(); 2];
        for (f, load) in loads {
            let (to_from, to_to) = if at.is_empty() {
                (1.0 - f, f)
            } else if f < first {
                ((first - f) / first.max(1e-9), 0.0)
            } else if f > last {
                (0.0, (f - last) / (1.0 - last).max(1e-9))
            } else {
                (0.0, 0.0)
            };
            ends[0] += load * to_from;
            ends[1] += load * to_to;
        }
        let mut part = OwnEstimate {
            ends: [[0.0; 3]; 2],
            chained: Vec::new(),
        };
        for (end, (key, share)) in [(LoadAt::of(&j.from), from), (LoadAt::of(&j.to), to)]
            .into_iter()
            .enumerate()
        {
            let f = [0, 1, 2].map(|i| q[i] * length * share * bundle + ends[end][i]);
            let e = out.entry(key).or_insert([0.0; 3]);
            for i in 0..3 {
                e[i] += f[i];
            }
            part.ends[end] = f;
        }
        // Helping strings hanging from a section's clamp (below its
        // string): that clamp carries their share of the jumper (half of
        // the stretches either side of their clamp) and their weight.
        let supports = j.supports();
        for (n, c) in supports.iter().enumerate() {
            let prev = if n == 0 { 0.0 } else { supports[n - 1].at };
            let next = supports.get(n + 1).map_or(1.0, |n| n.at);
            let share = (next - prev) / 2.0;
            let Some(structure) = line.structure(c.structure_id(j)) else {
                continue;
            };
            let Ok((_, strings)) = crate::clamp_strings(structure, &c.wire) else {
                continue;
            };
            let n = strings.len() as f64;
            for s in &strings {
                if let Some(p) = crate::chained_top(line, structure, s) {
                    let f = [0, 1, 2].map(|i| q[i] * length * share * bundle / n);
                    let e = out.entry(LoadAt::Clamp(p.clone())).or_insert([0.0; 3]);
                    for i in 0..3 {
                        e[i] += f[i];
                    }
                    e[2] -= s.weight;
                    part.chained.push((p, [f[0], f[1], f[2] - s.weight]));
                }
            }
        }
        if let Some(own) = &mut own {
            own[k] = Some(part);
        }
    }
    out
}

/// [`end_loads`] with the wire library `library`: worked out once per
/// weather case while a solve's lookups are open ([`crate::lookups`]).
pub(crate) fn end_loads_of(
    line: &Line,
    case: &WeatherCase,
    library: &ohl_cables::Library,
) -> std::sync::Arc<crate::solve::JumperLoadMap> {
    crate::lookups::with(line, |l| l.end_loads(line, case, library))
        .flatten()
        .unwrap_or_else(|| std::sync::Arc::new(end_loads(line, case, |id| library.get(id))))
}

/// [`end_loads`] of the jumpers on wire type `id` alone (its data
/// `cable`): worked out once per weather case and wire while a solve's
/// lookups are open ([`crate::lookups`]).
pub(crate) fn end_loads_on(
    line: &Line,
    case: &WeatherCase,
    id: &str,
    cable: &Cable,
) -> std::sync::Arc<crate::solve::JumperLoadMap> {
    crate::lookups::with(line, |l| l.end_loads_on(line, case, id, cable)).unwrap_or_else(|| {
        std::sync::Arc::new(end_loads(line, case, |x| (x == id).then_some(cable)))
    })
}

/// The pull of `jumper`'s helping strings hanging from sections' clamps
/// (below their strings), as solved in `shape`: on each such clamp, the
/// string's force along it towards the jumper's clamp and half its
/// weight (the whole bundle's, N).
pub fn chained_pulls(line: &Line, shape: &JumperShape) -> Vec<(SectionPoint, [f64; 3])> {
    let mut out = Vec::new();
    for sup in &shape.supports {
        let Some(structure) = line.structure(&sup.structure) else {
            continue;
        };
        for st in &sup.strings {
            let Some(s) = structure.strings.iter().find(|s| s.label == st.label) else {
                continue;
            };
            let Some(p) = crate::chained_top(line, structure, s) else {
                continue;
            };
            let d = v(sup.clamp) - v(st.top);
            let dir = if d.norm() > 0.0 { d / d.norm() } else { d };
            let f = dir * st.force - Vector3::new(0.0, 0.0, s.weight / 2.0);
            out.push((p, [f.x, f.y, f.z]));
        }
    }
    out
}

/// Where a jumper's end is in still air, roughly: its wire point's
/// position, or a tap's — between the wire points of the span it is on,
/// by its place (a jumper's: along that jumper, at most 16 deep).
pub fn approximate_end(line: &Line, end: &crate::JumperEnd, depth: usize) -> Option<Point> {
    match end.as_tap() {
        None => line.wire_point(end.point()?).map(|w| w.position),
        Some(crate::Tap::Span(r)) => {
            let s = line.sections.iter().find(|s| s.id == r.section)?;
            let s = line.section_with_fractions(s);
            let p = s.span_points.iter().find(|p| p.label == r.point)?;
            let w = s.points.get(p.span..=p.span + 1)?;
            let (a, b) = (
                line.wire_point(&w[0])?.position,
                line.wire_point(&w[1])?.position,
            );
            let f =
                p.at.fraction_of((b[0] - a[0]).hypot(b[1] - a[1]))
                    .clamp(0.0, 1.0);
            Some([0, 1, 2].map(|k| a[k] + f * (b[k] - a[k])))
        }
        Some(crate::Tap::Jumper {
            jumper,
            point: label,
        }) if depth < 16 => {
            let h = line.jumpers.iter().find(|x| &x.id == jumper)?;
            let a = approximate_end(line, &h.from, depth + 1)?;
            let b = approximate_end(line, &h.to, depth + 1)?;
            let p = h.points.iter().find(|p| &p.label == label)?;
            let chord = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
            let f = place_fraction(
                &p.at,
                h.length.unwrap_or(chord),
                (b[0] - a[0]).hypot(b[1] - a[1]),
            );
            Some([0, 1, 2].map(|k| a[k] + f * (b[k] - a[k])))
        }
        Some(_) => None,
    }
}

/// [`approximate_end`] with the objects found by the line's reference
/// index (the same point; no search through the line).
pub fn approximate_end_in(
    line: &Line,
    index: &crate::index::LineIndex,
    end: &crate::JumperEnd,
    depth: usize,
) -> Option<Point> {
    match end.as_tap() {
        None => index.wire_point(line, end.point()?).map(|w| w.position),
        Some(crate::Tap::Span(r)) => {
            let s = index.section(line, &r.section)?;
            let s = line.section_with_fractions(s);
            let p = s.span_points.iter().find(|p| p.label == r.point)?;
            let w = s.points.get(p.span..=p.span + 1)?;
            let (a, b) = (
                index.wire_point(line, &w[0])?.position,
                index.wire_point(line, &w[1])?.position,
            );
            let f =
                p.at.fraction_of((b[0] - a[0]).hypot(b[1] - a[1]))
                    .clamp(0.0, 1.0);
            Some([0, 1, 2].map(|k| a[k] + f * (b[k] - a[k])))
        }
        Some(crate::Tap::Jumper {
            jumper,
            point: label,
        }) if depth < 16 => {
            let h = index.jumper(line, jumper)?;
            let a = approximate_end_in(line, index, &h.from, depth + 1)?;
            let b = approximate_end_in(line, index, &h.to, depth + 1)?;
            let p = h.points.iter().find(|p| &p.label == label)?;
            let chord = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
            let f = place_fraction(
                &p.at,
                h.length.unwrap_or(chord),
                (b[0] - a[0]).hypot(b[1] - a[1]),
            );
            Some([0, 1, 2].map(|k| a[k] + f * (b[k] - a[k])))
        }
        Some(_) => None,
    }
}

/// What a jumper solve takes from the jumpers solved before it: where
/// their points are (its taps on them), and the loads of the jumpers
/// hanging on its own points (the whole bundle's, N, by label).
#[derive(Debug, Clone, Default)]
pub struct TapContext {
    /// Solved points of other jumpers, by (jumper, label).
    pub points: std::collections::BTreeMap<(String, String), Point>,
    /// Loads on its points, by label.
    pub loads: Vec<(String, [f64; 3])>,
    /// Its ends at pivoting posts turned with the post (decided 2026-11-15;
    /// [`crate::post::JumperPivot`]): where the clamp is, and the turn
    /// that turns the direction the clamp holds it in.
    pub moved: Vec<MovedEnd>,
    /// The tops of the posts that give way ([`mod@crate::post::deflection`])
    /// where they are: its ends and support clamps there (2026-12-28).
    pub tops: Vec<MovedTop>,
    /// What a stiff jumper's solve also looks for along the wind
    /// (2026-11-17; the clearance runs): its shape as the wind falls again,
    /// its other shape in still air. The default: the latter alone.
    pub path: WindPath,
    /// A stiff jumper solved at the case's pressure alone from these points
    /// (its shape solved at another pressure, `from` to `to`; 2026-11-17,
    /// [`solve_jumper_from`]): no walk along the wind. None: as always.
    pub start: Option<Vec<Point>>,
}

/// What a stiff jumper's solve looks for besides the shape it keeps as the
/// wind rises from still air (2026-11-17; [`TapContext::path`],
/// [`solve_jumpers_on`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindPath {
    /// The case's own wind pressure (the top of its wind, before the
    /// jumper's local wind factor), Pa, when the case is solved at a lower
    /// pressure (a wind step, a swing band's level, still air): the jumper
    /// is also solved as the wind falls from there back to the pressure
    /// solved ([`JumperShape::falling`]). None: the rising wind alone.
    pub falling_from: Option<f64>,
    /// In still air, give a second stable shape too, where one was found
    /// looking for the one of lowest energy ([`JumperShape::other_still`]).
    /// Costs no solve, so the default gives it (since 2026-12-17: what
    /// solves the line for a check hands it on).
    pub still_shapes: bool,
}

impl Default for WindPath {
    /// No falling wind; a second shape in still air given where found.
    fn default() -> Self {
        Self {
            falling_from: None,
            still_shapes: true,
        }
    }
}

/// A stiff jumper's shape as the wind falls again from the case's own
/// pressure to the pressure solved (2026-11-17; [`JumperShape::falling`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Falling {
    /// Not looked for: no [`WindPath::falling_from`], or the case at its
    /// own pressure.
    #[default]
    NotSolved,
    /// The shape it rose to: its path from the pressure solved up to the
    /// case's own ran without a jump (a branch of stable shapes followed
    /// without leaving it is followed back the same way); or a jumper with
    /// one shape only (a cable, taut, rigid, a riser).
    Same,
    /// Another shape, its points (`from` to `to`): the wind rising further
    /// made it jump, and falling again it keeps another.
    Other(Vec<Point>),
    /// Its falling path could not be solved: why.
    Failed(String),
}

/// A jumper's end on a pivoting post's clamp, turned with the post
/// ([`TapContext::moved`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MovedEnd {
    /// The end's attachment.
    pub point: SectionPoint,
    /// The clamp, m.
    pub at: Point,
    /// The post's axis (unit).
    pub axis: Point,
    /// Its turn about the axis, radians.
    pub turn: f64,
}

/// The top of a post that gives way, where its spring and the jumpers on it
/// are in balance ([`TapContext::tops`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MovedTop {
    /// Its structure.
    pub structure: String,
    /// Its wire point.
    pub wire: String,
    /// Where it is, m.
    pub at: Point,
}

impl TapContext {
    /// Where the top at wire point `wire` of `structure` is, if it moved.
    fn top(&self, structure: &str, wire: &str) -> Option<Vector3<f64>> {
        self.tops
            .iter()
            .find(|t| t.structure == structure && t.wire == wire)
            .map(|t| v(t.at))
    }

    /// [`Self::top`] of a jumper's end.
    fn top_of(&self, line: &Line, point: &SectionPoint) -> Option<Vector3<f64>> {
        if self.tops.is_empty() {
            return None;
        }
        let wire = line.structure(&point.structure)?.wire_at_set(point.set)?;
        self.top(&point.structure, &wire.label)
    }
}

/// Where a tap is in the case solved: its span point as its section is
/// solved, or another jumper's point as solved before ([`TapContext`]).
fn tap_position(
    line: &Line,
    shapes: &[SectionShape],
    context: &TapContext,
    tap: &crate::Tap,
) -> Result<Vector3<f64>, String> {
    match tap {
        crate::Tap::Span(r) => {
            let first = crate::lookups::shapes_with(shapes, |ids| {
                ids.of(shapes, &r.section).first().map(|&k| &shapes[k])
            });
            let shape = first
                .unwrap_or_else(|| shapes.iter().find(|s| s.section == r.section))
                .ok_or_else(|| {
                    format!("section {} is not solved in this weather case", r.section)
                })?;
            let _ = line;
            shape
                .span_points
                .iter()
                .find(|(l, _)| *l == r.point)
                .map(|(_, q)| v(*q))
                .ok_or_else(|| format!("span point {} of {} not solved", r.point, r.section))
        }
        crate::Tap::Jumper { jumper, point } => context
            .points
            .get(&(jumper.clone(), point.clone()))
            .map(|q| v(*q))
            .ok_or_else(|| format!("jumper {jumper} (its point {point}) is not solved")),
    }
}

/// Solved geometry of a jumper.
#[derive(Debug, Clone, PartialEq)]
pub struct JumperShape {
    /// Jumper id.
    pub jumper: String,
    /// Points along the jumper, `from` to `to`.
    pub points: Vec<Point>,
    /// Unstressed length used (at the weather case temperature), m.
    pub unstressed_length: f64,
    /// Largest vertical distance below the end-to-end chord, m.
    pub sag: f64,
    /// Lowest point.
    pub low_point: Point,
    /// Largest tension, N.
    pub max_tension: f64,
    /// The force it exerts on the clamp at `from` and at `to` (the whole
    /// bundle's, N): its tension there, with its stiffness (the moments of
    /// clamped ends left out). The sections carry them with
    /// [`crate::JumperLoads::Pull`].
    pub end_forces: [Point; 2],
    /// The moment it exerts on the clamp at `from` and at `to` (the whole
    /// bundle's, N·m, line axes; 2026-11-14): its bending stiffness held
    /// in a clamp's direction — zero at a hinged end, and for a rigid jumper
    /// or one solved as a plain cable. What a post insulator's clamp passes
    /// to the post's base.
    pub end_moments: [Point; 2],
    /// Where it is held: its support clamps in order from `from`, or its
    /// support string (one, without structure and wire point).
    pub supports: Vec<JumperSupportShape>,
    /// Its labelled points ([`crate::JumperPoint`]) where they are.
    pub point_positions: Vec<(String, Point)>,
    /// Taut: its clamps apart further than it is long — stretched, its
    /// pull holding them back (the sections solved again with it,
    /// [`crate::solve::jumper_pull`]).
    pub taut: bool,
    /// Its largest tension over its cable's rated tensile strength (above
    /// 1: more than the cable takes).
    pub strength_use: f64,
    /// Radius of a subconductor's surface in the weather case (iced), m;
    /// clearances are measured to it.
    pub surface_radius: f64,
    /// The most the jumper lies off the polyline `points`, m
    /// ([`crate::solve::polyline_error`] for a catenary; 0 for a rigid or
    /// stiff jumper, whose model is the straight pieces themselves).
    pub polyline_error: f64,
    /// The pivoting posts its ends are at, as they settled with it (decided
    /// 2026-11-15: solved together, [`crate::post::JumperPivot`]): its end
    /// there is the post's clamp turned with the post; empty where no end
    /// is at a pivoting post holding jumpers only.
    pub pivots: Vec<crate::post::PivotTurn>,
    /// The wind pressure, Pa, at which it went over to another stable
    /// shape as the wind rose from still air (2026-11-16, `rise`: a
    /// jumper held at points can have more than one; the shape it kept up
    /// to there stops existing, and it snaps over); `None`: it kept its
    /// shape up to the case's pressure (or no wind, or not a stiff rod).
    /// The case's pressure, before the jumper's local wind factor (the
    /// same where it is 1).
    pub snap: Option<f64>,
    /// Its shape as the wind falls again from the case's own pressure
    /// (2026-11-17; asked with [`WindPath::falling_from`]).
    pub falling: Falling,
    /// The pressures (the case's, Pa) where its shape jumped on its way,
    /// recorded when its falling wind is asked ([`WindPath::falling_from`]):
    /// rising, rising further and falling again — a step of the smallest
    /// size ([`RISE_MIN_STEP`]) whose shape lay off the one its path
    /// predicts by more than [`RISE_TOLERANCE`] (a snap, or a smaller swap
    /// to a near shape; also where a step taken thanks to the allowance for
    /// its predicted move, walked again without it, does). Empty: none (or
    /// not asked, or not a stiff rod).
    pub jumps: Vec<f64>,
    /// In still air, asked with [`WindPath::still_shapes`]: a second
    /// stable shape found (the lowest after the one solved; its points lie
    /// more than [`OTHER_STILL_APART`] from those of the shape solved
    /// somewhere), its points (`from` to `to`). None: none found (or not
    /// looked for). Checked by the clearance checks as a position of its
    /// own since 2026-12-14 ([`JumperShape::other_still_shape`]; until then
    /// only said, [`JumperShape::other_still_apart`]).
    pub other_still: Option<Vec<Point>>,
    /// Where its solve looked for its shape of lowest energy without wind
    /// (in still air, and in the wind, which rises from that shape) and
    /// found another stable one: how far that lies from it at most, m
    /// (2026-12-17). In the wind the jumper hung in the other shape is not
    /// solved: a check in the wind says so by this. None: none found.
    pub still_apart: Option<f64>,
    /// What to know of how it was solved, in words (2026-12-16): its length
    /// taken at a change of its number of pieces, its sag then a little off
    /// the one asked. Empty: nothing.
    pub notes: Vec<String>,
}

impl JumperShape {
    /// The most the points of its second stable shape in still air lie
    /// from its own, m ([`JumperShape::other_still`]; none without one).
    pub fn other_still_apart(&self) -> Option<f64> {
        let other = self.other_still.as_ref()?;
        Some(
            other
                .iter()
                .zip(&self.points)
                .map(|(a, b)| (v(*a) - v(*b)).norm())
                .fold(0.0, f64::max),
        )
    }

    /// The jumper in the shape it keeps as the wind falls
    /// ([`Falling::Other`]): this shape with those points (its lowest
    /// point and sag from them; its forces as solved rising — the
    /// clearance checks read the points alone). None when the falling wind
    /// gives no other shape.
    pub fn fallen(&self) -> Option<JumperShape> {
        let Falling::Other(points) = &self.falling else {
            return None;
        };
        self.with_points(points)
    }

    /// The jumper in its second stable shape in still air
    /// ([`JumperShape::other_still`], 2026-12-14: checked as a position of
    /// its own): this shape with those points (its lowest point and sag
    /// from them; its forces as solved — the clearance checks read the
    /// points alone). None without one.
    pub fn other_still_shape(&self) -> Option<JumperShape> {
        self.with_points(self.other_still.as_ref()?)
    }

    /// This shape with `points` instead, its lowest point and sag from them,
    /// nothing found along the wind.
    fn with_points(&self, points: &[Point]) -> Option<JumperShape> {
        let low = *points.iter().min_by(|x, y| x[2].total_cmp(&y[2]))?;
        let (a, b) = (v(*points.first()?), v(*points.last()?));
        let pts: Vec<Vector3<f64>> = points.iter().map(|q| v(*q)).collect();
        Some(JumperShape {
            points: points.to_vec(),
            low_point: low,
            sag: sag_below_chord(&pts, a, b),
            snap: None,
            falling: Falling::NotSolved,
            jumps: Vec::new(),
            other_still: None,
            still_apart: None,
            ..self.clone()
        })
    }
}

/// The share of its length from `from` a jumper point is at: a fraction;
/// a length along it over the jumper's `length`; a distance along the line
/// over its ends' horizontal distance `horizontal`.
pub fn place_fraction(at: &crate::JumperPlace, length: f64, horizontal: f64) -> f64 {
    let f = match *at {
        crate::JumperPlace::Distance(d) if horizontal > 0.0 => d / horizontal,
        crate::JumperPlace::Length(l) if length > 0.0 => l / length,
        crate::JumperPlace::Fraction(f) => f,
        crate::JumperPlace::Distance(_) | crate::JumperPlace::Length(_) => 0.0,
    };
    f.clamp(0.0, 1.0)
}

/// The point of `points` (a polyline) at share `f` of its length.
fn at_share(points: &[Vector3<f64>], f: f64) -> Vector3<f64> {
    let total: f64 = points.windows(2).map(|w| (w[1] - w[0]).norm()).sum();
    let mut left = f.clamp(0.0, 1.0) * total;
    for w in points.windows(2) {
        let l = (w[1] - w[0]).norm();
        if left <= l && l > 0.0 {
            return w[0] + (w[1] - w[0]) * (left / l);
        }
        left -= l;
    }
    points.last().copied().unwrap_or_default()
}

/// The labelled points of `jumper` on its solved polyline.
fn point_positions(jumper: &Jumper, points: &[Vector3<f64>], length: f64) -> Vec<(String, Point)> {
    let (Some(a), Some(b)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let horizontal = (b - a).xy().norm();
    jumper
        .points
        .iter()
        .map(|q| {
            let f = place_fraction(&q.at, length, horizontal);
            (q.label.clone(), p(at_share(points, f)))
        })
        .collect()
}

/// Where `case`'s wind pushes the objects on `jumper` (a plan unit vector):
/// across the line there (`along`: its direction) from the case's side, at an
/// angle along where it blows. On a line without an alignment (`along` none)
/// with the jumper's own wind: across its chord `d` from `from` to `to`
/// ([`crate::solve::span_load`]); on an upright one, whose wire takes none
/// there, across the ahead axis of the structure at an end.
fn towards_on_objects(
    line: &Line,
    jumper: &Jumper,
    case: &WeatherCase,
    along: Option<[f64; 2]>,
    d: Vector3<f64>,
) -> Vector3<f64> {
    if let Some([x, y]) = along.and_then(|a| case.towards_at(a)) {
        return Vector3::new(x, y, 0.0);
    }
    let chord = || d.xy().try_normalize(1e-9).map(|u| [u.x, u.y]);
    let ahead = || {
        [&jumper.from, &jumper.to]
            .into_iter()
            .find_map(|e| line.structure(e.structure()?))
            .map(crate::post::ahead_of)
    };
    let a = along.or_else(chord).or_else(ahead).unwrap_or([1.0, 0.0]);
    Vector3::new(-a[1], a[0], 0.0) * case.wind_from.to_left()
}

/// The loads of `jumper`'s objects in `case` (the whole bundle's, N; a
/// bundle of `bundle` subconductors), at
/// their shares of its length: weight and ice down, the wind across the
/// line from the case's side ([`towards_on_objects`]).
fn object_loads(
    jumper: &Jumper,
    cable: &Cable,
    case: &WeatherCase,
    length: f64,
    horizontal: f64,
    towards: Vector3<f64>,
    bundle: u32,
) -> Vec<(f64, Vector3<f64>)> {
    jumper
        .points
        .iter()
        .filter_map(|q| {
            let o = q.object.as_ref()?;
            // One on each subconductor when ticked (decided 2026-11-14).
            let [down, across] = o.bundle_forces(case, cable.diameter.si(), bundle);
            // A support's clamp: its strings hold it; its own weight,
            // ice and wind when it has some.
            if o.hold.is_some() && down == 0.0 && across == 0.0 {
                return None;
            }
            Some((
                place_fraction(&q.at, length, horizontal),
                towards * across - Vector3::new(0.0, 0.0, down),
            ))
        })
        .collect()
}

/// A solved support of a jumper: the clamp and the strings holding it.
#[derive(Debug, Clone, PartialEq)]
pub struct JumperSupportShape {
    /// The structure holding it (empty: a jumper's `support` string,
    /// given by its top's coordinates).
    pub structure: String,
    /// Its wire point on that structure (empty: a `support` string).
    pub wire: String,
    /// The clamp's middle (where the strings hold the jumper).
    pub clamp: Point,
    /// The jumper's direction through the clamp, `from` to `to` (unit).
    pub direction: Point,
    /// Its strings.
    pub strings: Vec<JumperStringShape>,
}

/// A solved string (or fixed post) holding a jumper's clamp.
#[derive(Debug, Clone, PartialEq)]
pub struct JumperStringShape {
    /// The string's label on its structure (empty: a `support` string).
    pub label: String,
    /// Its top (a post's base: where it stands on the structure).
    pub top: Point,
    /// Its force on the whole bundle, N (0: slack). A fixed post's: along it,
    /// pushed negative ([`JumperStringShape::on_post`] is all of it).
    pub force: f64,
    /// A fixed post's: the force the jumper and what hangs on its clamp put on
    /// the post's top, N (the whole bundle's, line axes; 2026-12-26) — along it
    /// and across it, which bends the post. None: a string (or a hinged
    /// post), its force along it alone.
    pub on_post: Option<Point>,
    /// A fixed post's whose clamp is held in one direction
    /// (its exit direction): the moment the jumper's bending puts on it,
    /// N·m (the whole bundle's, line axes; 2026-12-28). Else 0.
    pub on_post_moment: Point,
    /// Its limits (a structure's string: its own, else its insulator's; a
    /// `support` string: none); not checked yet for a jumper's helping
    /// strings (the string check takes the sections' strings).
    pub limits: crate::StringLimits,
    /// Its swing from its top to the clamp ([`crate::swing`]: in its
    /// structure's axes; a `support` string: x east). A fixed post does not
    /// swing: 0.
    pub swing: crate::Swing,
}

impl JumperStringShape {
    /// The force across a fixed post at its top (`clamp`), N; None: a
    /// string, which takes none.
    pub fn across(&self, clamp: Point) -> Option<f64> {
        let f = v(self.on_post?);
        let axis = (v(clamp) - v(self.top)).try_normalize(1e-9)?;
        Some((f - axis * f.dot(&axis)).norm())
    }

    /// A fixed post's force in words: along it and across it at its top
    /// (`clamp`). None: a string.
    pub fn post_text(&self, clamp: Point) -> Option<String> {
        let across = self.across(clamp)?;
        Some(format!(
            "{:.0} N {}, {across:.0} N across",
            self.force.abs(),
            if self.force < 0.0 { "pushed" } else { "pulled" }
        ))
    }
}

/// Where a jumper end is: the solved clamp of the first section through
/// that attachment, otherwise the attachment's wire point.
fn end_position(
    line: &Line,
    shapes: &[SectionShape],
    point: &SectionPoint,
) -> Result<Vector3<f64>, LineError> {
    for (at, k) in shapes_at(line, shapes, point) {
        if let Some(clamp) = shapes[at].clamps.get(k) {
            return Ok(v(*clamp));
        }
    }
    line.wire_point(point)
        .map(|w| v(w.position))
        .ok_or_else(|| {
            LineError::Invalid(format!(
                "no wire point with set {} on {}",
                point.set, point.structure
            ))
        })
}

/// Angle of a jumper terminal from its tension string's line (towards the
/// load) when the jumper gives none, degrees. Terminals angled down are
/// usual on dead-end clamps; a terminal straight along a string rising to
/// the structure points the jumper upwards, and the jumper then swings
/// further in the wind than a hinged one (the bend at the clamps eases as
/// it swings).
pub const DEFAULT_TERMINAL_ANGLE_DEG: f64 = 30.0;

/// Least slack of a jumper, as a share of its length: shorter than its
/// clamps' distance by less, it is taut (a jumper's stretch at its tension
/// is ~10⁻⁶; a 4 m jumper with 2 cm of sag has ~7·10⁻⁵). The same floor
/// for cutting a jumper to a sag.
const TAUT: f64 = 1e-5;

/// The direction a section's end clamp holds the jumper in: along its
/// tension string, from the clamp (where the section puts it in the
/// weather case) back towards the string's top on the structure — two
/// strings: towards the middle of their tops; none (the wire clamped to
/// the structure): the conductor's axis out of the section — turned by
/// the terminal angle within the conductor's plane, towards the case's
/// load on it (`load`: weight, ice and wind; straight down in still air,
/// tilted with the wind as the conductor swings), square to that line.
/// `None` when `point` is not the end of a solved section.
fn clamp_direction(
    line: &Line,
    shapes: &[SectionShape],
    point: &SectionPoint,
    terminal_deg: f64,
    load: Vector3<f64>,
) -> Option<Vector3<f64>> {
    let axis = conductor_axis(line, shapes, point)?;
    let base = end_position(line, shapes, point)
        .ok()
        .and_then(|clamp| string_axis(line, point, clamp))
        .unwrap_or(axis);
    let g = if load.norm() > 0.0 {
        load.normalize()
    } else {
        -Vector3::z()
    };
    let across = g - base * base.dot(&g);
    if across.norm() < 1e-9 {
        // The load along the string: no plane to turn in.
        return Some(base);
    }
    let t = terminal_deg.to_radians();
    Some(base * t.cos() + across.normalize() * t.sin())
}

/// The line of the tension string(s) holding the wire point of `point`,
/// from `clamp` towards the string's top (two: the middle of their tops);
/// `None` when no string holds it.
fn string_axis(line: &Line, point: &SectionPoint, clamp: Vector3<f64>) -> Option<Vector3<f64>> {
    let structure = line.structure(&point.structure)?;
    let wire = structure.wire_at_set(point.set)?;
    let tops: Vec<Vector3<f64>> = structure
        .strings_to(&wire.label)
        .filter_map(|x| structure.node(&x.top).map(|n| v(n.position())))
        .collect();
    if tops.is_empty() {
        return None;
    }
    let mid = tops.iter().sum::<Vector3<f64>>() / tops.len() as f64;
    let d = mid - clamp;
    (d.norm() > 1e-9).then(|| d.normalize())
}

/// The shapes of `shapes` whose section — the first of its id in the line,
/// as a search finds it — holds `point`, in their order: each shape's
/// place in `shapes` and the point's place in its section. Looked up when
/// the line's lookups and the shapes are open ([`crate::lookups`]), else
/// searched; the same answer.
fn shapes_at(line: &Line, shapes: &[SectionShape], point: &SectionPoint) -> Vec<(usize, usize)> {
    let place = |section: &crate::Section| section.points.iter().position(|q| q == point);
    let looked = crate::lookups::shapes_with(shapes, |ids| {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for section in line.sections_at_point(point) {
            // Only a section that is the first of its id is a shape's.
            if !line
                .section_by_id(&section.id)
                .is_some_and(|first| std::ptr::eq(first, section))
            {
                continue;
            }
            let Some(k) = place(section) else {
                continue;
            };
            out.extend(ids.of(shapes, &section.id).iter().map(|&at| (at, k)));
        }
        out.sort_unstable();
        out
    });
    looked.unwrap_or_else(|| {
        shapes
            .iter()
            .enumerate()
            .filter_map(|(at, shape)| Some((at, place(line.section_by_id(&shape.section)?)?)))
            .collect()
    })
}

/// The conductor's axis at a section's end clamp, out of the section (the
/// span's tangent at the clamp, continued).
fn conductor_axis(
    line: &Line,
    shapes: &[SectionShape],
    point: &SectionPoint,
) -> Option<Vector3<f64>> {
    if let Some(&(at, k)) = shapes_at(line, shapes, point).first() {
        let shape = &shapes[at];
        let n = shape.spans.len();
        let d = if k == 0 {
            let p = &shape.spans.first()?.points;
            v(p[0]) - v(*p.get(1)?)
        } else if k == n {
            let p = &shape.spans.last()?.points;
            v(*p.last()?) - v(p[p.len().checked_sub(2)?])
        } else {
            return None;
        };
        return (d.norm() > 0.0).then(|| d.normalize());
    }
    None
}

/// The default reduction factor of a jumper's estimated bending stiffness
/// (its uniform effective EI as a share of the solid bar's).
pub const DEFAULT_STIFFNESS_FACTOR: f64 = 0.2;

/// Bending stiffness EI of a jumper's cable, N·m², when the jumper gives
/// none: `factor` × the cable's solid-bar stiffness
/// ([`Cable::bending_stiffness_max`]), but not below its strands slipping
/// on each other ([`Cable::bending_stiffness_min`], when the wire library
/// gives the strand counts). Drake 26/7 at 0.2: ~460 N·m² (solid ~2 300,
/// slipped ~44).
pub fn estimated_bending_stiffness(cable: &Cable, factor: f64) -> f64 {
    let ei = factor * cable.bending_stiffness_max();
    cable.bending_stiffness_min().map_or(ei, |min| ei.max(min))
}

/// The bending stiffness a jumper is solved with, N·m²: its own, else the
/// estimate from its cable with its factor (else the project's,
/// `defaults`).
pub fn jumper_bending_stiffness(jumper: &Jumper, cable: &Cable, defaults: &crate::Defaults) -> f64 {
    jumper.bending_stiffness.unwrap_or_else(|| {
        estimated_bending_stiffness(
            cable,
            jumper
                .stiffness_factor
                .unwrap_or(defaults.jumper_stiffness_factor),
        )
    })
}

/// Points at equal distances along a polyline (`n + 1` of them).
fn resample(points: &[Vector3<f64>], n: usize) -> Vec<Vector3<f64>> {
    let mut along = vec![0.0];
    for w in points.windows(2) {
        along.push(along.last().copied().unwrap_or(0.0) + (w[1] - w[0]).norm());
    }
    let total = along.last().copied().unwrap_or(0.0);
    let mut k = 0;
    (0..=n)
        .map(|i| {
            let s = total * i as f64 / n as f64;
            while k + 2 < points.len() && along[k + 1] < s {
                k += 1;
            }
            let span = (along[k + 1] - along[k]).max(1e-12);
            let t = ((s - along[k]) / span).clamp(0.0, 1.0);
            points[k] + (points[k + 1] - points[k]) * t
        })
        .collect()
}

/// Points along a polyline at the distances `at` from its start, in
/// shares of its length (increasing, 0 to 1).
fn resample_at(points: &[Vector3<f64>], at: &[f64]) -> Vec<Vector3<f64>> {
    let mut along = vec![0.0];
    for w in points.windows(2) {
        along.push(along.last().copied().unwrap_or(0.0) + (w[1] - w[0]).norm());
    }
    let total = along.last().copied().unwrap_or(0.0);
    let mut k = 0;
    at.iter()
        .map(|f| {
            let s = total * f;
            while k + 2 < points.len() && along[k + 1] < s {
                k += 1;
            }
            let span = (along[k + 1] - along[k]).max(1e-12);
            let t = ((s - along[k]) / span).clamp(0.0, 1.0);
            points[k] + (points[k + 1] - points[k]) * t
        })
        .collect()
}

/// Largest vertical distance of `points` below the chord from `a` to `b`
/// (chord height interpolated by horizontal position along it).
pub(crate) fn sag_below_chord(points: &[Vector3<f64>], a: Vector3<f64>, b: Vector3<f64>) -> f64 {
    let chord = b - a;
    let h2 = chord.xy().norm_squared();
    points
        .iter()
        .map(|q| {
            let t = if h2 > 0.0 {
                ((q - a).xy().dot(&chord.xy()) / h2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            a.z + chord.z * t - q.z
        })
        .fold(0.0, f64::max)
}

/// Shape of one element in still air (absolute points).
fn element_shape(
    props: &CableProperties,
    a: Vector3<f64>,
    d: Vector3<f64>,
) -> Result<(Vec<Vector3<f64>>, f64), String> {
    let state = props
        .solve(d, None, &default_element_budget())
        .map_err(|e| e.to_string())?;
    let points = props
        .shape(d, &state, 64)
        .into_iter()
        .map(|q| a + q)
        .collect();
    Ok((points, state.tension_i.max(state.tension_j)))
}

/// Unstressed length giving `sag` in still air between `a` and `b`, by
/// bisection on the (increasing) sag–length relation.
///
/// Expected cost: ~50 element solves (~1 µs each in release); exit clauses:
/// the budget's iteration limit and a 20× chord upper bound.
fn length_for_sag(
    props: CableProperties,
    a: Vector3<f64>,
    b: Vector3<f64>,
    sag: f64,
    budget: &Budget,
) -> Result<f64, String> {
    let d = b - a;
    let chord = d.norm();
    let sag_of = |l0: f64| -> Result<f64, String> {
        let props = CableProperties {
            unstressed_length: l0,
            ..props
        };
        Ok(sag_below_chord(&element_shape(&props, a, d)?.0, a, b))
    };
    let mut low = chord * (1.0 + TAUT);
    if sag_of(low)? >= sag {
        return Err(format!(
            "a sag of {sag} m is less than the taut jumper's ({:.3} m)",
            sag_of(low)?
        ));
    }
    let mut high = chord * 1.1;
    while sag_of(high)? < sag {
        low = high;
        high *= 1.5;
        if high > 20.0 * chord {
            return Err(format!(
                "a sag of {sag} m needs more than 20× the chord length"
            ));
        }
    }
    let mut run = budget.start();
    while high - low > 1e-7 * chord {
        run.step()
            .map_err(|stop| format!("sag to length: {stop}"))?;
        let mid = 0.5 * (low + high);
        if sag_of(mid)? < sag {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(0.5 * (low + high))
}

/// Where a rod is held.
#[derive(Debug, Clone, Default)]
enum Held {
    /// Nowhere.
    #[default]
    Free,
    /// A string at the node nearest a share of the length (a jumper's
    /// `support`), with the weight hanging there (N).
    Node {
        fraction: f64,
        weight: f64,
        string: RodString,
    },
    /// Support clamps, in order.
    Clamps(Vec<ClampHold>),
}

/// A support clamp to solve: its middle's share of the length, its length
/// (m), the weight hanging on it (N), its strings.
#[derive(Debug, Clone)]
struct ClampHold {
    at: f64,
    length: f64,
    weight: f64,
    /// The wind on its strings (half of each), N.
    wind: Vector3<f64>,
    strings: Vec<RodString>,
    /// Its middle held fast at a fixed post's top (then without strings).
    pin: Option<Vector3<f64>>,
    /// The line it is held in there, either way along it
    /// ([`clamp_line_on_post`]); none: free to turn.
    line: Option<Vector3<f64>>,
}

/// Pieces of a rod of `length` around `clamps`: each clamp one piece of
/// its length; the stretches between them in pieces of equal length, 16
/// to 40 in all (~0.12 m), at least one each, in proportion to their
/// lengths. Also each clamp's piece.
fn clamp_pieces(length: f64, clamps: &[ClampHold]) -> Result<(Vec<f64>, Vec<usize>), String> {
    let mut stretches = Vec::with_capacity(clamps.len() + 1);
    let mut from = 0.0;
    for c in clamps {
        let start = c.at * length - c.length / 2.0;
        stretches.push(start - from);
        from = start + c.length;
    }
    stretches.push(length - from);
    if stretches.iter().any(|s| *s < 1e-3) {
        return Err(
            "support clamps overlap each other or the jumper's ends at this temperature".into(),
        );
    }
    let free: f64 = stretches.iter().sum();
    let n = ((free / 0.12).ceil() as usize).clamp(16, 40);
    let mut pieces = Vec::new();
    let mut at = Vec::with_capacity(clamps.len());
    for (k, s) in stretches.iter().enumerate() {
        let m = ((n as f64 * s / free).round() as usize).max(1);
        pieces.extend(std::iter::repeat_n(s / m as f64, m));
        if let Some(c) = clamps.get(k) {
            at.push(pieces.len());
            pieces.push(c.length);
        }
    }
    Ok((pieces, at))
}

/// The longest piece a stiff jumper is solved with, m (one of 40 pieces may
/// be longer).
const PIECE: f64 = 0.12;

/// The most the sag may be off the one asked where the number of pieces
/// changes ([`stiff_length_for_sag`]), m.
const PIECE_CHANGE_SAG: f64 = 2e-3;

/// The longest length of `n` pieces and the next number, the shortest of
/// `n + 1` (of 16 to 39).
fn piece_change(n: usize) -> (f64, f64) {
    let mut l = n as f64 * PIECE;
    while Stiff::pieces(l) > n {
        l = l.next_down();
    }
    while Stiff::pieces(l.next_up()) <= n {
        l = l.next_up();
    }
    (l, l.next_up())
}

/// Whether `length` is one of the two at a change of the number of pieces,
/// to the last bit: what a cut takes only where no length gives the sag
/// asked (and nobody types).
fn at_piece_change(length: f64) -> bool {
    let n = Stiff::pieces(length);
    let at = |n: usize| {
        (16..40).contains(&n) && {
            let (below, above) = piece_change(n);
            length == below || length == above
        }
    };
    at(n) || at(n - 1)
}

/// What is said of a jumper cut to `length` for `sag` where no length gives
/// that sag itself ([`at_piece_change`]).
fn piece_change_note(sag: f64, length: f64) -> Option<String> {
    at_piece_change(length).then(|| {
        format!(
            "cut to {length:.3} m, within {:.0} mm of the sag of {sag} m: no length gives that \
             sag itself, the number of straight pieces it is solved with changes there",
            PIECE_CHANGE_SAG * 1e3
        )
    })
}

/// How a stiff jumper is solved: its ends' clamp directions, EI, pieces.
struct Stiff {
    start: Option<Vector3<f64>>,
    end: Option<Vector3<f64>>,
    ei: f64,
}

impl Stiff {
    /// Pieces for a jumper of `length`: ~0.12 m ([`PIECE`]), 16 to 40.
    fn pieces(length: f64) -> usize {
        ((length / PIECE).ceil() as usize).clamp(16, 40)
    }

    /// [`Stiff::lowest`], or `known` when that is this very solve: every
    /// number it reads the same bit for bit, so the shape is the one solving
    /// again would give.
    #[allow(clippy::too_many_arguments)]
    fn lowest_unless(
        &self,
        known: Option<&FreeRod>,
        a: Vector3<f64>,
        b: Vector3<f64>,
        length: f64,
        load: Vector3<f64>,
        held: &Held,
        ea: f64,
        objects: &[(f64, Vector3<f64>)],
    ) -> Result<Rest, String> {
        if let Some(known) = known
            && matches!(held, Held::Free)
            && objects.is_empty()
            && known.given == FreeRodGiven::of(self, a, b, length, load, ea)
        {
            return Ok(known.rest.clone());
        }
        self.lowest(a, b, length, load, held, ea, objects, None)
    }

    /// Where the jumper rests without wind (2026-12-17): of the stable
    /// shapes found from [`STARTS`], always the same ones, the one of lowest
    /// energy — whatever the start leads to first. Two within
    /// [`LEVEL_ENERGY`] of each other are told apart by where they lie
    /// ([`farther_on`]), never by rounding.
    ///
    /// The starts: the hinged catenary as it hangs ([`Stiff::solve`] from
    /// it; `hung`: that solve, done already). Then, without strings, the
    /// same catenary bent into the clamps' directions, as it hangs and
    /// turned about the line through its ends to either side
    /// ([`bent_start`]); where none of them solves, it turned further
    /// ([`MORE_STARTS`]). On strings, where the way to them decides and not
    /// the start: the jumper pushed to either side ([`PUSH`]) and let go.
    /// Last the mirror image of the lowest found, the loop to the other
    /// side, so that of two level shapes never only one is seen.
    ///
    /// Not a proof: a shape none of the starts leads to is not found.
    ///
    /// Expected cost: about twice [`Stiff::solve`]'s (the bent starts need
    /// 4–8 Newton steps each, the hanging one 10), on strings five times.
    /// Exit clauses: [`Stiff::solve`]'s for each; a start that does not
    /// solve is left out, the first one's error where none does.
    #[allow(clippy::too_many_arguments)]
    fn lowest(
        &self,
        a: Vector3<f64>,
        b: Vector3<f64>,
        length: f64,
        load: Vector3<f64>,
        held: &Held,
        ea: f64,
        objects: &[(f64, Vector3<f64>)],
        hung: Option<RodShape>,
    ) -> Result<Rest, String> {
        let mut found: Vec<RodShape> = Vec::new();
        let mut failed = None;
        match hung.map_or_else(
            || self.solve(a, b, length, load, held, ea, objects, None),
            Ok,
        ) {
            Ok(shape) => found.push(shape),
            Err(e) => failed = Some(e),
        }
        let (rod, hanging) = self.rod(a, b, length, load, held, ea, objects)?;
        let budget = rod_budget();
        let free = matches!(held, Held::Free);
        let apart = |found: &mut Vec<RodShape>, start: &[Vector3<f64>]| {
            let known: Vec<&RodShape> = found.iter().collect();
            if let Ok(Some(shape)) = rod.solve_apart(start, &known, &budget) {
                found.push(shape);
            }
        };
        if free {
            for turn in STARTS {
                apart(&mut found, &bent_start(&rod, &hanging, turn));
            }
            if found.is_empty() {
                for turn in MORE_STARTS {
                    apart(&mut found, &bent_start(&rod, &hanging, turn));
                }
            }
        } else if let Some(across) = across_chord(a, b) {
            for side in [PUSH, -PUSH] {
                let pushed = load + across * (side * load.norm());
                let let_go = self
                    .solve(a, b, length, pushed, held, ea, objects, None)
                    .and_then(|blown| rod.solve_from(&blown, &budget));
                found.extend(let_go);
            }
        }
        let low = |found: &[RodShape]| {
            let least = found.iter().map(|s| s.energy).fold(f64::INFINITY, f64::min);
            (0..found.len())
                .filter(|&k| found[k].energy <= least + LEVEL_ENERGY)
                .reduce(|x, y| {
                    if farther_on(&found[y], &found[x]) {
                        y
                    } else {
                        x
                    }
                })
        };
        if let Some(k) = low(&found)
            && let Some(mirrored) = mirror_about_chord(&found[k], a, b)
        {
            if free {
                apart(&mut found, &mirrored.directions);
            } else {
                found.extend(rod.solve_from(&mirrored, &budget));
            }
        }
        let Some(k) = low(&found) else {
            return Err(failed.unwrap_or_default());
        };
        let shape = found.swap_remove(k);
        let other = found
            .into_iter()
            .filter(|o| largest_move(&o.points, &shape.points) > OTHER_STILL_APART)
            .min_by(|x, y| x.energy.total_cmp(&y.energy));
        Ok(Rest { shape, other })
    }

    /// The rod of `length` under `load` between `a` and `b`, held as `held`
    /// says, with the objects on it; and the pieces of its hinged catenary,
    /// the start of its solve.
    #[allow(clippy::too_many_arguments)]
    fn rod(
        &self,
        a: Vector3<f64>,
        b: Vector3<f64>,
        length: f64,
        load: Vector3<f64>,
        held: &Held,
        ea: f64,
        objects: &[(f64, Vector3<f64>)],
    ) -> Result<(Rod, Vec<Vector3<f64>>), String> {
        let props = CableProperties {
            unstressed_length: length,
            axial_stiffness: ea,
            load,
        };
        let hinged = element_shape(&props, a, b - a)?.0;
        let (pieces, holds, nodes) = match held {
            Held::Free | Held::Node { .. } => {
                let n = Self::pieces(length);
                let holds = match held {
                    // The string's node: the nearest to its fraction of
                    // the length.
                    Held::Node {
                        fraction,
                        weight,
                        string,
                    } => vec![RodHold {
                        piece: (fraction * n as f64).round().clamp(1.0, (n - 1) as f64) as usize,
                        offset: 0.0,
                        load: Vector3::new(0.0, 0.0, -*weight),
                        strings: vec![*string],
                        pin: None,
                        along: None,
                    }],
                    _ => Vec::new(),
                };
                (vec![length / n as f64; n], holds, resample(&hinged, n))
            }
            Held::Clamps(clamps) => {
                let (pieces, at) = clamp_pieces(length, clamps)?;
                let holds: Vec<RodHold> = clamps
                    .iter()
                    .zip(at)
                    .enumerate()
                    .map(|(k, (c, piece))| RodHold {
                        piece,
                        offset: 0.5,
                        load: Vector3::new(0.0, 0.0, -c.weight) + c.wind,
                        strings: c.strings.clone(),
                        pin: c.pin,
                        // Along its line the way the jumper goes: from the
                        // post or end before it to the next.
                        along: c.line.map(|e| {
                            let before = clamps[..k].iter().rev().find_map(|c| c.pin);
                            let after = clamps[k + 1..].iter().find_map(|c| c.pin);
                            let on = after.unwrap_or(b) - before.unwrap_or(a);
                            if e.dot(&on) < 0.0 { -e } else { e }
                        }),
                    })
                    .collect();
                let mut along = vec![0.0];
                for p in &pieces {
                    along.push(along.last().copied().unwrap_or(0.0) + p / length);
                }
                let nodes = resample_at(&hinged, &along);
                (pieces, holds, nodes)
            }
        };
        // The objects: loads held nowhere, at their shares of the length
        // (on the piece covering it).
        let mut holds = holds;
        let mut run = 0.0;
        let starts: Vec<f64> = pieces
            .iter()
            .map(|l| {
                let s = run;
                run += l;
                s
            })
            .collect();
        for (f, w) in objects {
            let s = (f * length).clamp(0.0, length);
            let k = starts
                .iter()
                .rposition(|x| *x <= s)
                .unwrap_or(0)
                .min(pieces.len() - 1);
            holds.push(RodHold {
                piece: k,
                offset: ((s - starts[k]) / pieces[k]).clamp(0.0, 1.0),
                load: *w,
                strings: Vec::new(),
                pin: None,
                along: None,
            });
        }
        let mut start: Vec<Vector3<f64>> = nodes.windows(2).map(|w| w[1] - w[0]).collect();
        for h in &holds {
            if let Some(e) = h.along {
                start[h.piece] = e * pieces[h.piece];
            }
        }
        let rod = Rod {
            a,
            b,
            pieces,
            q: load,
            ei: self.ei,
            springs: 0.0,
            start: self.start,
            end: self.end,
            holds,
        };
        Ok((rod, start))
    }

    /// Solves the rod of `length` under `load` between `a` and `b` (held
    /// as `held` says), starting from the hinged catenary; if that does
    /// not converge, the bending stiffness is brought in in steps; if that
    /// does not either, through its strings as springs
    /// ([`Rod::solve_through_springs`]: a rod locked on its way to its
    /// strings, or too short for them, said so). With `from`, the same
    /// rod solved under a load a little different: from that shape
    /// instead ([`Rod::solve_from`]; its error as it is).
    #[allow(clippy::too_many_arguments)]
    fn solve(
        &self,
        a: Vector3<f64>,
        b: Vector3<f64>,
        length: f64,
        load: Vector3<f64>,
        held: &Held,
        ea: f64,
        objects: &[(f64, Vector3<f64>)],
        from: Option<&RodShape>,
    ) -> Result<RodShape, String> {
        let (whole, mut start) = self.rod(a, b, length, load, held, ea, objects)?;
        let rod = |ei: f64| Rod {
            ei,
            ..whole.clone()
        };
        let budget = rod_budget();
        if let Some(from) = from {
            return rod(self.ei).solve_from(from, &budget);
        }
        let first = match rod(self.ei).solve(&start, &budget) {
            Ok(shape) => return Ok(shape),
            // (A post's top it cannot reach: no other start does.)
            Err(e) if e.starts_with("too short") => return Err(e),
            Err(e) => e,
        };
        let catenary = start.clone();
        let stepped = (|| -> Result<RodShape, String> {
            let mut shape = None;
            for f in [0.0, 0.05, 0.2, 0.5, 1.0] {
                let s = rod(self.ei * f).solve(&start, &budget)?;
                start = s.directions.clone();
                shape = Some(s);
            }
            Ok(shape.expect("five steps"))
        })();
        let second = match stepped {
            Ok(shape) => return Ok(shape),
            Err(e) => e,
        };
        // The strings as springs from soft to stiff (a rod locked on its way
        // to its strings), more steps each: the shape, or why there is none
        // in words.
        let budget = Budget::new()
            .max_iterations(400)
            .time_limit(std::time::Duration::from_secs(60));
        rod(self.ei)
            .solve_through_springs(&catenary, &budget)
            .map_err(|e| {
                if e.starts_with("too short") {
                    e
                } else {
                    format!(
                        "its shape was not found (the strings pulled to their lengths: \
                         {first}; with EI in steps: {second}; through springs: {e})"
                    )
                }
            })
    }
}

/// The turns of a stiff jumper's bent starts about the line through its ends
/// ([`Stiff::lowest`]), degrees: as it hangs, and to either side. With the
/// hanging catenary they found the lowest shape of every one of 24 000
/// solved from 36 starts each, and of those with two shapes over some 1 000
/// lengths and cases more with every constant of the solver's range
/// (`docs/theory/jumpers.md`, "A second shape in still air").
const STARTS: [f64; 3] = [0.0, 90.0, -90.0];

/// The further turns where no shape was found from [`STARTS`], degrees (a
/// few loops about to tip over, of some lengths of their sag's search).
const MORE_STARTS: [f64; 9] = [
    30.0, -30.0, 60.0, -60.0, 120.0, -120.0, 150.0, -150.0, 180.0,
];

/// The push sideways a jumper on strings is let go from ([`Stiff::lowest`]),
/// times its load. Any from a quarter to twice the load leads to the lowest
/// shape of every one met (some 100 jumpers in 12 cases).
const PUSH: f64 = 1.0;

/// Two shapes whose energies differ by less than this are level, J: what
/// lifts 1 kg by 1 mm. Rounding and the solver's tolerance are some 10⁻⁶ J;
/// the two shapes of a symmetric jumper, mirror images, are level but for
/// them.
const LEVEL_ENERGY: f64 = 0.01;

/// Of two level shapes, whether `x` is the one taken rather than `y`: the
/// one whose middle lies farther east (the first coordinate), within 1 mm
/// the one farther north, within 1 mm the lower one. A rule as good as any
/// other, but the same on every computer and for either order of the
/// jumper's ends.
fn farther_on(x: &RodShape, y: &RodShape) -> bool {
    let middle = |s: &RodShape| s.points.iter().sum::<Vector3<f64>>() / s.points.len() as f64;
    let d = middle(x) - middle(y);
    let by = |d: f64| (d.abs() > 1e-3).then_some(d > 0.0);
    by(d.x).or(by(d.y)).or(by(-d.z)).unwrap_or(false)
}

/// The pieces `hanging` of a jumper's hinged catenary turned by `turn`
/// degrees about the line through its ends, and bent into the directions its
/// clamps hold it in, less and less from each clamp to the middle: a smooth
/// start, much nearer the stiff wire's shape than the catenary itself.
fn bent_start(rod: &Rod, hanging: &[Vector3<f64>], turn: f64) -> Vec<Vector3<f64>> {
    let Some(axis) = nalgebra::Unit::try_new(rod.b - rod.a, 1e-9) else {
        return hanging.to_vec();
    };
    let turned = nalgebra::Rotation3::from_axis_angle(&axis, turn.to_radians());
    let length: f64 = rod.pieces.iter().sum();
    // 1 at a clamp, 0 from the middle on.
    let share = |t: f64| {
        let y = (1.0 - 2.0 * t).max(0.0);
        y * y * (3.0 - 2.0 * y)
    };
    let mut run = 0.0;
    hanging
        .iter()
        .zip(&rod.pieces)
        .map(|(d, piece)| {
            let t = (run + 0.5 * piece) / length;
            run += piece;
            let d = (turned * d).try_normalize(1e-12).unwrap_or(*d);
            let (from, to) = (
                rod.start.map_or(0.0, |_| share(t)),
                rod.end.map_or(0.0, |_| share(1.0 - t)),
            );
            (d * (1.0 - from - to)
                + rod.start.unwrap_or_default() * from
                + rod.end.unwrap_or_default() * to)
                .try_normalize(1e-6)
                .unwrap_or(d)
        })
        .collect()
}

/// What a rod's solve may take.
fn rod_budget() -> Budget {
    Budget::new()
        .max_iterations(150)
        .time_limit(std::time::Duration::from_secs(60))
}

/// Where a stiff jumper rests without wind ([`Stiff::lowest`]).
#[derive(Debug, Clone)]
struct Rest {
    /// Its stable shape of lowest energy.
    shape: RodShape,
    /// The lowest of its other stable shapes found, more than
    /// [`OTHER_STILL_APART`] away.
    other: Option<RodShape>,
}

impl Rest {
    /// What is said of a jumper that can rest in another shape too, between
    /// its ends `a` and `b`.
    fn note(&self, a: Vector3<f64>, b: Vector3<f64>) -> Option<String> {
        let other = self.other.as_ref()?;
        let of = |s: &RodShape| {
            format!(
                "sag {:.2} m, {:.0} N",
                sag_below_chord(&s.points, a, b),
                s.max_tension
            )
        };
        let apart = largest_move(&self.shape.points, &other.points);
        let more = other.energy - self.shape.energy;
        Some(format!(
            "without wind it can rest in two shapes: the one taken ({}) and another ({}), up to \
             {apart:.2} m away. {}. NOT ON THE SAFE SIDE for a jumper hung in the other shape: \
             of the checks only the clearances to the ground, the points, the other wires and the \
             structure look at it, in still air; a hinged clamp, another clamp angle or a smaller \
             sag can leave only one",
            of(&self.shape),
            of(other),
            if more.abs() <= LEVEL_ENERGY {
                "Their energies are level: the one lying farther east is taken".to_string()
            } else {
                let digits = if more < 1.0 { 2 } else { 1 };
                format!("The energy of the one taken is {more:.digits$} J lower")
            }
        ))
    }
}

/// What is said of a jumper given by `sag` whose wire, cut for it, turns
/// over ([`Cut::turns_over`]); `now`: its sag in this weather case.
fn turned_over_note(sag: f64, length: f64, now: f64) -> String {
    format!(
        "does not keep the sag of {sag} m it is given by: a wire cut for it ({length:.3} m) turns \
         over into another shape, which has the lower energy and is taken; its sag here is \
         {now:.2} m. A hinged clamp, another clamp angle or a smaller sag helps"
    )
}

/// A free stiff jumper (held nowhere between its ends, nothing on it) as it
/// rests, with everything that solve read: a jumper's last solve when it is
/// cut to its sag, which is often the one its weather case asks first (its
/// still air at the same temperature) — then taken as it is.
#[derive(Debug)]
struct FreeRod {
    given: FreeRodGiven,
    rest: Rest,
}

/// What [`Stiff::lowest`] reads of a free jumper, bit for bit.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FreeRodGiven {
    start: Option<[u64; 3]>,
    end: Option<[u64; 3]>,
    ei: u64,
    a: [u64; 3],
    b: [u64; 3],
    length: u64,
    load: [u64; 3],
    ea: u64,
}

impl FreeRodGiven {
    fn of(
        stiff: &Stiff,
        a: Vector3<f64>,
        b: Vector3<f64>,
        length: f64,
        load: Vector3<f64>,
        ea: f64,
    ) -> Self {
        let bits = |x: Vector3<f64>| [x.x.to_bits(), x.y.to_bits(), x.z.to_bits()];
        // (Every field named: one more is one more to compare.)
        let Stiff { start, end, ei } = stiff;
        Self {
            start: start.map(bits),
            end: end.map(bits),
            ei: ei.to_bits(),
            a: bits(a),
            b: bits(b),
            length: length.to_bits(),
            load: bits(load),
            ea: ea.to_bits(),
        }
    }
}

/// A jumper's cut: its unstressed length at its temperature, and the solve
/// that found it where it was one of a free stiff jumper (none: a hinged
/// jumper, a riser, a length kept from before).
#[derive(Debug)]
struct Cut {
    length: f64,
    /// The wire cut to that length does not keep the sag it was cut for: its
    /// shape of lowest energy is another one.
    turns_over: bool,
    rod: Option<FreeRod>,
}

impl From<f64> for Cut {
    fn from(length: f64) -> Self {
        Self {
            length,
            turns_over: false,
            rod: None,
        }
    }
}

/// A stiff jumper's rod at one wind pressure of a case (`rise`).
struct RodCase {
    stiff: Stiff,
    load: Vector3<f64>,
    held: Held,
    objects: Vec<(f64, Vector3<f64>)>,
}

/// The largest step of the wind pressure while it rises (`rise`), Pa.
pub const RISE_STEP: f64 = 100.0;

/// The smallest step of the wind pressure while it rises (`rise`), Pa:
/// a shape off its path by more than [`RISE_TOLERANCE`] in a step this
/// small is taken as it is — moved more than [`RISE_JUMP`], it snapped
/// over.
pub const RISE_MIN_STEP: f64 = 5.0;

/// How far a stiff jumper's shape solved at the next pressure may lie off
/// the one its path predicts (the last two shapes carried on, linearly)
/// before the step is halved (`rise`), m: 0.05 m and a quarter of the
/// predicted move. Off by more, it left its path for another shape
/// (another stable shape near by, a string going slack).
pub const RISE_TOLERANCE: f64 = 0.05;

/// A move of a stiff jumper's points in the smallest step of the rising
/// wind larger than this is a snap over to another stable shape
/// (`rise`), m.
pub const RISE_JUMP: f64 = 0.5;

/// The largest distance between the corresponding points of `a` and `b`.
fn largest_move(a: &[Vector3<f64>], b: &[Vector3<f64>]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(p, q)| (p - q).norm())
        .fold(0.0, f64::max)
}

/// A stiff jumper in the wind as the wind rises (2026-11-16): solved in
/// still air (from the hinged catenary, as always), then at the whole
/// multiples of [`RISE_STEP`] below `full` and at `full`, each from the
/// shape its path predicts there — the last two shapes carried on
/// linearly (`solve(pressure, from)`) — the same way to every pressure, so
/// that the shapes of two pressures of a case (its wind steps, its band's
/// levels) are of one path. A step whose shape lies off the prediction
/// by more than [`RISE_TOLERANCE`] (and a quarter of the predicted move),
/// or does not converge, is halved, down to [`RISE_MIN_STEP`]; there the
/// shape is taken as it is, and if it moved more than [`RISE_JUMP`] the
/// jumper snapped over to another stable shape (the one the energy leads
/// to from where it was, else the one found from the hinged catenary):
/// that pressure is returned with the shape.
///
/// Why: a jumper held at points by strings can have more than one stable
/// shape (on a real line, 2026-11-16: two loops held at two string-held
/// clamps, each stable lying to either side over every pressure up to
/// 1500 Pa). Solved from the hinged catenary at each pressure, the shape
/// found depended on that start — between 116 and 148 Pa it changed from
/// one to the other (through a third, and saddles of the energy before
/// [`crate::rod`] refused those), 1.2–1.9 m outside any swing band; the
/// jumper itself keeps its shape as the wind rises, until that shape stops
/// existing (one of them at about 1480 Pa).
///
/// Expected cost: ⌈full / 100 Pa⌉ solves from a near shape (~0.5 ms each
/// in release) besides the still air's, a few more at the start and where
/// the path bends. Exit clause: the steps are at least [`RISE_MIN_STEP`];
/// an error where the full pressure solves neither from the last shape nor
/// from the hinged catenary (as without the rising wind; without a
/// still-air shape the full pressure alone, as then).
pub(crate) fn rise(
    full: f64,
    solve: impl Fn(f64, Option<&RodShape>) -> Result<RodShape, String>,
) -> Result<(RodShape, Option<f64>), String> {
    // Without a still-air shape: the full pressure alone, as before.
    let Ok(shape) = solve(0.0, None) else {
        return solve(full, None).map(|s| (s, None));
    };
    let mut met = Met::default();
    let way = walk(
        Way {
            at: 0.0,
            shape,
            before: None,
        },
        full,
        &solve,
        &mut met,
    )?;
    Ok((way.shape, met.snap))
}

/// A stiff jumper on its way along the wind ([`walk`]): the pressure it is
/// at, its shape there, and the shape before with its pressure (the path's
/// last step, for the next one's prediction).
#[derive(Clone)]
struct Way {
    at: f64,
    shape: RodShape,
    before: Option<(f64, RodShape)>,
}

/// What a [`walk`] met: the first snap, and every jump (a step of the
/// smallest size off its predicted path, a cold restart, or with `back` a
/// jump found walking a step again strictly), Pa.
#[derive(Default)]
struct Met {
    snap: Option<f64>,
    jumps: Vec<f64>,
    /// Each step taken only thanks to the allowance for its predicted move
    /// (off the prediction by more than [`RISE_TOLERANCE`]) walked again on
    /// its own with no allowance (2026-11-17; the clearance runs' paths,
    /// [`rise_and_fall`]; `strict`): a shape that jumps inside it (one
    /// shape ending, another beginning, a long predicted move hiding the
    /// gap) is found where the steps reach the smallest size. The walk
    /// itself goes on as without. (Checking every step back as well — its
    /// new shape solved again at the pressure it came from — cost a third
    /// of the jumpers' time on a real line and found nothing more: left.)
    back: bool,
    /// Steps off their prediction by more than [`RISE_TOLERANCE`] are
    /// halved whatever their predicted move (a walk checking a step).
    strict: bool,
}

/// Walks a stiff jumper from where `way` is to the pressure `to`, up or
/// down (2026-11-17; [`rise`] walks up from still air): on the grid of
/// [`RISE_STEP`] in the direction walked, each step from the shape the path
/// predicts (the last two shapes carried on linearly — at a turn of
/// direction, back towards the shape before), halved down to
/// [`RISE_MIN_STEP`] while off the prediction by more than
/// [`RISE_TOLERANCE`] and a quarter of the predicted move, or not
/// converging; at the smallest step taken as it is, a jump (`met.jumps`),
/// and a move of more than [`RISE_JUMP`] a snap (`met.snap`, the first).
/// No shape near the last at the smallest step: on from the one found from
/// the hinged catenary (a jump and a snap); none there either: on from the
/// last shape, or at `to` that solve's error. Walking up from still air
/// gives the steps the rising wind always took (bit for bit).
///
/// Expected cost: |to − at| / 100 Pa solves from a near shape (~0.5 ms each
/// in release), more where the path bends. Exit clause: the steps are at
/// least [`RISE_MIN_STEP`].
fn walk(
    mut way: Way,
    to: f64,
    solve: &impl Fn(f64, Option<&RodShape>) -> Result<RodShape, String>,
    met: &mut Met,
) -> Result<Way, String> {
    let up = to >= way.at;
    let mut step = (to - way.at).abs();
    while if up { way.at < to } else { way.at > to } {
        // On the grid of [`RISE_STEP`] (the same states on the way to
        // every pressure: a shape found at a pressure does not depend on
        // the pressure asked), or a halved step towards it.
        let at = way.at;
        let next = if up {
            let grid = ((at / RISE_STEP + 1e-9).floor() + 1.0) * RISE_STEP;
            let next = (at + step).min(grid);
            if next >= to - 1e-9 { to } else { next }
        } else {
            let grid = ((at / RISE_STEP - 1e-9).ceil() - 1.0) * RISE_STEP;
            let next = (at - step).max(grid);
            if next <= to + 1e-9 { to } else { next }
        };
        let smallest = (next - at).abs() <= RISE_MIN_STEP + 1e-9;
        // The path carried on to `next`: points and directions.
        let r = way.before.as_ref().map_or(0.0, |(p, _)| {
            let back = at - p;
            if up && back > 0.0 {
                (next - at) / back.max(1e-9)
            } else if back.abs() > 1e-9 {
                (next - at) / back
            } else {
                0.0
            }
        });
        let on = |x: &[Vector3<f64>], y: Option<&[Vector3<f64>]>| -> Vec<Vector3<f64>> {
            match y {
                Some(y) if y.len() == x.len() => {
                    x.iter().zip(y).map(|(a, b)| a + (a - b) * r).collect()
                }
                _ => x.to_vec(),
            }
        };
        let shape = &way.shape;
        let points = on(
            &shape.points,
            way.before.as_ref().map(|(_, b)| b.points.as_slice()),
        );
        let mut from = shape.clone();
        from.directions = on(
            &shape.directions,
            way.before.as_ref().map(|(_, b)| b.directions.as_slice()),
        )
        .into_iter()
        .map(|d| d.try_normalize(1e-12).unwrap_or(d))
        .collect();
        let tolerance = if met.strict {
            RISE_TOLERANCE
        } else {
            RISE_TOLERANCE + 0.25 * largest_move(&points, &shape.points)
        };
        match solve(next, Some(&from)) {
            Ok(new) => {
                let off = largest_move(&points, &new.points);
                if off <= tolerance || smallest {
                    // (A first step has no path to lie off yet.)
                    if smallest && off > tolerance && way.before.is_some() {
                        met.jumps.push(next);
                    }
                    if met.back && !smallest && way.before.is_some() && off > RISE_TOLERANCE {
                        let mut check = Met {
                            strict: true,
                            ..Met::default()
                        };
                        let from = Way {
                            at,
                            shape: shape.clone(),
                            before: way.before.clone(),
                        };
                        if walk(from, next, solve, &mut check).is_err() {
                            met.jumps.push(next);
                        }
                        met.jumps.extend(check.jumps);
                    }
                    if smallest && largest_move(&shape.points, &new.points) > RISE_JUMP {
                        met.snap.get_or_insert(next);
                    }
                    way.before = Some((at, std::mem::replace(&mut way.shape, new)));
                    way.at = next;
                    step = (step * 2.0).min(RISE_STEP);
                } else {
                    step = (next - at).abs() / 2.0;
                }
            }
            Err(_) if !smallest => step = (next - at).abs() / 2.0,
            Err(_) => {
                // No shape near the last one: snapped over, to the one
                // found from the hinged catenary. None there either short
                // of `to`: on from the last shape (at `to`, as without the
                // walk: that solve's error).
                match solve(next, None) {
                    Ok(cold) => {
                        way.shape = cold;
                        way.before = None;
                    }
                    Err(_) if next != to => {}
                    Err(cold) => return Err(cold),
                }
                met.snap.get_or_insert(next);
                met.jumps.push(next);
                way.at = next;
                step = RISE_STEP;
            }
        }
    }
    Ok(way)
}

/// A shape found falling that lies within this of the shape found rising
/// at the same pressure is that shape (`rise_and_fall`), m: one
/// equilibrium reached from two sides differs by the solver's tolerance
/// (well under a millimetre); two stable shapes lie further apart (0.2 m
/// and more on a real line).
pub const FALLEN_SAME: f64 = 1e-3;

/// A stiff jumper's paths in the wind of a case solved at a pressure below
/// its own ([`rise_and_fall`]).
struct Paths {
    /// The shape it keeps as the wind rises from still air to the pressure
    /// solved, and where it first snapped on the way.
    shape: RodShape,
    snap: Option<f64>,
    /// Its shape as the wind falls back from the case's own pressure: None
    /// the same as `shape`, else the other shape or why there is none.
    falling: Option<Result<RodShape, String>>,
    /// Every jump on its paths, Pa.
    jumps: Vec<f64>,
}

/// A stiff jumper as the wind rises from still air to `full` (as
/// [`rise`]), and as it falls back to `full` from `top` above it
/// (2026-11-17): the rising path walked on up to `top`; where that runs
/// without a jump, the falling path is the rising one followed back (a
/// branch of stable shapes followed without leaving it — no snap, no
/// swap: the shapes of a stable equilibrium change continuously with the
/// wind and are followed back alike), else it is walked down from `top`
/// to `full` from the shape there. `full` 0: still air, its shape there
/// as [`rise`] finds it (from the hinged catenary).
///
/// Expected cost: [`rise`]'s, the walk from `full` to `top`, and where it
/// jumped the walk back (about twice [`rise`]'s for `full` half `top`).
/// Exit clauses: [`walk`]'s.
fn rise_and_fall(
    full: f64,
    top: f64,
    solve: impl Fn(f64, Option<&RodShape>) -> Result<RodShape, String>,
) -> Result<Paths, String> {
    let Ok(still) = solve(0.0, None) else {
        // Without a still-air shape: the full pressure alone, as before.
        return solve(full, None).map(|shape| Paths {
            shape,
            snap: None,
            falling: Some(Err("no shape in still air to rise from".into())),
            jumps: Vec::new(),
        });
    };
    let mut met = Met {
        back: true,
        ..Met::default()
    };
    let rising = walk(
        Way {
            at: 0.0,
            shape: still,
            before: None,
        },
        full,
        &solve,
        &mut met,
    )?;
    let snap = met.snap;
    let mut further = Met {
        back: true,
        ..Met::default()
    };
    let falling = match walk(rising.clone(), top, &solve, &mut further) {
        Err(e) => Some(Err(e)),
        Ok(_) if further.jumps.is_empty() => None,
        Ok(at_top) => {
            let mut back = Met {
                back: true,
                ..Met::default()
            };
            let fallen = walk(at_top, full, &solve, &mut back).map(|w| w.shape);
            further.jumps.extend(back.jumps);
            match fallen {
                // Back on the shape it rose to (within 1 mm: the solver's
                // tolerance on one shape reached from two sides).
                Ok(f) if largest_move(&f.points, &rising.shape.points) <= FALLEN_SAME => None,
                other => Some(other),
            }
        }
    };
    met.jumps.extend(further.jumps);
    Ok(Paths {
        shape: rising.shape,
        snap,
        falling,
        jumps: met.jumps,
    })
}

/// How far a second stable shape in still air lies at least from the one
/// solved to count as another shape ([`WindPath::still_shapes`]), m: the
/// rising wind's tolerance — closer, the same shape to the solver.
pub const OTHER_STILL_APART: f64 = RISE_TOLERANCE;

/// The level direction square to the line from `a` to `b`, to its left; none
/// for ends less than 1 mm apart in plan.
fn across_chord(a: Vector3<f64>, b: Vector3<f64>) -> Option<Vector3<f64>> {
    let h = (b - a).xy();
    (h.norm() >= 1e-3).then(|| Vector3::new(-h.y, h.x, 0.0) / h.norm())
}

/// The rod `shape` between `a` and `b` mirrored about the vertical plane
/// through `a` and `b` (its points and directions; the start of the search
/// for its other shape in still air, the loop to the other side). None for
/// ends less than 1 mm apart in plan.
pub(crate) fn mirror_about_chord(
    shape: &RodShape,
    a: Vector3<f64>,
    b: Vector3<f64>,
) -> Option<RodShape> {
    let n = across_chord(a, b)?;
    let flip = |d: Vector3<f64>| d - n * (2.0 * d.dot(&n));
    let mut m = shape.clone();
    m.points = shape.points.iter().map(|q| a + flip(q - a)).collect();
    m.directions = shape.directions.iter().map(|d| flip(*d)).collect();
    Some(m)
}

/// Two lengths closer than this whose sags are further apart than this: the
/// loop jumps from one resting shape to another between them, m.
const SAG_JUMP: f64 = 1e-3;

/// Unstressed length giving a stiff jumper `sag` in still air, by the
/// Illinois method from the hinged jumper's length; with the solve at that
/// length, the search's last.
///
/// A short stiff wire has more than one resting shape: at some length its
/// loop jumps from one to the other, and no length gives a sag between
/// their two. The search then closes in on that length, which is said with
/// both sags ([`SAG_JUMP`]) rather than one of them taken for the sag asked.
///
/// The sag also jumps, by a millimetre or two, where the number of pieces
/// changes (every 0.12 m of wire): nothing of the jumper's, only the model's.
/// A sag asked inside that gap has no length either; the one of the two
/// lengths at the change whose sag is nearer is taken (2026-12-16; before, it
/// was refused as a loop that jumps, or taken without a word, as the search
/// happened to go), at most [`PIECE_CHANGE_SAG`] off, and said in the
/// jumper's notes ([`at_piece_change`]). The two lengths do not depend on the
/// search.
///
/// The wire is cut for the shape that hangs with the sag asked; that shape
/// is not always the one of lowest energy at that length
/// ([`Stiff::lowest`]). Then the wire turns over, and the cut says so
/// ([`Cut::turns_over`], 2026-12-17).
///
/// Expected cost: ~5–15 rod solves (~1 ms each in release) and
/// [`Stiff::lowest`] once; exit clauses: 40 iterations (two solves more to
/// tell a jump, two at a change of the number of pieces), a 20× chord upper
/// bound.
fn stiff_length_for_sag(
    stiff: &Stiff,
    still: CableProperties,
    a: Vector3<f64>,
    b: Vector3<f64>,
    sag: f64,
    hinged: f64,
) -> Result<Cut, String> {
    let chord = (b - a).norm();
    let ea = still.axial_stiffness;
    // As it hangs; where that does not solve (the solver creeping along a
    // loop about to tip), the shape the other starts find (`false`).
    let solved = |l0: f64| -> Result<(f64, (RodShape, bool)), String> {
        let load = still.load;
        let hung = match stiff.solve(a, b, l0, load, &Held::Free, ea, &[], None) {
            Ok(shape) => (shape, true),
            Err(_) => {
                let rest = stiff.lowest(a, b, l0, load, &Held::Free, ea, &[], None)?;
                (rest.shape, false)
            }
        };
        Ok((sag_below_chord(&hung.0.points, a, b) - sag, hung))
    };
    let f = |l0: f64| solved(l0).map(|(off, _)| off);
    let found = |length: f64, (shape, hangs): (RodShape, bool)| -> Result<Cut, String> {
        let points = shape.points.clone();
        // (Only what solving from the hanging wire gave is handed on as such:
        // the very solves the case would do.)
        let hung = hangs.then_some(shape);
        let rest = stiff.lowest(a, b, length, still.load, &Held::Free, ea, &[], hung)?;
        Ok(Cut {
            length,
            turns_over: largest_move(&rest.shape.points, &points) > OTHER_STILL_APART,
            rod: Some(FreeRod {
                given: FreeRodGiven::of(stiff, a, b, length, still.load, ea),
                rest,
            }),
        })
    };
    let (mut lo, mut hi) = (chord * (1.0 + TAUT), hinged);
    let (mut flo, mut fhi) = (f(lo)?, f(hi)?);
    if flo >= 0.0 {
        return Err(format!(
            "a sag of {sag} m is less than the taut jumper's ({:.3} m)",
            flo + sag
        ));
    }
    while fhi < 0.0 {
        (lo, flo) = (hi, fhi);
        hi *= 1.3;
        if hi > 20.0 * chord {
            return Err(format!(
                "a sag of {sag} m needs more than 20× the chord length"
            ));
        }
        fhi = f(hi)?;
    }
    let mut side = 0;
    for _ in 0..40 {
        // Close to the length sought with a change of the number of pieces
        // between: on which side of it, or in its gap.
        let n = Stiff::pieces(lo);
        if hi - lo < SAG_JUMP && Stiff::pieces(hi) > n {
            let (below, above) = piece_change(n);
            let ((fb, b_shape), (fa, a_shape)) = (solved(below)?, solved(above)?);
            if fb >= 0.0 {
                (hi, fhi) = (below, fb);
            } else if fa <= 0.0 {
                (lo, flo) = (above, fa);
            } else if fa.min(-fb) <= PIECE_CHANGE_SAG {
                return if fa < -fb {
                    found(above, a_shape)
                } else {
                    found(below, b_shape)
                };
            } else {
                // The loop itself jumps there.
                (lo, hi) = (below, above);
                break;
            }
            side = 0;
        }
        let mid = (lo * fhi - hi * flo) / (fhi - flo);
        let (fm, shape) = solved(mid)?;
        if fm.abs() < 1e-8 {
            return found(mid, shape);
        }
        if hi - lo < 1e-12 * chord {
            if fm.abs() > SAG_JUMP {
                break;
            }
            return found(mid, shape);
        }
        if fm < 0.0 {
            (lo, flo) = (mid, fm);
            if side == -1 {
                fhi /= 2.0;
            }
            side = -1;
        } else {
            (hi, fhi) = (mid, fm);
            if side == 1 {
                flo /= 2.0;
            }
            side = 1;
        }
    }
    // (`flo` and `fhi` are the method's weights by now, not the sags.)
    let (below, above) = (f(lo)? + sag, f(hi)? + sag);
    if hi - lo < SAG_JUMP && above - below > SAG_JUMP {
        return Err(format!(
            "no length gives a sag of {sag} m: at {lo:.2} m of wire the stiff loop jumps from a \
             sag of {below:.2} m to {above:.2} m; give a sag outside these two, or a length"
        ));
    }
    Err(format!("sag {sag} m: no length found in 40 iterations"))
}

/// The bending stiffness of a jumper and the directions its end clamps hold
/// it in (`None`: hinged).
fn stiffness(
    line: &Line,
    jumper: &Jumper,
    shapes: &[SectionShape],
    cable: &Cable,
    load: Vector3<f64>,
) -> Option<Stiff> {
    let stiff = rod_ends(line, jumper, shapes, cable, load);
    (stiff.ei > 0.0 && (stiff.start.is_some() || stiff.end.is_some())).then_some(stiff)
}

/// The bending stiffness of a jumper and the directions its end clamps hold
/// it in, whether or not it is stiff (`load`: the case's load on it, per
/// metre: which way its clamps' angles turn).
fn rod_ends(
    line: &Line,
    jumper: &Jumper,
    shapes: &[SectionShape],
    cable: &Cable,
    load: Vector3<f64>,
) -> Stiff {
    let ei = jumper_bending_stiffness(jumper, cable, &line.defaults);
    let angle = line.defaults.jumper_exit_angle_deg;
    // At a post insulator's top the clamp holds it in a direction fixed to
    // the structure (decided 2026-11-14), else as at a section's end.
    let (from, to) = (jumper.from.point(), jumper.to.point());
    Stiff {
        start: from.and_then(|p| {
            post_direction(line, p, to).or_else(|| {
                clamp_direction(
                    line,
                    shapes,
                    p,
                    jumper.angle_from_deg.unwrap_or(angle),
                    load,
                )
            })
        }),
        // Arriving at the clamp: against the direction it holds.
        end: to
            .and_then(|p| {
                post_direction(line, p, from).or_else(|| {
                    clamp_direction(line, shapes, p, jumper.angle_to_deg.unwrap_or(angle), load)
                })
            })
            .map(|d| -d),
        ei,
    }
}

/// The direction a post insulator's clamp holds a jumper in at the wire
/// point of `point` (decided 2026-11-14: "a fixed exit angle"), fixed to the
/// structure whatever the weather: its `exit_angle_deg` from the horizontal
/// (none: level) and its `exit_direction_deg` in plan in the structure's
/// axes (none: towards the wire point of the jumper's `other` end as given;
/// without one, ahead along the line). `None` where no post holds it.
fn post_direction(
    line: &Line,
    point: &SectionPoint,
    other: Option<&SectionPoint>,
) -> Option<Vector3<f64>> {
    let structure = line.structure(&point.structure)?;
    let wire = structure.wire_at_set(point.set)?;
    let post = structure.any_post_at(&wire.label)?;
    let up = post.exit_angle_deg.unwrap_or(0.0).to_radians();
    let plan = match post.exit_direction_deg {
        Some(d) => {
            let d = d.to_radians();
            crate::links::from_structure_axes(structure.orientation_deg, [d.sin(), d.cos(), 0.0])
        }
        None => other
            .and_then(|o| line.structure(&o.structure)?.wire_at_set(o.set))
            .map(|o| {
                [
                    o.position[0] - wire.position[0],
                    o.position[1] - wire.position[1],
                    0.0,
                ]
            })
            .filter(|d| d[0].hypot(d[1]) > 1e-6)
            .unwrap_or_else(|| {
                crate::links::from_structure_axes(structure.orientation_deg, [0.0, 1.0, 0.0])
            }),
    };
    let h = plan[0].hypot(plan[1]);
    if h < 1e-12 {
        return None;
    }
    Some(Vector3::new(
        plan[0] / h * up.cos(),
        plan[1] / h * up.cos(),
        up.sin(),
    ))
}

/// The line the clamp of fixed post `post` of `structure` holds a jumper
/// passing through it in, one straight line on both sides (2026-12-28; a unit
/// vector, either way along it): the post's exit angle in its exit direction,
/// fixed to the structure whatever the weather. A level clamp without a
/// direction lies in plan along the line between the jumper's ends as given.
/// None: free to turn — the post gives neither, or an angle alone, which says
/// not on which side it goes down.
pub(crate) fn clamp_line_on_post(
    line: &Line,
    jumper: &Jumper,
    structure: &crate::Structure,
    post: &crate::InsulatorString,
) -> Option<Vector3<f64>> {
    let up = post.exit_angle_deg.unwrap_or(0.0).to_radians();
    let plan = match (post.exit_direction_deg, post.exit_angle_deg) {
        (Some(d), _) => {
            let d = d.to_radians();
            crate::links::from_structure_axes(structure.orientation_deg, [d.sin(), d.cos(), 0.0])
        }
        (None, Some(0.0)) => {
            let at = |end: &crate::JumperEnd| {
                let p = end.point()?;
                Some(line.structure(&p.structure)?.wire_at_set(p.set)?.position)
            };
            (at(&jumper.from).zip(at(&jumper.to)))
                .map(|(a, b)| [b[0] - a[0], b[1] - a[1], 0.0])
                .filter(|d| d[0].hypot(d[1]) > 1e-6)
                .unwrap_or_else(|| {
                    crate::links::from_structure_axes(structure.orientation_deg, [0.0, 1.0, 0.0])
                })
        }
        (None, _) => return None,
    };
    let plan = Vector3::new(plan[0], plan[1], 0.0).try_normalize(1e-12)?;
    Some(plan * up.cos() + Vector3::z() * up.sin())
}

/// A jumper's support clamps to solve: each clamp's strings from the
/// structure (tops, lengths) and the weight on it per subconductor (half of
/// each string's, and its wire point's), and the wind on its strings (half
/// of each: `wind` N per m² of wind area, across the line as on the
/// line's suspension strings). A clamp on a **fixed post** (2026-12-26): its
/// middle held fast at the post's top, the clamp free to turn about it or
/// held in one direction ([`clamp_line_on_post`], 2026-12-28), the weight there
/// its wire point's alone — the post stands on the structure
/// and carries its own weight and wind itself ([`crate::post::own_load`]).
fn clamp_holds(
    line: &Line,
    jumper: &Jumper,
    shapes: &[SectionShape],
    context: &TapContext,
    bundle: u32,
    wind: &dyn Fn(&crate::Structure) -> Vector3<f64>,
) -> Result<Vec<ClampHold>, String> {
    jumper
        .supports()
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let id = c.structure_id(jumper);
            let n = k + 1;
            let structure = line
                .structure(id)
                .ok_or_else(|| format!("support clamp {n}: unknown structure {id}"))?;
            let (wire, strings) = crate::clamp_strings(structure, &c.wire)
                .map_err(|m| format!("support clamp {n}: {m}"))?;
            if let Some(post) = structure.post_at(&c.wire) {
                post.check_assembly(&structure.id)
                    .map_err(|m| format!("support clamp {n}: {m}"))?;
                return Ok(ClampHold {
                    at: c.at,
                    length: c.clamp_length,
                    weight: wire.weight / f64::from(bundle),
                    wind: Vector3::zeros(),
                    strings: Vec::new(),
                    // (Where a post that gives way moved to.)
                    pin: Some(context.top(id, &c.wire).unwrap_or(v(wire.position))),
                    line: clamp_line_on_post(line, jumper, structure, post),
                });
            }
            let wind = wind(structure);
            let mut weight = wire.weight;
            let mut push = Vector3::zeros();
            let mut held = Vec::with_capacity(strings.len());
            for s in strings {
                s.check_assembly(&structure.id)
                    .map_err(|m| format!("support clamp {n}: {m}"))?;
                let top = string_top(line, shapes, structure, s);
                let length = structure.string_length(s);
                let (Some(top), Some(length)) = (top, length) else {
                    return Err(format!("support clamp {n}: string {} has no top", s.label));
                };
                weight += s.weight / 2.0;
                push += wind * (0.5 * s.wind_area);
                held.push(RodString {
                    top,
                    length,
                    // A string that may take compression pushes too, and
                    // a hinged post (2026-11-15: before, it hung as a
                    // tension-only string).
                    push: s.compression.is_some() || (s.post && s.hinged),
                });
            }
            Ok(ClampHold {
                at: c.at,
                length: c.clamp_length,
                weight: weight / f64::from(bundle),
                wind: push / f64::from(bundle),
                strings: held,
                pin: None,
                line: None,
            })
        })
        .collect()
}

/// The wind in `case` on the strings a jumper passes through at `structure`,
/// N per m² of their wind area: across the line from the case's side
/// (`along`: the line's direction at the jumper), at an angle the full
/// pressure along where it blows. On a line without an alignment (`along`
/// none; 2026-12-27, before: no wind on them) across the structure's ahead
/// axis, as on a fixed post ([`crate::post::own_load`]).
fn wind_on_strings(
    case: &WeatherCase,
    along: Option<[f64; 2]>,
    structure: &crate::Structure,
) -> Vector3<f64> {
    if let Some([x, y]) = along.and_then(|a| case.towards_at(a)) {
        return Vector3::new(x, y, 0.0) * case.wind_pressure.si();
    }
    let a = along.unwrap_or_else(|| crate::post::ahead_of(structure));
    Vector3::new(-a[1], a[0], 0.0) * (case.wind_pressure.si() * case.wind_from.to_left())
}

/// Where a helping string's top is in the case of `shapes`: a structure
/// point; below another string, where that wire point is solved (a
/// section's clamp), else where it is in still air.
fn string_top(
    line: &Line,
    shapes: &[SectionShape],
    structure: &crate::Structure,
    s: &crate::InsulatorString,
) -> Option<Vector3<f64>> {
    match structure.point(&s.top) {
        Some(p) => Some(v(p.position)),
        None => match crate::chained_top(line, structure, s) {
            Some(p) => end_position(line, shapes, &p).ok(),
            None => structure.wire(&s.top).map(|w| v(w.position)),
        },
    }
}

/// The support shapes of a solved rod: the clamps, or the support string.
fn support_shapes(
    line: &Line,
    jumper: &Jumper,
    shapes: &[SectionShape],
    shape: &RodShape,
    bundle: u32,
) -> Vec<JumperSupportShape> {
    let scale = f64::from(bundle);
    if let Some(s) = &jumper.support() {
        return shape
            .holds
            .iter()
            .map(|h| JumperSupportShape {
                structure: String::new(),
                wire: String::new(),
                clamp: p(h.point),
                direction: p(h.direction),
                strings: vec![JumperStringShape {
                    label: String::new(),
                    top: s.point,
                    force: h.forces[0] * scale,
                    on_post: None,
                    on_post_moment: [0.0; 3],
                    limits: Default::default(),
                    swing: crate::swing(0.0, s.point, p(h.point)),
                }],
            })
            .collect();
    }
    jumper
        .supports()
        .iter()
        .zip(&shape.holds)
        .map(|(c, h)| {
            let id = c.structure_id(jumper);
            let strings = line
                .structure(id)
                .and_then(|st| crate::clamp_strings(st, &c.wire).ok().map(|(_, x)| (st, x)))
                .map(|(st, strings)| {
                    if let Some(post) = st.post_at(&c.wire) {
                        // Fixed: all of its force on the post's top.
                        let base = st.node(&post.top).map_or([0.0; 3], |b| b.position());
                        let on = h.on_pin * scale;
                        let axis = (h.point - v(base)).try_normalize(1e-9).unwrap_or_default();
                        return vec![JumperStringShape {
                            label: post.label.clone(),
                            top: base,
                            force: on.dot(&axis),
                            on_post: Some(p(on)),
                            on_post_moment: p(h.moment * scale),
                            limits: post.limits(),
                            swing: Default::default(),
                        }];
                    }
                    strings
                        .iter()
                        .zip(&h.forces)
                        .map(|(x, f)| {
                            let top = string_top(line, shapes, st, x).map_or([0.0; 3], p);
                            JumperStringShape {
                                label: x.label.clone(),
                                top,
                                force: f * scale,
                                on_post: None,
                                on_post_moment: [0.0; 3],
                                limits: x.limits(),
                                swing: crate::swing(st.orientation_deg, top, p(h.point)),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            JumperSupportShape {
                structure: id.to_owned(),
                wire: c.wire.clone(),
                clamp: p(h.point),
                direction: p(h.direction),
                strings,
            }
        })
        .collect()
}

/// The unstressed length, at the jumper's temperature, giving its sag (or,
/// a riser, its tension) in still air between the section ends solved in
/// `shapes` (its design case: still air at that temperature).
fn cut_length(
    line: &Line,
    jumper: &Jumper,
    shapes: &[SectionShape],
    cable: &Cable,
) -> Result<Cut, LineError> {
    let invalid = |m: String| LineError::Invalid(format!("jumper {}: {m}", jumper.id));
    let cable = &cut_cable(cable, jumper);
    let at = |end: &crate::JumperEnd| {
        let p = end
            .point()
            .ok_or_else(|| invalid("on a tap: give its length".into()))?;
        end_position(line, shapes, p).map_err(|e| invalid(e.to_string()))
    };
    if let Some(tension) = jumper.tension {
        return riser::design_length(
            line,
            jumper,
            cable,
            tension,
            at(&jumper.from)?,
            at(&jumper.to)?,
        )
        .map(Cut::from)
        .map_err(invalid);
    }
    let sag = jumper
        .sag
        .ok_or_else(|| invalid("needs a length or a sag".into()))?;
    let a = at(&jumper.from)?;
    let b = at(&jumper.to)?;
    let still = CableProperties {
        unstressed_length: 1.0,
        axial_stiffness: cable.axial_stiffness().si(),
        load: Vector3::new(0.0, 0.0, -cable.weight().si()),
    };
    let budget = Budget::new().max_iterations(200);
    let hinged = length_for_sag(still, a, b, sag, &budget).map_err(invalid)?;
    match stiffness(line, jumper, shapes, cable, still.load) {
        Some(stiff) => stiff_length_for_sag(&stiff, still, a, b, sag, hinged).map_err(invalid),
        None => Ok(hinged.into()),
    }
}

/// The jumper's cable with its own weight per metre of unstressed cable at
/// the jumper's temperature (that of its cut length or sag): the data
/// sheet's, at its reference temperature, over the thermal stretch between
/// them, \\( w_{ref}\\, e^{-\alpha (t - t_{ref})} \\) (decision
/// 2026-10-21). Applied again, nothing changes.
pub fn cut_cable(cable: &Cable, jumper: &Jumper) -> Cable {
    let t = ohl_core::units::Temperature::from_celsius(jumper.temperature);
    cable.with_mass_at(t, cable.weight_factor_at(t))
}

/// A riser alone (a jumper given by its tension, the module `riser`; for
/// validation): its cut length for `tension` at its higher end between
/// `a` and `b` in still air (own weight `w` N/m, axial stiffness `ea` N),
/// and with that length its shape under `load` (N per unstressed metre):
/// the length, the nodes and the forces it exerts on its two ends.
pub fn taut_riser(
    a: Point,
    b: Point,
    tension: f64,
    w: f64,
    ea: f64,
    load: Point,
) -> Result<(f64, Vec<Point>, [Point; 2]), String> {
    let (a, b) = (v(a), v(b));
    let l = riser::cut_length(a, b, tension, w, ea, &[])?;
    let s = riser::solve_taut(a, b, l, ea, v(load), &[])?;
    Ok((l, s.points.iter().map(|q| p(*q)).collect(), s.ends.map(p)))
}

/// The weather case `case` on jumper `jumper` (of cable `cable`): its wind
/// times the jumper's factor ([`Line::jumper_wind_factor`]: the local wind,
/// a load case's own), its ice times its local factor
/// ([`Line::jumper_local_ice_factor`], not below the case's least load) and
/// a load case's own
/// ([`Line::jumper_case_factors`]; a thickness turned into the one weighing
/// that much on the jumper's wire). The case as before without them.
fn jumper_case(line: &Line, jumper: &Jumper, case: &WeatherCase, cable: &Cable) -> WeatherCase {
    let local = case
        .with_wind_factor(line.jumper_wind_factor(jumper))
        .with_ice_factor(line.jumper_local_ice_factor(jumper));
    match line.jumper_case_factors(jumper) {
        Some((ice, _)) => local.with_ice_load_factor(ice, cable.diameter),
        None => local,
    }
}

/// Solves one jumper in a weather case, between the solved section ends,
/// with what the jumpers solved before it give ([`TapContext`]; the
/// default: none): its taps on their points, the loads of the jumpers
/// hanging on its own points. A tap end is a hinge: no direction held
/// there.
pub fn solve_jumper_in(
    line: &Line,
    jumper: &Jumper,
    shapes: &[SectionShape],
    cable: &Cable,
    case: &WeatherCase,
    context: &TapContext,
) -> Result<JumperShape, LineError> {
    solve_jumper_cut(line, jumper, shapes, cable, case, context, None)
}

/// [`solve_jumper_in`] with the `cut` whose length the jumper carries: the
/// free jumper solved then is taken where the case asks that very solve
/// ([`Stiff::lowest_unless`]).
fn solve_jumper_cut(
    line: &Line,
    jumper: &Jumper,
    shapes: &[SectionShape],
    cable: &Cable,
    case: &WeatherCase,
    context: &TapContext,
    mut cut: Option<Cut>,
) -> Result<JumperShape, LineError> {
    let invalid = |m: String| LineError::Invalid(format!("jumper {}: {m}", jumper.id));
    // The local wind at its structures (roadmap O15): the largest of the
    // spans next to them (1 without); a load case's own weather on the
    // spans at its ends.
    let case = &jumper_case(line, jumper, case, cable);
    // Its own weight per metre at its temperature.
    let cable = &cut_cable(cable, jumper);
    // Its ends are the solved clamps: a section through an end that did not
    // solve leaves no clamp (the attachment's data point would be a wrong,
    // plausible-looking end).
    for end in jumper.points() {
        let solved = |id: &str| {
            crate::lookups::shapes_with(shapes, |ids| !ids.of(shapes, id).is_empty())
                .unwrap_or_else(|| shapes.iter().any(|x| x.section == id))
        };
        if let Some(s) = line.sections_at_point(end).find(|s| !solved(&s.id)) {
            return Err(invalid(format!(
                "section {} at its end at {} is not solved in this weather case",
                s.id, end.structure
            )));
        }
    }
    // The strings its ends hang on (its support clamps': [`clamp_holds`]).
    for end in jumper.points() {
        let Some(structure) = line.structure(&end.structure) else {
            continue;
        };
        let Some(wire) = structure.wire_at_set(end.set) else {
            continue;
        };
        for x in structure.strings_to(&wire.label) {
            x.check_assembly(&structure.id).map_err(invalid)?;
        }
    }
    let moved = |point: &SectionPoint| context.moved.iter().find(|m| m.point == *point);
    let end = |end: &crate::JumperEnd| match end {
        crate::JumperEnd::Wire(point) => match moved(point) {
            // On a pivoting post: its clamp turned with it (2026-11-15).
            Some(m) => Ok(v(m.at)),
            None => match context.top_of(line, point) {
                Some(top) => Ok(top),
                None => end_position(line, shapes, point).map_err(|e| invalid(e.to_string())),
            },
        },
        crate::JumperEnd::Tap { tap } => tap_position(line, shapes, context, tap).map_err(invalid),
    };
    let a = end(&jumper.from)?;
    let b = end(&jumper.to)?;
    // The jumpers hanging on its points (whole bundle), by where they are.
    let hanging = |length: f64| -> Vec<(f64, Vector3<f64>)> {
        let horizontal = (b - a).xy().norm();
        context
            .loads
            .iter()
            .filter_map(|(label, f)| {
                let p = jumper.points.iter().find(|p| &p.label == label)?;
                Some((place_fraction(&p.at, length, horizontal), v(*f)))
            })
            .collect()
    };
    let d = b - a;
    if jumper.rigid {
        // A straight member between the clamps.
        let points: Vec<Vector3<f64>> = (0..=16).map(|k| a + d * (k as f64 / 16.0)).collect();
        let low = if a.z <= b.z { a } else { b };
        // Held at both ends: half its weight, ice and wind on each — the
        // wind as on every jumper, the line's from the case's side, the
        // full pressure square to it in plan (decided 2026-11-14: before,
        // the weight and ice only; not on the safe side where its own end
        // forces are used — its own pull, a tap).
        let along = line.jumper_direction(jumper, [0.5 * (a.x + b.x), 0.5 * (a.y + b.y)]);
        let per_metre =
            crate::solve::wire_load_in_line_wind(case, cable, d, along, &line.solver.wind);
        let half = per_metre * d.norm() * f64::from(line.jumper_bundle(jumper).count.max(1)) / 2.0;
        // Its objects shared between the ends by where they are.
        let mut ends = [half; 2];
        let mut loads = object_loads(
            jumper,
            cable,
            case,
            d.norm(),
            d.xy().norm(),
            towards_on_objects(line, jumper, case, along, d),
            line.jumper_bundle(jumper).count,
        );
        loads.extend(hanging(d.norm()));
        for (f, w) in loads {
            ends[0] += w * (1.0 - f);
            ends[1] += w * f;
        }
        return Ok(JumperShape {
            jumper: jumper.id.clone(),
            sag: 0.0,
            point_positions: point_positions(jumper, &points, d.norm()),
            points: points.iter().map(|q| p(*q)).collect(),
            unstressed_length: d.norm(),
            low_point: p(low),
            max_tension: 0.0,
            end_forces: ends.map(p),
            end_moments: [[0.0; 3]; 2],
            supports: Vec::new(),
            taut: false,
            strength_use: 0.0,
            surface_radius: case.iced_diameter(cable.diameter).si() / 2.0,
            polyline_error: 0.0,
            pivots: Vec::new(),
            snap: None,
            falling: Falling::NotSolved,
            jumps: Vec::new(),
            other_still: None,
            still_apart: None,
            notes: Vec::new(),
        });
    }
    // With an end on a turned pivoting post (2026-11-15) the wind keeps the
    // direction and the size it has on the jumper as given: it blows from
    // one side whatever the post's turn (the full pressure square to the
    // jumper in plan, turned with it, would drive the post round without
    // end — no wind does that), its full pressure kept (on the safe side
    // for the jumper's swing: a wire turned from square to the wind takes
    // less).
    let (wa, wb) = if context.moved.is_empty() {
        (a, b)
    } else {
        let given = |end: &crate::JumperEnd| match end {
            crate::JumperEnd::Wire(point) => end_position(line, shapes, point).ok(),
            crate::JumperEnd::Tap { tap } => tap_position(line, shapes, context, tap).ok(),
        };
        given(&jumper.from).zip(given(&jumper.to)).unwrap_or((a, b))
    };
    // Given by its tension: a taut wire, any direction (the riser).
    if let Some(tension) = jumper.tension {
        let cut = match jumper.length {
            Some(l) => l,
            // Not cut yet: in this case's ends, still air at its
            // temperature (the design case; other cases get the length
            // cut there, see [`solve_jumpers`]).
            None => riser::design_length(line, jumper, cable, tension, a, b).map_err(invalid)?,
        };
        return riser::shape(line, jumper, cable, case, a, b, (wa, wb), cut, &hanging)
            .map_err(invalid);
    }
    if d.xy().norm() < 0.1 {
        return Err(invalid(
            "ends less than 0.1 m apart horizontally: a vertical jumper is given by its tension \
             (a riser)"
                .into(),
        ));
    }
    let ea = cable.axial_stiffness().si();
    // The line's wind, whichever way the jumper was entered: across the
    // line from the case's side (a jumper across the line takes little).
    let along = line.jumper_direction(jumper, [0.5 * (wa.x + wb.x), 0.5 * (wa.y + wb.y)]);
    // Lengthened or shortened like the line's cables (below): its own
    // weight spread over that length, so it weighs the same hot or cold
    // (ice and wind per metre of the real jumper).
    let thermal = line
        .bimetallic
        .apply(cable)
        .free_thermal_strain(case.temperature.celsius() - jumper.temperature)
        .exp();
    let load = wire_load_in_line_wind(case, cable, wb - wa, along, &line.solver.wind)
        + Vector3::new(0.0, 0.0, cable.weight().si() * (1.0 - 1.0 / thermal));
    // As catenary elements (taut, or on a support string): the own weight
    // per unit unstressed length, the ice and wind per metre of the
    // stretched jumper (the rod is inextensible: the same there) — or per
    // unit unstressed length too, as the line's calculation options say
    // (2026-10-21).
    let own = Vector3::new(0.0, 0.0, -cable.weight().si() / thermal);
    let (own, stretched) = match line.solver.loads_per {
        crate::LoadsPer::Stretched => (own, load - own),
        crate::LoadsPer::Unstretched => (load, Vector3::zeros()),
    };
    // A post's clamp turned with the post holds it turned the same way.
    let turned = |d: Option<Vector3<f64>>, end: &crate::JumperEnd| {
        let d = d?;
        Some(match end.point().and_then(moved) {
            Some(m) => {
                let axis = nalgebra::Unit::new_normalize(v(m.axis));
                nalgebra::Rotation3::from_axis_angle(&axis, m.turn) * d
            }
            None => d,
        })
    };
    // A tap is a hinge: no direction held there.
    let hinged = |mut s: Stiff| {
        if jumper.from.as_tap().is_some() {
            s.start = None;
        }
        if jumper.to.as_tap().is_some() {
            s.end = None;
        }
        s.start = turned(s.start, &jumper.from);
        s.end = turned(s.end, &jumper.to);
        s
    };
    let stiff = stiffness(line, jumper, shapes, cable, load)
        .map(hinged)
        .filter(|s| s.ei > 0.0 && (s.start.is_some() || s.end.is_some()));
    let reference = match (jumper.length, jumper.sag) {
        (Some(length), _) => length,
        // Given by its sag: cut in this case (the design case; other cases
        // get the length cut there, see [`solve_jumpers`]).
        (None, Some(_)) => cut.insert(cut_length(line, jumper, shapes, cable)?).length,
        (None, None) => return Err(invalid("needs a length or a sag".into())),
    };
    // Lengthened or shortened like the line's cables: a bimetallic cable
    // by the line's model (its outer strands in compression up to their
    // limit when warmer, then the core alone); unstressed at its
    // temperature.
    let l0 = reference * thermal;
    let props = CableProperties {
        unstressed_length: l0,
        axial_stiffness: ea,
        load,
    };

    let bundle = line.jumper_bundle(jumper).count.max(1);
    // Clamps swung apart further than the jumper is long (free strain
    // strings in the wind: 0.6 m on a real line at 650 Pa): it would be
    // taut and hold them back, and the pull of a jumper on its clamps is
    // not modelled — sections are solved first. Said so, instead of a
    // stretched jumper at hundreds of kN or a solver that cannot settle.
    // Taut: stretched as an elastic cable (its bending left out, small
    // beside its tension), its pull holding the clamps back.
    let taut = d.norm() >= l0 * (1.0 - TAUT);
    let rts = cable.rated_tensile_strength.si().max(1e-9);
    if taut && (!jumper.supports().is_empty() || !jumper.points.is_empty()) {
        return Err(invalid(format!(
            "taut: {l0:.2} m long between clamps {:.2} m apart in this weather case, with \
             helping strings or points along it (a taut jumper is solved as a plain wire)",
            d.norm()
        )));
    }
    // Its objects, per subconductor (their wind as the wire's, below: its
    // direction from the ends as given).
    let towards = towards_on_objects(line, jumper, case, along, wb - wa);
    let objects: Vec<(f64, Vector3<f64>)> = object_loads(
        jumper,
        cable,
        case,
        l0,
        d.xy().norm(),
        towards,
        line.jumper_bundle(jumper).count,
    )
    .into_iter()
    .chain(hanging(l0))
    .map(|(f, w)| (f, w / f64::from(bundle)))
    .collect();
    // Support clamps and objects: always the rod (it keeps the jumper
    // straight through its clamps whatever its stiffness, and takes
    // loads at points).
    let supports = jumper.supports();
    let support = jumper.support();
    let stiff = if taut {
        None
    } else if !supports.is_empty() {
        Some(hinged(rod_ends(line, jumper, shapes, cable, load)))
    } else if !objects.is_empty() {
        stiff.or_else(|| Some(hinged(rod_ends(line, jumper, shapes, cable, load))))
    } else {
        stiff
    };
    if let Some(stiff) = &stiff {
        // Half the string's weight per wire on the jumper.
        let held = match &support {
            Some(s) => Held::Node {
                fraction: s.fraction,
                weight: s.weight / f64::from(bundle) / 2.0,
                string: RodString {
                    top: v(s.point),
                    length: s.length,
                    push: false,
                },
            },
            None if !supports.is_empty() => {
                let wind = |s: &crate::Structure| wind_on_strings(case, along, s);
                Held::Clamps(
                    clamp_holds(line, jumper, shapes, context, bundle, &wind).map_err(invalid)?,
                )
            }
            None => Held::Free,
        };
        // In the wind: the shape it keeps as the wind rises from still
        // air (2026-11-16, `rise`); the rod at a pressure of the case:
        // its loads, its clamps' directions turned with them, the wind on
        // its strings (the loads of jumpers hanging on it as in the case).
        let rod_at = |pressure: f64| -> Result<RodCase, String> {
            let mut c = case.clone();
            c.wind_pressure = ohl_core::units::Stress::from_si(pressure);
            let load = wire_load_in_line_wind(&c, cable, wb - wa, along, &line.solver.wind)
                + Vector3::new(0.0, 0.0, cable.weight().si() * (1.0 - 1.0 / thermal));
            let objects: Vec<(f64, Vector3<f64>)> = object_loads(
                jumper,
                cable,
                &c,
                l0,
                d.xy().norm(),
                towards,
                line.jumper_bundle(jumper).count,
            )
            .into_iter()
            .chain(hanging(l0))
            .map(|(f, w)| (f, w / f64::from(bundle)))
            .collect();
            let held = match &held {
                Held::Clamps(_) => {
                    let wind = |s: &crate::Structure| wind_on_strings(&c, along, s);
                    Held::Clamps(clamp_holds(line, jumper, shapes, context, bundle, &wind)?)
                }
                other => other.clone(),
            };
            Ok(RodCase {
                stiff: hinged(rod_ends(line, jumper, shapes, cable, load)),
                load,
                held,
                objects,
            })
        };
        let full = case.wind_pressure.si();
        // The case's pressures from the jumper's (its local wind factor).
        let factor = line.jumper_wind_factor(jumper);
        let of_case = |p: f64| if factor > 0.0 { p / factor } else { p };
        let top = context
            .path
            .falling_from
            .map(|t| t * factor)
            .filter(|t| *t > full + 1e-9);
        let known = cut.as_ref().and_then(|c| c.rod.as_ref());
        // Without wind: where it rests ([`Stiff::lowest`]), the wind's path
        // starting there.
        let rest = std::cell::OnceCell::new();
        let rested = |r: Result<Rest, String>| r.map(|r| rest.get_or_init(|| r).shape.clone());
        let at = |pressure: f64, from: Option<&RodShape>| {
            // The case itself as it is, another pressure made up.
            let other = (pressure != full).then(|| rod_at(pressure)).transpose()?;
            let (stiff, load, held, objects) =
                other.as_ref().map_or((stiff, load, &held, &objects), |r| {
                    (&r.stiff, r.load, &r.held, &r.objects)
                });
            if pressure == 0.0 && from.is_none() {
                return rested(stiff.lowest_unless(known, a, b, l0, load, held, ea, objects));
            }
            stiff.solve(a, b, l0, load, held, ea, objects, from)
        };
        let start = context.start.as_ref().map(|q| {
            let points: Vec<Vector3<f64>> = q.iter().map(|x| v(*x)).collect();
            RodShape {
                directions: points
                    .windows(2)
                    .map(|w| (w[1] - w[0]).try_normalize(1e-12).unwrap_or(w[1] - w[0]))
                    .collect(),
                points,
                max_tension: 0.0,
                end_forces: [Vector3::zeros(); 2],
                end_moments: [Vector3::zeros(); 2],
                holds: Vec::new(),
                active: Vec::new(),
                energy: 0.0,
            }
        });
        let (shape, snap, falling, jumps) = match top {
            // From a given shape (2026-11-17): the case's pressure alone.
            _ if start.is_some() => {
                let shape = stiff
                    .solve(a, b, l0, load, &held, ea, &objects, start.as_ref())
                    .map_err(invalid)?;
                (shape, None, Falling::NotSolved, Vec::new())
            }
            // Also as the wind falls from the case's own pressure
            // (2026-11-17).
            Some(top) => {
                let paths = rise_and_fall(full, top, at).map_err(invalid)?;
                let falling = match paths.falling {
                    None => Falling::Same,
                    Some(Ok(f)) => Falling::Other(f.points.iter().map(|q| p(*q)).collect()),
                    Some(Err(e)) => Falling::Failed(e),
                };
                (paths.shape, paths.snap, falling, paths.jumps)
            }
            None if full > 0.0 => {
                let (shape, snap) = rise(full, at).map_err(invalid)?;
                (shape, snap, Falling::NotSolved, Vec::new())
            }
            None => {
                let shape = at(0.0, None).map_err(invalid)?;
                (shape, None, Falling::NotSolved, Vec::new())
            }
        };
        // Still air: a second stable shape? (2026-11-17.)
        let rest = rest.get();
        let other_still = (full == 0.0 && context.path.still_shapes)
            .then(|| {
                let other = rest?.other.as_ref()?;
                Some(other.points.iter().map(|q| p(*q)).collect())
            })
            .flatten();
        let still_apart = rest.and_then(|r| {
            let other = r.other.as_ref()?;
            Some(largest_move(&r.shape.points, &other.points))
        });
        let notes = jumper
            .sag
            .and_then(|sag| piece_change_note(sag, reference))
            .into_iter()
            .chain(
                jumper
                    .sag
                    .filter(|_| cut.as_ref().is_some_and(|c| c.turns_over))
                    .map(|sag| {
                        turned_over_note(sag, reference, sag_below_chord(&shape.points, a, b))
                    }),
            )
            .chain(rest.and_then(|r| r.note(a, b)))
            .collect();
        let low = *shape
            .points
            .iter()
            .min_by(|x, y| x.z.total_cmp(&y.z))
            .expect("points");
        return Ok(JumperShape {
            jumper: jumper.id.clone(),
            sag: sag_below_chord(&shape.points, a, b),
            points: shape.points.iter().map(|q| p(*q)).collect(),
            unstressed_length: l0,
            low_point: p(low),
            max_tension: shape.max_tension,
            end_forces: shape.end_forces.map(|f| p(f * f64::from(bundle))),
            end_moments: shape.end_moments.map(|m| p(m * f64::from(bundle))),
            supports: support_shapes(line, jumper, shapes, &shape, bundle),
            point_positions: point_positions(jumper, &shape.points, l0),
            taut,
            strength_use: shape.max_tension / rts,
            surface_radius: case.iced_diameter(cable.diameter).si() / 2.0,
            polyline_error: 0.0,
            pivots: Vec::new(),
            snap: snap.map(of_case),
            falling,
            jumps: jumps.into_iter().map(of_case).collect(),
            other_still,
            still_apart,
            notes,
        });
    }
    let (points, max_tension, supports, end_forces, off) = match &support {
        None => {
            // Its ice and wind per stretched metre: a fixed point on its
            // stretch (as the sections' elements, [`Model::solve`]).
            let mut props = props;
            let mut k = 1.0;
            let mut settled = None;
            for _ in 0..ohl_wirefe::model::STRETCH_PASSES {
                props.load = own + stretched * k;
                let state = props
                    .solve(d, None, &default_element_budget())
                    .map_err(|e| invalid(e.to_string()))?;
                // Nothing per stretched metre: one solve.
                if stretched == Vector3::zeros() {
                    settled = Some(state);
                    break;
                }
                let next = props.stretched_length(&state) / l0;
                let change = (next - k).abs();
                k = next;
                if change <= ohl_wirefe::model::STRETCH_TOLERANCE {
                    settled = Some(state);
                    break;
                }
            }
            let state = settled.ok_or_else(|| {
                invalid("its ice and wind per stretched metre did not settle".into())
            })?;
            let points: Vec<Vector3<f64>> = props
                .shape(d, &state, 64)
                .into_iter()
                .map(|q| a + q)
                .collect();
            // Its pull on its clamps, exact (2026-11-15: before, its
            // tension along the first and last of 64 pieces — off by up to
            // half a piece's turn, ~0.5° on a slack jumper).
            let ends = [
                state.force_i * f64::from(bundle),
                state.force_j * f64::from(bundle),
            ];
            let off = crate::solve::polyline_error(&points, state.horizontal / props.load.norm());
            (
                points,
                state.tension_i.max(state.tension_j),
                Vec::new(),
                ends,
                off,
            )
        }
        Some(s) => {
            let top = v(s.point);
            let mut model = Model::default();
            model.nodes.push(Node::fixed(a));
            model.nodes.push(Node::fixed(b));
            model.nodes.push(Node::fixed(top));
            // Start the clamp below the string top.
            model
                .nodes
                .push(Node::free(top - Vector3::new(0.0, 0.0, s.length)));
            for (i, j, length) in [(0, 3, l0 * s.fraction), (3, 1, l0 * (1.0 - s.fraction))] {
                model.cables.push(CableElement {
                    i,
                    j,
                    properties: CableProperties {
                        unstressed_length: length,
                        load: own,
                        ..props
                    },
                    stretched_load: stretched,
                });
            }
            model.trusses.push(TrussElement {
                i: 2,
                j: 3,
                unstressed_length: s.length,
                axial_stiffness: line.defaults.insulator_stiffness,
                tension_only: true,
                // One subconductor of the bundle: its share of the weight.
                weight: s.weight / f64::from(bundle),
            });
            let solution = model
                .solve(&default_fe_budget())
                .map_err(|e| invalid(e.to_string()))?;
            let pos = &solution.positions;
            let mut points: Vec<Vector3<f64>> = Vec::new();
            let mut max_tension: f64 = 0.0;
            let mut at_clamp = 0;
            let mut off: f64 = 0.0;
            for (e, element) in model.cables.iter().enumerate() {
                if e == 1 {
                    at_clamp = points.len() - 1;
                }
                let state = &solution.cables[e];
                max_tension = max_tension.max(state.tension_i).max(state.tension_j);
                let d = pos[element.j] - pos[element.i];
                let skip = usize::from(!points.is_empty());
                let props = solution.cable_properties(&model, e);
                let samples = props.shape(d, state, 64);
                off = off.max(crate::solve::polyline_error(
                    &samples,
                    state.horizontal / props.load.norm(),
                ));
                points.extend(samples.into_iter().skip(skip).map(|q| pos[element.i] + q));
            }
            // The jumper's direction through the clamp: between its
            // neighbouring points.
            let through = points[(at_clamp + 1).min(points.len() - 1)] - points[at_clamp - 1];
            // Exact, as above.
            let ends = [
                solution.cables[0].force_i * f64::from(bundle),
                solution.cables[1].force_j * f64::from(bundle),
            ];
            (
                points,
                max_tension,
                vec![JumperSupportShape {
                    structure: String::new(),
                    wire: String::new(),
                    clamp: p(pos[3]),
                    direction: p(through.normalize()),
                    strings: vec![JumperStringShape {
                        label: String::new(),
                        top: s.point,
                        // For the whole bundle.
                        force: solution.truss_forces[0] * f64::from(bundle),
                        on_post: None,
                        on_post_moment: [0.0; 3],
                        limits: Default::default(),
                        swing: crate::swing(0.0, s.point, p(pos[3])),
                    }],
                }],
                ends,
                off,
            )
        }
    };
    let low = *points
        .iter()
        .min_by(|x, y| x.z.total_cmp(&y.z))
        .expect("points");
    Ok(JumperShape {
        jumper: jumper.id.clone(),
        sag: sag_below_chord(&points, a, b),
        point_positions: point_positions(jumper, &points, l0),
        points: points.iter().map(|q| p(*q)).collect(),
        unstressed_length: l0,
        low_point: p(low),
        max_tension,
        end_forces: end_forces.map(p),
        end_moments: [[0.0; 3]; 2],
        supports,
        taut,
        strength_use: max_tension / rts,
        surface_radius: case.iced_diameter(cable.diameter).si() / 2.0,
        polyline_error: off,
        pivots: Vec::new(),
        snap: None,
        falling: Falling::NotSolved,
        jumps: Vec::new(),
        other_still: None,
        still_apart: None,
        notes: Vec::new(),
    })
}

/// Solves every jumper of the line between the solved sections `shapes`.
///
/// A jumper given by its sag is cut once, in its design case (still air at
/// its temperature, the sections at its ends solved there), and keeps that
/// length in every case: its sag then varies with the weather like a
/// cable's. The cut is kept between solves until the jumper, the sections
/// at its ends, their structures or cables change.
pub fn solve_jumpers(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
) -> Vec<Result<JumperShape, LineError>> {
    crate::lookups::indexed(line, Some(library), || {
        let loads = end_loads_of(line, case, library);
        solve_jumpers_with(line, library, case, shapes, &loads)
    })
}

/// [`solve_jumpers`] with the loads `loads` of the jumpers hanging on
/// other jumpers' points (taps; the rest unused): level by level, those
/// hanging on a jumper after it (where its points are), each level over
/// the cores.
pub fn solve_jumpers_with(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    loads: &crate::solve::JumperLoadMap,
) -> Vec<Result<JumperShape, LineError>> {
    solve_jumpers_memo(
        line,
        library,
        case,
        shapes,
        loads,
        None,
        WindPath::default(),
    )
}

/// [`solve_jumpers`], each stiff jumper also looked at along `path`
/// (2026-11-17, the clearance runs): its shape as the wind falls again
/// from the case's own pressure ([`JumperShape::falling`]), its other
/// shape in still air ([`JumperShape::other_still`]). With the default
/// path: [`solve_jumpers`] itself.
pub fn solve_jumpers_on(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    path: WindPath,
) -> Vec<Result<JumperShape, LineError>> {
    crate::lookups::indexed(line, Some(library), || {
        let loads = end_loads_of(line, case, library);
        solve_jumpers_memo(line, library, case, shapes, &loads, None, path)
    })
}

/// [`solve_jumpers_with`], each jumper's solution kept in `memo` (when
/// given) and taken from it while nothing it depends on changed.
pub(crate) fn solve_jumpers_memo(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    loads: &crate::solve::JumperLoadMap,
    memo: Option<&crate::incremental::JumperMemo>,
    path: WindPath,
) -> Vec<Result<JumperShape, LineError>> {
    crate::lookups::indexed(line, Some(library), || {
        crate::lookups::shapes_indexed(shapes, || {
            solve_jumpers_indexed(line, library, case, shapes, loads, memo, path)
        })
    })
}

/// [`solve_jumpers_memo`] with the line's lookups open ([`crate::lookups`]).
fn solve_jumpers_indexed(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    loads: &crate::solve::JumperLoadMap,
    memo: Option<&crate::incremental::JumperMemo>,
    path: WindPath,
) -> Vec<Result<JumperShape, LineError>> {
    let global = memo.map(|_| {
        (
            crate::incremental::JumperMemo::global(line, case),
            crate::incremental::Lookup::of(line, library, shapes),
        )
    });
    let levels = line
        .jumper_order()
        .unwrap_or_else(|_| vec![(0..line.jumpers.len()).collect()]);
    let mut out: Vec<Option<Result<JumperShape, LineError>>> = vec![None; line.jumpers.len()];
    let mut points: BTreeMap<(String, String), Point> = Default::default();
    let context_of = |jumper: &Jumper, points: &std::collections::BTreeMap<_, _>| TapContext {
        points: points.clone(),
        loads: jumper
            .points
            .iter()
            .filter_map(|p| {
                loads
                    .get(&crate::solve::LoadAt::Jumper(
                        jumper.id.clone(),
                        p.label.clone(),
                    ))
                    .map(|f| (p.label.clone(), *f))
            })
            .collect(),
        moved: Vec::new(),
        tops: Vec::new(),
        path,
        start: None,
    };
    let (pivots, unpivoted) = crate::post::jumper_pivots(line);
    // The posts that give way with jumpers on them (2026-12-28).
    let mut springs = on_springs::groups(line);
    let mut done: Vec<usize> = Vec::new();
    for level in levels {
        let jumpers: Vec<&Jumper> = level.iter().map(|&k| &line.jumpers[k]).collect();
        let solved = in_parallel(&jumpers, |jumper| {
            let context = context_of(jumper, &points);
            match (memo, &global) {
                (Some(m), Some((g, look))) => {
                    m.solve(line, library, case, shapes, jumper, &context, g, look)
                }
                _ => solve_one_jumper_in(line, library, case, shapes, jumper, &context),
            }
        });
        for (&k, r) in level.iter().zip(solved) {
            out[k] = Some(r);
        }
        // The pivoting posts whose jumpers are all solved by now: solved
        // together with them (2026-11-15).
        let ready: Vec<&crate::post::JumperPivot> = pivots
            .iter()
            .filter(|p| {
                let at: Vec<usize> = ends_at(line, &p.point).map(|(k, _)| k).collect();
                at.iter().all(|k| out[*k].is_some()) && at.iter().any(|k| level.contains(k))
            })
            .collect();
        if !ready.is_empty() {
            let solve = |k: usize, moved: Vec<MovedEnd>| {
                let jumper = &line.jumpers[k];
                let mut context = context_of(jumper, &points);
                context.moved = moved;
                solve_one_jumper_in(line, library, case, shapes, jumper, &context)
            };
            couple_pivots(line, case, &ready, &mut out, solve);
        }
        // The posts that give way whose jumpers are all solved by now, in
        // one balance with them.
        done.extend(&level);
        let (ready, later): (Vec<_>, Vec<_>) = std::mem::take(&mut springs)
            .into_iter()
            .partition(|g| g.iter().flat_map(|t| &t.jumpers).all(|k| out[*k].is_some()));
        springs = later;
        for tops in &ready {
            let solve =
                |k: usize, points: &BTreeMap<(String, String), Point>, moved: &[MovedTop]| {
                    let mut context = context_of(&line.jumpers[k], points);
                    context.tops = moved.to_vec();
                    solve_one_jumper_in(line, library, case, shapes, &line.jumpers[k], &context)
                };
            on_springs::couple(line, tops, &done, &mut points, &mut out, solve);
        }
        for &k in &level {
            if let Some(Ok(s)) = &out[k] {
                for (label, q) in &s.point_positions {
                    points.insert((line.jumpers[k].id.clone(), label.clone()), *q);
                }
            }
        }
    }
    // A hinged post that cannot be solved with its jumpers: said on them.
    for (structure, post, why) in &unpivoted {
        for (k, j) in line.jumpers.iter().enumerate() {
            if j.points().any(|p| p.structure == *structure) && j.supports().is_empty() {
                let at_post = line.structure(structure).is_some_and(|s| {
                    j.points().any(|p| {
                        s.wire_at_set(p.set).is_some_and(|w| {
                            s.component(&w.label)
                                .strings
                                .iter()
                                .any(|&i| s.strings[i].label == *post)
                        })
                    })
                });
                if at_post && matches!(out[k], Some(Ok(_))) {
                    out[k] = Some(Err(LineError::Invalid(format!(
                        "jumper {}: the pivoting post {post} at {structure} is not solved with \
                         it: {why}",
                        j.id
                    ))));
                }
            }
        }
    }
    out.into_iter()
        .map(|r| r.unwrap_or_else(|| Err(LineError::Invalid("not solved".into()))))
        .collect()
}

/// The jumpers' ends at `point`: (jumper index, end 0 `from` or 1 `to`).
fn ends_at<'a>(
    line: &'a Line,
    point: &'a SectionPoint,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    line.jumpers.iter().enumerate().flat_map(move |(k, j)| {
        [&j.from, &j.to]
            .into_iter()
            .enumerate()
            .filter(move |(_, e)| e.point() == Some(point))
            .map(move |(e, _)| (k, e))
    })
}

/// Passes at most over the pivoting posts solved together with their
/// jumpers, each settled with the others where the last pass left them
/// ([`couple_pivots`]).
const PIVOT_PASSES: usize = 20;

/// Solves the pivoting posts `pivots` together with the jumpers ending at
/// them (decided 2026-11-15: "Should the jumper be solved together with the
/// post? — yes"): each post's top on its circle and its jumpers' shapes in
/// one equilibrium — the post turned ([`crate::post::settle_turn`]) until
/// the moment about its axis of its jumpers' pull and moment (each solved
/// again with its end on the turned clamp, the clamp's direction turned
/// too: `solve` with the moved ends), half its members' weight and wind and
/// its counterweights is held by its hinge (nothing without friction).
/// Posts sharing a jumper are settled in turn, each with the others where
/// they are, pass after pass until no turn changes by more than 10⁻⁹ rad.
/// The jumpers' results in `out` are replaced by those solved with the
/// posts settled ([`JumperShape::pivots`]), or by why there is none: a
/// rigid jumper there (a member, a brace of the post: not modelled), no
/// balance (the load turns the post without end, or pushes it back over
/// its hinge: free to pivot, nothing made up).
///
/// Expected cost: per post 10–30 solves of its jumpers (~1 ms each), one
/// pass without shared jumpers. Exit clauses: [`PIVOT_PASSES`] passes,
/// [`crate::post::SETTLE_EVALUATIONS`] per settling.
fn couple_pivots(
    line: &Line,
    case: &WeatherCase,
    pivots: &[&crate::post::JumperPivot],
    out: &mut [Option<Result<JumperShape, LineError>>],
    solve: impl Fn(usize, Vec<MovedEnd>) -> Result<JumperShape, LineError>,
) {
    let fail = |out: &mut [Option<Result<JumperShape, LineError>>],
                p: &crate::post::JumperPivot,
                why: &str| {
        for (k, _) in ends_at(line, &p.point) {
            if matches!(out[k], Some(Ok(_))) {
                out[k] = Some(Err(LineError::Invalid(format!(
                    "jumper {}: the hinged post {} at {} (solved with its jumpers): {why} — free \
                     to pivot; its loads not computed",
                    line.jumpers[k].id, p.post, p.structure
                ))));
            }
        }
    };
    // A post whose jumper did not solve as given, or holds a rigid one, is
    // not settled; the others are.
    let mut live: Vec<&crate::post::JumperPivot> = Vec::new();
    for &p in pivots {
        let ends: Vec<(usize, usize)> = ends_at(line, &p.point).collect();
        if let Some((k, _)) = ends.iter().find(|(k, _)| line.jumpers[*k].rigid) {
            fail(
                out,
                p,
                &format!(
                    "jumper {} is rigid: a rigid jumper holds the post as a brace would, its \
                     force along it not modelled",
                    line.jumpers[*k].id
                ),
            );
            continue;
        }
        if let Some((k, _)) = ends.iter().find(|(k, _)| !matches!(out[*k], Some(Ok(_)))) {
            fail(
                out,
                p,
                &format!("jumper {} is not solved", line.jumpers[*k].id),
            );
            continue;
        }
        live.push(p);
    }
    if live.is_empty() {
        return;
    }
    // The wind on its members (N per m² of wind area).
    let wind = |p: &crate::post::JumperPivot| -> Point {
        line.structure(&p.structure)
            .map_or([0.0; 3], |s| crate::post::wind_on_members(line, s, case))
    };
    let moved_for = |k: usize, turns: &[f64]| -> Vec<MovedEnd> {
        live.iter()
            .zip(turns)
            .filter(|(p, _)| ends_at(line, &p.point).any(|(j, _)| j == k))
            .map(|(p, &turn)| MovedEnd {
                point: p.point.clone(),
                at: p.clamp_at(turn),
                axis: p.axis(),
                turn,
            })
            .collect()
    };
    let mut turns = vec![0.0; live.len()];
    let mut held = vec![(0.0, true); live.len()];
    let mut settled = false;
    for _ in 0..PIVOT_PASSES {
        let mut change: f64 = 0.0;
        for i in 0..live.len() {
            let p = live[i];
            let w = wind(p);
            let ends: Vec<(usize, usize)> = ends_at(line, &p.point).collect();
            let drive = |turn: f64| -> Result<(f64, f64), String> {
                let mut t = turns.clone();
                t[i] = turn;
                let (mut force, mut moment) = ([0.0; 3], [0.0; 3]);
                for &(k, e) in &ends {
                    let s = solve(k, moved_for(k, &t)).map_err(|x| x.to_string())?;
                    for c in 0..3 {
                        force[c] += s.end_forces[e][c];
                        moment[c] += s.end_moments[e][c];
                    }
                }
                Ok(p.drive(turn, force, moment, w))
            };
            match crate::post::settle_turn(p.friction, drive) {
                Ok((turn, moment, stuck)) => {
                    change = change.max((turn - turns[i]).abs());
                    turns[i] = turn;
                    held[i] = (moment, stuck);
                }
                Err(e) => {
                    fail(out, p, &e);
                    return;
                }
            }
        }
        if change < 1e-9 || live.len() == 1 {
            settled = true;
            break;
        }
    }
    if !settled {
        for p in &live {
            fail(
                out,
                p,
                &format!(
                    "the posts sharing jumpers did not settle together in {PIVOT_PASSES} passes"
                ),
            );
        }
        return;
    }
    // Their jumpers solved with every post where it settled.
    let mut done: Vec<usize> = Vec::new();
    for p in &live {
        for (k, _) in ends_at(line, &p.point) {
            if done.contains(&k) {
                continue;
            }
            done.push(k);
            out[k] = Some(solve(k, moved_for(k, &turns)).map(|mut s| {
                s.pivots = live
                    .iter()
                    .zip(&turns)
                    .zip(&held)
                    .filter(|((q, _), _)| ends_at(line, &q.point).any(|(j, _)| j == k))
                    .map(|((q, &turn), &(moment, stuck))| crate::post::PivotTurn {
                        structure: q.structure.clone(),
                        set: q.point.set,
                        wire: q.wire.clone(),
                        post: q.post.clone(),
                        turn_deg: turn.to_degrees(),
                        clamp: q.clamp_at(turn),
                        axis: q.axis(),
                        radius: q.radius(),
                        hinge_moment: moment,
                        stuck,
                    })
                    .collect();
                s
            }));
        }
    }
}

thread_local! {
    /// The threads [`in_parallel`] may use on this thread (none: the
    /// cores): see [`with_threads`].
    static THREADS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with the parallel parts of a line solve (its sections and jumpers
/// solved side by side) using at most `n` threads on this thread: for callers that
/// already solve several lines side by side (the wind states of a
/// clearance check), so that the threads are not multiplied
/// (2026-10-26). Only the speed changes.
pub fn with_threads<R>(n: usize, f: impl FnOnce() -> R) -> R {
    let before = THREADS.with(|t| t.replace(Some(n.max(1))));
    let r = f();
    THREADS.with(|t| t.set(before));
    r
}

/// `f` of every item, on several threads when there are many (they are
/// independent of each other), the results in the items' order. Fewer
/// than 16 items: on this thread. Each thread takes the next item when
/// done (2026-10-26: sections of very different lengths left threads
/// idle in fixed shares); within a thread, nested calls run on it.
pub(crate) fn in_parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = THREADS
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    on_threads(items, f, cores.min(items.len() / 8).max(1))
}

/// [`in_parallel`] for few items that each take long (a level-4 pass's
/// structure solves, 2026-11-16): a thread per item up to the cores (or
/// the threads [`with_threads`] allows).
pub(crate) fn in_parallel_each<T: Sync, R: Send>(
    items: &[T],
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let cores = THREADS
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    on_threads(items, f, cores.min(items.len()).max(1))
}

/// `f` of every item on `threads` threads, each taking the next item when
/// done; the results in the items' order.
fn on_threads<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync, threads: usize) -> Vec<R> {
    if threads == 1 {
        return items.iter().map(&f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: std::sync::Mutex<Vec<(usize, R)>> =
        std::sync::Mutex::new(Vec::with_capacity(items.len()));
    // The caller's lookups, taken by each thread (crate::lookups).
    let looks = crate::lookups::open();
    let (next, done_ref, f) = (&next, &done, &f);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let looks = looks.clone();
            scope.spawn(move || {
                crate::lookups::within(looks, || {
                    with_threads(1, || {
                        loop {
                            let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(item) = items.get(k) else {
                                return;
                            };
                            let r = f(item);
                            done_ref.lock().expect("not poisoned").push((k, r));
                        }
                    });
                });
            });
        }
    });
    let mut done = done.into_inner().expect("not poisoned");
    done.sort_by_key(|(k, _)| *k);
    done.into_iter().map(|(_, r)| r).collect()
}

/// Solves a stiff jumper of the line between the solved sections `shapes`
/// at the case's pressure alone, from the points `start` — its shape
/// solved at another pressure (2026-11-17: whether its shape at one
/// pressure leads to the one solved at the next, a swap between them
/// otherwise; `ohl_clearance::jumper_swaps`). Not a stiff rod: solved as
/// always. Jumpers on taps on other jumpers: their taps not known here (an
/// error). `there`: it solved in this case before; the tops of posts that
/// give way are taken where they were (none: as given).
pub fn solve_jumper_from(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    jumper: &Jumper,
    start: Vec<Point>,
    there: Option<&JumperShape>,
) -> Result<JumperShape, LineError> {
    let context = TapContext {
        start: Some(start),
        tops: there.map_or_else(Vec::new, |s| on_springs::tops_in(line, jumper, s)),
        ..TapContext::default()
    };
    solve_one_jumper_in(line, library, case, shapes, jumper, &context)
}

/// The jumpers sharing posts that give way ([`on_springs`]), by groups.
pub(crate) fn sharing_tops(line: &Line) -> Vec<std::collections::BTreeSet<usize>> {
    on_springs::groups(line)
        .iter()
        .map(|g| g.iter().flat_map(|t| t.jumpers.clone()).collect())
        .collect()
}

/// Solves one jumper of the line between the solved sections `shapes`
/// (see [`solve_jumpers`]); on a post that gives way together with the
/// others there.
pub fn solve_one_jumper(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    jumper: &Jumper,
) -> Result<JumperShape, LineError> {
    let one = |jumper: &Jumper, tops: &[MovedTop]| {
        let context = TapContext {
            tops: tops.to_vec(),
            ..TapContext::default()
        };
        solve_one_jumper_in(line, library, case, shapes, jumper, &context)
    };
    on_springs::alone(line, jumper, &one).unwrap_or_else(|| one(jumper, &[]))
}

/// [`solve_one_jumper`] with what the jumpers solved before it give.
pub fn solve_one_jumper_in(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    jumper: &Jumper,
    context: &TapContext,
) -> Result<JumperShape, LineError> {
    let cable = library.get(&jumper.cable).ok_or_else(|| {
        LineError::Invalid(format!(
            "jumper {}: wire type \"{}\" not in the libraries",
            jumper.id, jumper.cable
        ))
    })?;
    let solved = if jumper.length.is_none() && (jumper.sag.is_some() || jumper.tension.is_some()) {
        let cut = cut_once(line, library, jumper, cable)?;
        let mut jumper = jumper.clone();
        jumper.length = Some(cut.length);
        solve_jumper_cut(line, &jumper, shapes, cable, case, context, Some(cut))
    } else {
        solve_jumper_in(line, jumper, shapes, cable, case, context)
    };
    // Its falling wind asked of a jumper with one shape (a cable, taut,
    // rigid, a riser): the shape it rose to (2026-11-17).
    solved.map(|mut s| {
        if context.path.falling_from.is_some() && s.falling == Falling::NotSolved {
            s.falling = Falling::Same;
        }
        s
    })
}

/// [`solve_one_jumper`] with nothing kept: the cut made afresh from its end
/// sections solved alone, the case solved without the cut's last solve.
/// The same result bit for bit, as slowly as before 2026-12-16: what the
/// tests compare the solves with.
#[doc(hidden)]
pub fn solve_one_jumper_afresh(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    jumper: &Jumper,
) -> Result<JumperShape, LineError> {
    let Some(cable) = library.get(&jumper.cable) else {
        return solve_one_jumper(line, library, case, shapes, jumper);
    };
    let mut given = jumper.clone();
    let mut cut = None;
    if jumper.length.is_none() && (jumper.sag.is_some() || jumper.tension.is_some()) {
        let design = design_case(jumper);
        let ends: Vec<&SectionPoint> = jumper.points().collect();
        let sections: Vec<SectionShape> = line
            .sections_at_points(&ends)
            .into_iter()
            .map(|s| crate::solve::solve_one(line, s, library, &design))
            .collect::<Result<_, _>>()?;
        let made = cut_length(line, jumper, &sections, cable)?;
        given.length = Some(made.length);
        cut = Some(Cut { rod: None, ..made });
    }
    let context = TapContext::default();
    solve_jumper_cut(line, &given, shapes, cable, case, &context, cut)
}

/// Forgets the jumpers' cut lengths and still-air sag lengths kept
/// between solves ([`crate::solve::forget_solves`]: a solve from scratch).
pub(crate) fn forget_lengths() {
    cuts::forget();
    if let Some(kept) = SAG_LENGTHS.get()
        && let Ok(mut m) = kept.lock()
    {
        m.clear();
    }
}

/// Which jumpers' estimated loads ([`end_loads`]) may reach a section's
/// clamps and span points: the jumpers by their ends (a section's wire
/// point, a tap on a section's span, a tap on another jumper) and by the
/// structures of their helping strings, and each jumper's place in
/// [`end_loads`]' order. Made once per solve ([`crate::lookups`]); the
/// cut lengths' key ([`design_key`], C3's question 21).
#[derive(Debug, Default)]
pub(crate) struct JumperReach {
    /// The jumpers with an end at each wire point.
    at_point: std::collections::HashMap<SectionPoint, Vec<usize>>,
    /// The jumpers with an end on a span point of each section (by id).
    on_span: std::collections::HashMap<String, Vec<usize>>,
    /// The jumpers with helping strings on each structure (by id).
    held_at: std::collections::HashMap<String, Vec<usize>>,
    /// The jumpers with an end on a point of each jumper (by id).
    hanging_on: std::collections::HashMap<String, Vec<usize>>,
    /// Each jumper's place in [`end_loads_order`].
    rank: Vec<usize>,
}

impl JumperReach {
    /// The line's.
    ///
    /// Expected cost: linear in the jumpers (and their order, as
    /// [`Line::jumper_order`]).
    pub(crate) fn of(line: &Line) -> Self {
        let mut reach = Self::default();
        let add = |list: &mut Vec<usize>, k: usize| {
            if list.last() != Some(&k) {
                list.push(k);
            }
        };
        for (k, j) in line.jumpers.iter().enumerate() {
            for end in [&j.from, &j.to] {
                match end {
                    crate::JumperEnd::Wire(p) => {
                        add(reach.at_point.entry(p.clone()).or_default(), k)
                    }
                    crate::JumperEnd::Tap {
                        tap: crate::Tap::Span(r),
                    } => add(reach.on_span.entry(r.section.clone()).or_default(), k),
                    crate::JumperEnd::Tap {
                        tap: crate::Tap::Jumper { jumper, .. },
                    } => add(reach.hanging_on.entry(jumper.clone()).or_default(), k),
                }
            }
            for c in j.supports() {
                add(
                    reach
                        .held_at
                        .entry(c.structure_id(j).to_owned())
                        .or_default(),
                    k,
                );
            }
        }
        reach.rank = vec![0; line.jumpers.len()];
        for (place, k) in end_loads_order(line).into_iter().enumerate() {
            reach.rank[k] = place;
        }
        reach
    }

    /// The jumpers whose estimated loads may reach the clamps and span
    /// points of `sections`, in [`end_loads`]' order: those with an end
    /// on them or helping strings on their structures, and every jumper
    /// hanging on one of those (their loads go on to its ends). More than
    /// reach them at times (a helping string on another wire of the
    /// structure), never fewer.
    fn reaching(&self, line: &Line, sections: &[&crate::Section]) -> Vec<usize> {
        let mut found: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
        let mut next: Vec<usize> = Vec::new();
        let mut take = |ks: Option<&Vec<usize>>, next: &mut Vec<usize>| {
            for &k in ks.into_iter().flatten() {
                if found.insert(k) {
                    next.push(k);
                }
            }
        };
        for s in sections {
            take(self.on_span.get(&s.id), &mut next);
            for p in &s.points {
                take(self.at_point.get(p), &mut next);
                take(self.held_at.get(&p.structure), &mut next);
            }
        }
        while let Some(k) = next.pop() {
            take(self.hanging_on.get(&line.jumpers[k].id), &mut next);
        }
        let mut out: Vec<usize> = found.into_iter().collect();
        out.sort_by_key(|&k| self.rank[k]);
        out
    }
}

/// The jumpers' estimated loads ([`end_loads`]) on the clamps and span
/// points of `sections` in still-air case `case`, as each section's solve
/// takes them ([`crate::jumper::end_loads_on`]: the jumpers of its own
/// wire type, the wire's data as its solve has them), worked out from the
/// jumpers that reach them alone ([`JumperReach`]), in the same order:
/// the same sums — without the line's direction, which in still air adds
/// a wind of nought (only the sign of a zero may differ).
///
/// Expected cost: the jumpers reaching them (a few); without a solve's
/// lookups open, the line's jumpers gone through once more.
fn loads_reaching(
    line: &Line,
    library: &ohl_cables::Library,
    sections: &[&crate::Section],
    case: &WeatherCase,
) -> Vec<(crate::solve::LoadAt, [f64; 3])> {
    use crate::solve::LoadAt;
    let order = crate::lookups::with(line, |l| l.jumper_reach(line).reaching(line, sections))
        .unwrap_or_else(|| JumperReach::of(line).reaching(line, sections));
    let mut out = Vec::new();
    for s in sections {
        let Some(own) = library.get(&s.cable) else {
            continue;
        };
        let own = line.bimetallic.apply(own);
        let id = s.cable.as_str();
        let loads = end_loads_over(
            line,
            case,
            |x| (x == id).then_some(&*own),
            &order,
            None,
            None,
        );
        out.extend(loads.into_iter().filter(|(at, _)| match at {
            LoadAt::Clamp(p) => s.points.contains(p),
            LoadAt::Span(r) => r.section == s.id,
            LoadAt::Jumper(..) => false,
        }));
    }
    out
}

/// Everything a jumper's cut depends on:
///
/// - the jumper, its wire, and the structures it ends on or hangs from
///   (without their stick drawing, for views only);
/// - the sections at its ends as their solve in its design case reads them
///   ([`crate::solve::StillReads`]): with the other sections' clamps in
///   their assemblies, their places by station as the fractions they are,
///   their holders as a reference state in use moves them — these three
///   since 2026-12-16; before, a cut kept was taken again after only one of
///   them changed, up to millimetres off —, and their wires;
/// - the loads the jumpers hanging on those sections put on them in that
///   case ([`loads_reaching`]: the other jumpers' too, C3's question 21,
///   2026-12-11);
/// - the line's options ([`crate::solve::StillOptions`]: the defaults with
///   the jumpers' stiffness factor and exit angle, the calculation options,
///   the creep-stretch and bimetallic settings and cases).
///
/// (Left out: which side of the line a section runs on, which turns a wind
/// of nought.) Equal keys, equal cuts: what was solved before (in the same
/// process, another line, another test) does not change a cut. Kept as the
/// 128-bit fingerprint of that text (item 14's question 30, 2026-12-11:
/// the text itself takes tens of kilobytes per cut), the same in every run
/// (2026-12-16: lengths are kept between runs, [`know_cuts`]): the first
/// 128 bits of its SHA-256 (since 2026-12-20, [`CUT_METHOD`] 4; FNV-1a
/// before, whose equal fingerprints of different texts can be made on
/// purpose: a project file made so could have put its lengths under
/// another project's keys in the cache all projects share).
fn design_key(line: &Line, library: &ohl_cables::Library, jumper: &Jumper) -> CutKey {
    with_design_key(line, library, jumper, |read| {
        use sha2_hw::Digest as _;
        /// The text written into the hash as it is made.
        struct Into(sha2_hw::Sha256);
        impl std::fmt::Write for Into {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                self.0.update(s.as_bytes());
                Ok(())
            }
        }
        let mut hash = Into(sha2_hw::Sha256::new());
        // Writing into a hash never fails.
        let _ = std::fmt::Write::write_fmt(&mut hash, format_args!("{read:?}\u{1f}"));
        let digest = hash.0.finalize();
        let word =
            |k: usize| u64::from_be_bytes(digest[k..k + 8].try_into().expect("8 bytes of 32"));
        [word(0), word(8)]
    })
}

/// The bytes of a jumper's cut key's text ([`design_key`]): a measure of
/// what keeping the text would take (item 14's question 30).
#[doc(hidden)]
pub fn cut_key_text_bytes(line: &Line, library: &ohl_cables::Library, jumper: &Jumper) -> usize {
    with_design_key(line, library, jumper, |k| format!("{k:?}").len())
}

/// Whether the cut of `jumper` (given by its sag) is kept, for the tests
/// and measurements (item 14's question 30); its last use unchanged.
#[doc(hidden)]
pub fn cut_is_kept(line: &Line, library: &ohl_cables::Library, jumper: &Jumper) -> bool {
    cuts::is_kept(&design_key(line, library, jumper))
}

/// `f` of everything a jumper's cut depends on ([`design_key`]).
fn with_design_key<R>(
    line: &Line,
    library: &ohl_cables::Library,
    jumper: &Jumper,
    f: impl FnOnce(&dyn std::fmt::Debug) -> R,
) -> R {
    let ends: Vec<&SectionPoint> = jumper.points().collect();
    let sections: Vec<&crate::Section> = line.sections_at_points(&ends);
    let supports = jumper.supports();
    let mut ids: Vec<&str> = ends.iter().map(|p| p.structure.as_str()).collect();
    ids.extend(supports.iter().map(|c| c.structure_id(jumper)));
    ids.sort_unstable();
    ids.dedup();
    let structures: Vec<crate::Structure> = line
        .structures_of_ids(&ids)
        .into_iter()
        .map(|s| crate::Structure {
            members: Default::default(),
            ..s.clone()
        })
        .collect();
    let cables: Vec<Option<&Cable>> = std::iter::once(&jumper.cable)
        .chain(sections.iter().map(|s| &s.cable))
        .map(|c| library.get(c))
        .collect();
    let loads = loads_reaching(line, library, &sections, &design_case(jumper));
    let read: Vec<Option<crate::solve::StillReads<'_>>> = sections
        .iter()
        .map(|s| crate::solve::StillReads::of(line, s))
        .collect();
    f(&(
        jumper,
        structures,
        read,
        cables,
        loads,
        crate::solve::StillOptions::of(line, &default_fe_budget()),
    ))
}

/// The cut length of a jumper given by its sag: sagged once in its design
/// case (still air at its temperature, the sections at its ends solved
/// there), then kept until something it depends on changes.
///
/// Expected cost: the key's fingerprint and a lookup when kept; else the
/// end sections' solves, where not kept either ([`design_shapes`]), and
/// ~5–15 rod solves (a few ms). Kept within a limit that follows the line
/// ([`cuts`], item 14's question 30).
fn cut_once(
    line: &Line,
    library: &ohl_cables::Library,
    jumper: &Jumper,
    cable: &Cable,
) -> Result<Cut, LineError> {
    let key = design_key(line, library, jumper);
    if let Some(l) = cuts::recall(&key, line.jumpers.len()) {
        return Ok(Cut {
            length: l.length,
            turns_over: l.turns_over,
            rod: None,
        });
    }
    let design = design_shapes(line, library, jumper)?;
    let cut = cut_length(line, jumper, &design, cable)?;
    let kept = cuts::CutLength {
        length: cut.length,
        turns_over: cut.turns_over,
    };
    cuts::keep(key, kept, line.jumpers.len());
    Ok(cut)
}

/// The sections at a jumper's ends solved in its design case, as its cut
/// reads them (their clamps, their wires next to their ends): each taken
/// from its solve for the jumper before, or the line's own in that case
/// ([`crate::solve::solved_still`]).
fn design_shapes(
    line: &Line,
    library: &ohl_cables::Library,
    jumper: &Jumper,
) -> Result<Vec<SectionShape>, LineError> {
    let case = design_case(jumper);
    let ends: Vec<&SectionPoint> = jumper.points().collect();
    line.sections_at_points(&ends)
        .into_iter()
        .map(|s| crate::solve::solved_still(line, s, library, &case))
        .collect()
}

/// A jumper's design case: still air at its temperature.
fn design_case(jumper: &Jumper) -> WeatherCase {
    WeatherCase::still(
        "jumper design",
        ohl_core::units::Temperature::from_celsius(jumper.temperature),
    )
}

#[cfg(test)]
mod post_clamp_tests;

#[cfg(test)]
mod tests {

    /// A short stiff jumper whose loop has two resting shapes (587-AL3,
    /// 2.29 m between its clamps, the far one held steeply upwards): a sag
    /// between the two has no length, said with both sags; a sag on either
    /// side of the jump has one, and the rod of that length has it.
    #[test]
    fn a_sag_the_stiff_loop_jumps_over_is_said_with_both_sags() {
        let a = Vector3::zeros();
        let b = Vector3::new(-0.458_397_639_9, 2.082_273_391_5, -0.844_049_007_5);
        let stiff = Stiff {
            start: Some(Vector3::new(-0.172_393_632, 0.908_244_010, -0.381_278_447).normalize()),
            end: Some(Vector3::new(-0.317_677_496, 0.329_132_191, 0.889_242_942).normalize()),
            ei: 550.956_061_2,
        };
        let still = CableProperties {
            unstressed_length: 1.0,
            axial_stiffness: 586.9e-6 * 57e9,
            load: Vector3::new(0.0, 0.0, -1.622 * ohl_core::units::STANDARD_GRAVITY),
        };
        let length = |sag: f64| {
            let hinged = length_for_sag(still, a, b, sag, &Budget::new().max_iterations(200))
                .expect("a hinged length");
            stiff_length_for_sag(&stiff, still, a, b, sag, hinged)
        };
        let said = length(2.2).expect_err("between the two shapes");
        assert!(
            said.contains("from a sag of 2.10 m to 2.52 m"),
            "both sags said: {said}"
        );
        for sag in [1.9, 2.7] {
            let l = length(sag).expect("outside the jump").length;
            let shape = stiff
                .solve(
                    a,
                    b,
                    l,
                    still.load,
                    &Held::Free,
                    still.axial_stiffness,
                    &[],
                    None,
                )
                .expect("solves");
            let got = sag_below_chord(&shape.points, a, b);
            assert!((got - sag).abs() < 1e-6, "sag {got} for {sag}");
        }
    }

    /// A free stiff wire of some 1.6 kg/m (made up), clamped along `clamps`:
    /// its rod, and the still air it is cut in.
    fn clamped(clamps: [[f64; 3]; 2]) -> (Stiff, CableProperties) {
        let [start, end] = clamps.map(|d| Some(Vector3::from(d).normalize()));
        let stiff = Stiff {
            start,
            end,
            ei: 550.0,
        };
        let still = CableProperties {
            unstressed_length: 1.0,
            axial_stiffness: 3e7,
            load: Vector3::new(0.0, 0.0, -16.0),
        };
        (stiff, still)
    }

    /// Without wind a jumper rests in its stable shape of lowest energy,
    /// not in the one its hanging wire leads to; that one is the other
    /// shape. The same from either end.
    #[test]
    fn a_jumper_rests_in_its_shape_of_lowest_energy() {
        let (a, b) = (Vector3::zeros(), Vector3::new(3.5, 0.0, 0.4));
        let (start, end) = ([0.557, -0.321, -0.766], [0.985, 0.0, -0.174]);
        let (stiff, still) = clamped([start, end]);
        let hung = stiff
            .solve(a, b, 7.0, still.load, &Held::Free, 3e7, &[], None)
            .expect("hangs");
        let rest = stiff
            .lowest(a, b, 7.0, still.load, &Held::Free, 3e7, &[], None)
            .expect("rests");
        let sag = |s: &RodShape| sag_below_chord(&s.points, a, b);
        assert!((sag(&hung) - 2.272).abs() < 1e-3, "{}", sag(&hung));
        assert!(
            (sag(&rest.shape) - 1.558).abs() < 1e-3,
            "{}",
            sag(&rest.shape)
        );
        let lower = hung.energy - rest.shape.energy;
        assert!((lower - 56.07).abs() < 0.01, "{lower} J lower");
        let other = rest.other.as_ref().expect("two shapes");
        assert!(largest_move(&other.points, &hung.points) < 1e-6);
        let said = rest.note(a, b).expect("said");
        assert!(
            said.contains("the one taken (sag 1.56 m") && said.contains("another (sag 2.27 m"),
            "{said}"
        );
        assert!(said.contains("56.1 J lower"), "{said}");
        // From the other end.
        let (stiff, _) = clamped([end.map(|x| -x), start.map(|x| -x)]);
        let back = stiff
            .lowest(b, a, 7.0, still.load, &Held::Free, 3e7, &[], None)
            .expect("rests");
        let mut points = back.shape.points.clone();
        points.reverse();
        assert!(largest_move(&points, &rest.shape.points) < 1e-5);
    }

    /// Two shapes of the same energy (a symmetric jumper's loop to either
    /// side): always the one farther east, north where they are level there
    /// too, whichever is found first; said.
    #[test]
    fn of_two_level_shapes_always_the_same_is_taken() {
        let (start, end) = ([1.0, 0.0, 0.0], [0.866, 0.0, -0.5]);
        for turned in [0.0, 30.0, 90.0, 135.0, 250.0] {
            let turn = |d: [f64; 3]| {
                nalgebra::Rotation3::from_axis_angle(&Vector3::z_axis(), f64::to_radians(turned))
                    * Vector3::from(d)
            };
            let b = turn([3.2, 0.0, 0.2]);
            let mut taken: Vec<Vector3<f64>> = Vec::new();
            for back in [false, true] {
                let (s, e) = (turn(start), turn(end));
                let (a, b, clamps) = if back {
                    (b, Vector3::zeros(), [-e, -s])
                } else {
                    (Vector3::zeros(), b, [s, e])
                };
                let (stiff, still) = clamped(clamps.map(Into::into));
                let rest = stiff
                    .lowest(a, b, 5.2, still.load, &Held::Free, 3e7, &[], None)
                    .expect("rests");
                let other = rest.other.as_ref().expect("two shapes");
                assert!((other.energy - rest.shape.energy).abs() < 1e-4);
                assert!(farther_on(&rest.shape, other) && !farther_on(other, &rest.shape));
                let said = rest.note(a, b).expect("said");
                assert!(said.contains("Their energies are level"), "{said}");
                let points = &rest.shape.points;
                taken.push(points.iter().sum::<Vector3<f64>>() / points.len() as f64);
            }
            assert!((taken[0] - taken[1]).norm() < 1e-4, "{turned}°: {taken:?}");
            let off = taken[0] - b * 0.5;
            assert!(
                off.x > 0.1 || (off.x > -1e-3 && off.y > 0.1),
                "{turned}°: {off}"
            );
        }
    }

    /// A jumper given by the sag of a shape that is not its lowest: cut for
    /// that sag as asked, and the cut says that the wire turns over; its
    /// last solve is the one of the lowest shape. A sag below that turns
    /// over nothing.
    #[test]
    fn a_wire_cut_for_a_sag_it_does_not_keep_turns_over() {
        let (a, b) = (Vector3::zeros(), Vector3::new(3.5, 0.0, 0.4));
        let (stiff, still) = clamped([[0.557, -0.321, -0.766], [0.985, 0.0, -0.174]]);
        let cut = |sag: f64| {
            let hinged = length_for_sag(still, a, b, sag, &Budget::new().max_iterations(200))
                .expect("a hinged length");
            stiff_length_for_sag(&stiff, still, a, b, sag, hinged).expect("cut")
        };
        let got = |cut: &Cut| {
            let rod = cut.rod.as_ref().expect("solved");
            sag_below_chord(&rod.rest.shape.points, a, b)
        };
        let turned = cut(2.272);
        assert!(turned.turns_over);
        assert!((turned.length - 7.0).abs() < 0.01, "{}", turned.length);
        assert!((got(&turned) - 1.558).abs() < 0.01, "{}", got(&turned));
        let kept = cut(0.8);
        assert!(!kept.turns_over);
        assert!((got(&kept) - 0.8).abs() < 1e-6, "{}", got(&kept));
    }

    /// The sag's search goes over lengths where the hanging wire does not
    /// solve (a loop about to tip over: the solver creeps along a ridge):
    /// the other starts serve there. Before, such a jumper was refused.
    #[test]
    fn a_sag_beyond_lengths_the_hanging_wire_does_not_solve_is_cut() {
        let (a, b) = (Vector3::zeros(), Vector3::new(-3.4985, 3.6567, 0.0076));
        let stiff = Stiff {
            start: Some(Vector3::new(-0.6879, 0.7127, 0.1373).normalize()),
            end: Some(Vector3::new(-0.6820, 0.7191, -0.1336).normalize()),
            ei: 550.956,
        };
        let still = CableProperties {
            unstressed_length: 1.0,
            axial_stiffness: 3.3e7,
            load: Vector3::new(0.0, 0.0, -15.91),
        };
        // (Solves one day: this test needs another jumper.)
        assert!(
            stiff
                .solve(a, b, 7.2, still.load, &Held::Free, 3.3e7, &[], None)
                .is_err()
        );
        let hinged =
            length_for_sag(still, a, b, 2.2, &Budget::new().max_iterations(200)).expect("hinged");
        let cut = stiff_length_for_sag(&stiff, still, a, b, 2.2, hinged).expect("cut");
        let shape = &cut.rod.as_ref().expect("solved").rest.shape;
        assert!(!cut.turns_over && cut.length > 7.6, "{}", cut.length);
        assert!((sag_below_chord(&shape.points, a, b) - 2.2).abs() < 1e-6);
    }

    /// A jumper whose wire turns over, and one that can rest in two shapes,
    /// say so in their notes, with the sag asked and the one they get; the
    /// first only where the sag is what it is given by.
    #[test]
    fn a_jumper_that_turns_over_says_so() {
        let lib = library();
        let line = crate::tests::example();
        let jumper = &line.jumpers[0];
        let cable = lib.get(&jumper.cable).unwrap();
        let case = design_case(jumper);
        let shapes: Vec<_> = solve_line(&line, &lib, &case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let notes = |sag: Option<f64>, turns_over: bool| {
            let mut given = jumper.clone();
            given.length = Some(10.8);
            given.sag = sag;
            let cut = Cut {
                turns_over,
                ..10.8.into()
            };
            let context = TapContext::default();
            solve_jumper_cut(&line, &given, &shapes, cable, &case, &context, Some(cut))
                .expect("solves")
                .notes
        };
        assert_eq!(notes(Some(9.5), false), Vec::<String>::new());
        assert_eq!(notes(None, true), Vec::<String>::new());
        let said = notes(Some(9.5), true);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].contains("the sag of 9.5 m it is given by")
                && said[0].contains("turns over into another shape")
                && said[0].contains("its sag here is"),
            "{said:?}"
        );
    }

    /// A sag in the gap where the number of pieces changes (every 0.12 m of
    /// wire; a made-up stiff jumper): the nearer of the two lengths there,
    /// within 2 mm, and said; a sag just outside the gap has its own length,
    /// and nothing is said.
    #[test]
    fn a_sag_at_a_change_of_pieces_takes_the_nearer_length() {
        let (a, b) = (Vector3::zeros(), Vector3::new(2.8, 0.3, 0.2));
        let stiff = Stiff {
            start: Some(Vector3::new(0.8, 0.1, -0.6).normalize()),
            end: Some(Vector3::new(0.8, 0.1, 0.6).normalize()),
            ei: 550.0,
        };
        let still = CableProperties {
            unstressed_length: 1.0,
            axial_stiffness: 3.3e7,
            load: Vector3::new(0.0, 0.0, -16.0),
        };
        let sag_of = |l: f64| {
            let s = stiff
                .solve(
                    a,
                    b,
                    l,
                    still.load,
                    &Held::Free,
                    still.axial_stiffness,
                    &[],
                    None,
                )
                .unwrap();
            sag_below_chord(&s.points, a, b)
        };
        let cut = |sag: f64| {
            let hinged =
                length_for_sag(still, a, b, sag, &Budget::new().max_iterations(200)).unwrap();
            stiff_length_for_sag(&stiff, still, a, b, sag, hinged)
                .unwrap()
                .length
        };
        for n in [28, 38] {
            let (below, above) = piece_change(n);
            assert_eq!((Stiff::pieces(below), Stiff::pieces(above)), (n, n + 1));
            assert!(at_piece_change(below) && at_piece_change(above));
            let (low, high) = (sag_of(below), sag_of(above));
            assert!(high - low > 1e-5 && high - low < 4e-3, "{low} {high}");
            for (share, taken) in [(0.2, below), (0.8, above)] {
                let sag = low + share * (high - low);
                let l = cut(sag);
                assert_eq!(l.to_bits(), taken.to_bits(), "{l} for {taken}");
                let said = piece_change_note(sag, l).expect("said");
                assert!(said.contains("no length gives that sag itself"), "{said}");
            }
            for sag in [low - 1e-4, high + 1e-4] {
                let l = cut(sag);
                assert!((sag_of(l) - sag).abs() < 1e-7);
                assert!(piece_change_note(sag, l).is_none());
            }
        }
    }

    /// The rising wind (`rise`) on a made-up jumper whose shape (a
    /// point at x) jumps by 3 m at 123.4 Pa: below it, a shape near the
    /// last; from there on, none near a shape of below (the one it had
    /// stopped existing): the steps halve down to 5 Pa, the jump is found
    /// within one smallest step and said; past it, the steps grow again.
    #[test]
    fn a_rising_wind_finds_where_a_shape_snaps_over() {
        use crate::rod::RodShape;
        let at = |x: f64| RodShape {
            points: vec![Vector3::new(x, 0.0, 0.0), Vector3::new(x, 1.0, 0.0)],
            max_tension: 0.0,
            end_forces: [Vector3::zeros(); 2],
            end_moments: [Vector3::zeros(); 2],
            holds: Vec::new(),
            directions: Vec::new(),
            active: Vec::new(),
            energy: 0.0,
        };
        let calls = std::cell::Cell::new(0);
        let solve = |p: f64, from: Option<&RodShape>| {
            calls.set(calls.get() + 1);
            let jumped = p >= 123.4;
            match from {
                Some(f) if jumped && f.points[0].x < 2.0 => Err("no shape near".to_owned()),
                _ => Ok(at(p / 1000.0 + if jumped { 3.0 } else { 0.0 })),
            }
        };
        let (s, snap) = rise(300.0, solve).unwrap();
        let snap = snap.expect("snapped");
        assert!((123.4..123.4 + RISE_MIN_STEP).contains(&snap), "{snap}");
        assert!((s.points[0].x - 3.3).abs() < 1e-12);
        // Still air, the first step halved (no path to carry on yet), the
        // halving to the smallest step, the cold solve there, then 100 Pa
        // steps on.
        assert!(calls.get() < 30, "{}", calls.get());
        // No jump: none said; the first step halved once (0.08 m off a
        // path not known yet), then on the path.
        calls.set(0);
        let (s, snap) = rise(80.0, solve).unwrap();
        assert_eq!(snap, None);
        assert!((s.points[0].x - 0.08).abs() < 1e-12);
        assert_eq!(calls.get(), 4);
    }
    /// A made-up jumper with two shapes over part of the wind (shape A up
    /// to 123.4 Pa, shape B from 60 Pa up; each a point moving with the
    /// pressure): rising it keeps A up to 123.4 Pa and snaps over to B;
    /// falling it keeps B down to 60 Pa and snaps back to A (2026-11-17,
    /// `rise_and_fall`). Solved at 100 Pa of a 300 Pa case: A rising, B
    /// falling, the jumps on the way said; at 40 Pa: A both ways (the
    /// falling path ends on the shape it rose to); at 200 Pa: B both ways,
    /// and the path above it ran without a jump, so it is not walked back.
    #[test]
    fn a_falling_wind_keeps_the_shape_it_snapped_to() {
        use crate::rod::RodShape;
        let at = |x: f64| RodShape {
            points: vec![Vector3::new(x, 0.0, 0.0), Vector3::new(x, 1.0, 0.0)],
            max_tension: 0.0,
            end_forces: [Vector3::zeros(); 2],
            end_moments: [Vector3::zeros(); 2],
            holds: Vec::new(),
            directions: Vec::new(),
            active: Vec::new(),
            energy: 0.0,
        };
        let a = |p: f64| at(p / 1000.0);
        let b = |p: f64| at(3.0 + p / 1000.0);
        let calls = std::cell::Cell::new(0);
        let solve = |p: f64, from: Option<&RodShape>| {
            calls.set(calls.get() + 1);
            match from {
                Some(f) if f.points[0].x >= 2.0 => {
                    if p >= 60.0 {
                        Ok(b(p))
                    } else {
                        Err("B ends".to_owned())
                    }
                }
                Some(_) if p < 123.4 => Ok(a(p)),
                Some(_) => Err("A ends".to_owned()),
                None if p >= 123.4 => Ok(b(p)),
                None => Ok(a(p)),
            }
        };
        let paths = rise_and_fall(100.0, 300.0, solve).unwrap();
        assert!((paths.shape.points[0].x - 0.1).abs() < 1e-12);
        assert_eq!(paths.snap, None);
        let fallen = paths.falling.expect("another shape").unwrap();
        assert!((fallen.points[0].x - 3.1).abs() < 1e-12);
        // The snap rising on (123.4 Pa within a smallest step).
        assert!(
            paths
                .jumps
                .iter()
                .any(|j| (123.4..123.4 + RISE_MIN_STEP).contains(j)),
            "{:?}",
            paths.jumps
        );
        // At 40 Pa: falling it snaps back to A below 60 Pa.
        let paths = rise_and_fall(40.0, 300.0, solve).unwrap();
        assert!(paths.falling.is_none());
        assert!(
            paths
                .jumps
                .iter()
                .any(|j| (60.0 - RISE_MIN_STEP..60.0).contains(j)),
            "{:?}",
            paths.jumps
        );
        // At 200 Pa: snapped rising, B up to 300 Pa without a jump.
        let paths = rise_and_fall(200.0, 300.0, solve).unwrap();
        assert!((paths.shape.points[0].x - 3.2).abs() < 1e-12);
        assert!(paths.snap.is_some());
        assert!(paths.falling.is_none());
        assert!(
            paths
                .jumps
                .iter()
                .all(|j| (123.4..123.4 + RISE_MIN_STEP).contains(j)),
            "{:?}",
            paths.jumps
        );
        assert!(calls.get() > 0);
    }

    /// A swap the predicted path hides (2026-11-17): a made-up jumper
    /// moving 4 cm per pascal, shape A up to 135 Pa, shape B 0.2 m beside
    /// it from 100 Pa up. Rising from 100 to 150 Pa its step lands on B
    /// within the tolerance of a 2 m predicted move, and the rising wind
    /// sees no jump; the clearance runs' path walks such a step again
    /// without that allowance and finds the jump (where A ends).
    #[test]
    fn a_swap_hidden_in_a_step_is_found_walking_it_again() {
        use crate::rod::RodShape;
        let at = |x: f64| RodShape {
            points: vec![Vector3::new(x, 0.0, 0.0), Vector3::new(x, 1.0, 0.0)],
            max_tension: 0.0,
            end_forces: [Vector3::zeros(); 2],
            end_moments: [Vector3::zeros(); 2],
            holds: Vec::new(),
            directions: Vec::new(),
            active: Vec::new(),
            energy: 0.0,
        };
        let a = |p: f64| at(0.04 * p);
        // (B marked by its far end 1 mm up.)
        let b = |p: f64| {
            let mut s = at(0.04 * p + 0.2);
            s.points[1].z = 1e-3;
            s
        };
        let on_b = |f: &RodShape| f.points[1].z > 5e-4;
        let solve = |p: f64, from: Option<&RodShape>| -> Result<RodShape, String> {
            match from {
                _ if p >= 135.0 => Ok(b(p)),
                Some(f) if p >= 100.0 && on_b(f) => Ok(b(p)),
                _ => Ok(a(p)),
            }
        };
        let (s, snap) = rise(150.0, solve).unwrap();
        assert!((s.points[0].x - b(150.0).points[0].x).abs() < 1e-12);
        assert_eq!(snap, None);
        let paths = rise_and_fall(150.0, 300.0, solve).unwrap();
        assert!(
            paths.jumps.iter().any(|j| (100.0..=150.0).contains(j)),
            "{:?}",
            paths.jumps
        );
    }

    use super::*;
    use crate::JumperSupport;
    use crate::solve::solve_line;
    use ohl_core::units::{Stress, Temperature};
    use std::path::Path;

    fn library() -> ohl_cables::Library {
        ohl_cables::Library::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap()
    }

    fn still(t: f64) -> WeatherCase {
        WeatherCase::still("t", Temperature::from_celsius(t))
    }

    fn solve_all(line: &Line, case: &WeatherCase) -> (Vec<SectionShape>, Vec<JumperShape>) {
        let lib = library();
        let shapes: Vec<_> = solve_line(line, &lib, case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let jumpers = solve_jumpers(line, &lib, case, &shapes)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        (shapes, jumpers)
    }

    /// The estimate: the factor × the solid bar, never below the slipped
    /// strands; a jumper's own EI or factor wins.
    #[test]
    fn bending_stiffness_estimate_and_its_floor() {
        let lib = library();
        let mut cable = lib.get("acsr-drake-26-7").unwrap().clone();
        let max = cable.bending_stiffness_max();
        let min = cable
            .bending_stiffness_min()
            .expect("the shipped Drake has its strands");
        assert!((estimated_bending_stiffness(&cable, 0.2) - 0.2 * max).abs() < 1e-9);
        // A tiny factor: the slipped strands.
        assert_eq!(estimated_bending_stiffness(&cable, 1e-4), min);
        // Without strand counts, no floor.
        cable.outer.strands = None;
        assert!((estimated_bending_stiffness(&cable, 1e-4) - 1e-4 * max).abs() < 1e-12);
        let cable = lib.get("acsr-drake-26-7").unwrap();
        let mut j = crate::tests::example().jumpers[0].clone();
        let mut d = crate::Defaults::default();
        assert!(
            (jumper_bending_stiffness(&j, cable, &d) - DEFAULT_STIFFNESS_FACTOR * max).abs() < 1e-9
        );
        // The project's factor where the jumper gives none.
        d.jumper_stiffness_factor = 0.3;
        assert!((jumper_bending_stiffness(&j, cable, &d) - 0.3 * max).abs() < 1e-9);
        j.stiffness_factor = Some(0.35);
        assert!((jumper_bending_stiffness(&j, cable, &d) - 0.35 * max).abs() < 1e-9);
        j.bending_stiffness = Some(100.0);
        assert_eq!(jumper_bending_stiffness(&j, cable, &d), 100.0);
    }

    /// A bimetallic jumper lengthens like the line's cables: with the
    /// default model (outer strands in compression) at the composite
    /// expansion; as a bird cage, above its temperature, at the core's.
    /// Cooler, both the same. (`--nocapture` prints the comparison.)
    #[test]
    fn a_bimetallic_jumper_follows_the_lines_bimetallic_model() {
        let lib = library();
        let cable = lib.get("acsr-drake-26-7").unwrap().clone();
        let line = crate::tests::example();
        let t0 = line.jumpers[0].temperature;
        let mut bird = line.clone();
        bird.bimetallic.behavior = ohl_cables::BimetallicBehavior::BirdCage;
        let core = cable.core.as_ref().unwrap().thermal_expansion;
        let composite = cable.thermal_expansion();
        for t in [-20.0, 50.0, 80.0] {
            let started = std::time::Instant::now();
            let (_, a) = solve_all(&line, &still(t));
            let ta = started.elapsed();
            let started = std::time::Instant::now();
            let (_, b) = solve_all(&bird, &still(t));
            let tb = started.elapsed();
            let cut = a[0].unstressed_length / (composite * (t - t0)).exp();
            assert!(
                (b[0].unstressed_length
                    - cut * (if t > t0 { core } else { composite } * (t - t0)).exp())
                .abs()
                    < 1e-9
            );
            println!(
                "{t} °C: composite L {:.4} m sag {:.4} m ({ta:.1?}); bird cage L {:.4} m sag {:.4} m ({tb:.1?})",
                a[0].unstressed_length, a[0].sag, b[0].unstressed_length, b[0].sag
            );
        }
    }

    /// A nearly straight jumper (hinged; 5·10⁻⁵ longer than its clamps'
    /// distance: ~0.5 mm on ~10.8 m) solves (the old floor, 10⁻³, called
    /// it taut); under the floor it is taut.
    #[test]
    fn a_nearly_straight_jumper_solves_until_it_is_taut() {
        let mut line = crate::tests::example();
        let lib = library();
        let t0 = line.jumpers[0].temperature;
        let shapes = |line: &Line, t: f64| -> Vec<SectionShape> {
            solve_line(line, &lib, &still(t))
                .into_iter()
                .map(Result::unwrap)
                .collect()
        };
        let first = solve_jumpers(&line, &lib, &still(t0), &shapes(&line, t0))
            .remove(0)
            .unwrap();
        let (mut a, mut b) = (v(first.points[0]), v(*first.points.last().unwrap()));
        line.jumpers[0].sag = None;
        line.jumpers[0].bending_stiffness = Some(0.0);
        // Its weight on the clamps moves them a little with its length:
        // the clamps where they settle for a nearly straight jumper.
        for _ in 0..4 {
            line.jumpers[0].length = Some((b - a).norm() * (1.0 + 5e-5));
            let shapes = shapes(&line, t0);
            let ends = |p: &crate::SectionPoint| super::end_position(&line, &shapes, p).unwrap();
            (a, b) = (
                ends(line.jumpers[0].from.point().unwrap()),
                ends(line.jumpers[0].to.point().unwrap()),
            );
        }
        line.jumpers[0].length = Some((b - a).norm() * (1.0 + 5e-5));
        let j = solve_jumpers(&line, &lib, &still(t0), &shapes(&line, t0))
            .remove(0)
            .unwrap();
        assert!(j.sag > 0.0 && j.sag < 0.1, "{}", j.sag);
        // Under the floor (5·10⁻⁶ longer): taut (between the same clamps),
        // solved as a stretched cable.
        let between = shapes(&line, t0);
        line.jumpers[0].length = Some((b - a).norm() * (1.0 + 5e-6));
        let j = solve_jumpers(&line, &lib, &still(t0), &between)
            .remove(0)
            .unwrap();
        assert!(j.taut && j.max_tension > 0.0);
    }

    /// A jumper shorter than its clamps' distance: taut, stretched, its
    /// pull holding the clamps back — the sections solved again with it
    /// (whatever the jumper option) until it settles; its tension against
    /// its cable's strength.
    #[test]
    fn a_taut_jumper_pulls_its_clamps_back() {
        let mut line = crate::tests::example();
        let lib = library();
        let case = still(15.0);
        let (shapes, free) = solve_all(&line, &case);
        let at = |line: &Line, shapes: &[SectionShape]| {
            let j = &line.jumpers[0];
            let e = |x: &crate::JumperEnd| {
                super::end_position(line, shapes, x.point().unwrap()).unwrap()
            };
            (e(&j.to) - e(&j.from)).norm()
        };
        let chord = at(&line, &shapes);
        assert!(!free[0].taut);
        line.jumpers[0].sag = None;
        line.jumpers[0].length = Some(chord * 0.98);
        let results = solve_line(&line, &lib, &case);
        let shapes: Vec<SectionShape> = results.into_iter().map(Result::unwrap).collect();
        let j = solve_jumpers(&line, &lib, &case, &shapes)
            .remove(0)
            .unwrap();
        assert!(j.taut);
        let now = at(&line, &shapes);
        // The clamps pulled together (towards the jumper's length).
        assert!(now < chord - 1e-3, "{now} {chord}");
        // Its pull on the clamps is its tension (the whole bundle's).
        let pull = v(j.end_forces[0]).norm();
        assert!(pull > 1000.0, "{pull}");
        assert!(j.strength_use > 0.0 && j.strength_use.is_finite());
    }

    /// A taut jumper (solved as an elastic catenary) under ice carries
    /// its ice per stretched metre by default, per unstretched metre with
    /// the solver option (2026-10-21, as other programs): its clamps then
    /// hold slightly less weight — by about its strain (0.1 % shorter
    /// than its clamps' distance: a strain of 0.1 % or more) times the
    /// ice's share of its load (hand check: under 0.5 %), never more.
    #[test]
    fn a_taut_jumper_carries_its_ice_per_the_option() {
        let mut line = crate::tests::example();
        let lib = library();
        let (shapes, _) = solve_all(&line, &still(15.0));
        let j = &line.jumpers[0];
        let e =
            |x: &crate::JumperEnd| super::end_position(&line, &shapes, x.point().unwrap()).unwrap();
        let chord = (e(&j.to) - e(&j.from)).norm();
        line.jumpers[0].sag = None;
        line.jumpers[0].length = Some(chord * 0.999);
        let mut iced = still(-5.0);
        iced.ice_thickness = ohl_core::units::Length::from_millimeters(12.0);
        let up = |line: &Line| {
            let results = solve_line(line, &lib, &iced);
            let shapes: Vec<SectionShape> = results.into_iter().map(Result::unwrap).collect();
            let j = solve_jumpers(line, &lib, &iced, &shapes).remove(0).unwrap();
            assert!(j.taut);
            j.end_forces.iter().map(|f| -f[2]).sum::<f64>()
        };
        let exact = up(&line);
        line.solver.loads_per = crate::LoadsPer::Unstretched;
        let plain = up(&line);
        let less = plain / exact - 1.0;
        assert!(less < 0.0 && less > -5e-3, "{plain} vs {exact}: {less}");
    }

    /// The wind blows to the same side whichever way a section or a jumper
    /// was entered: the side is the line's (its direction from the routes).
    #[test]
    fn the_wind_side_does_not_depend_on_the_order_entered() {
        let line = crate::tests::example();
        let mut windy = still(15.0);
        windy.wind_pressure = Stress::from_pascals(500.0);
        let (shapes, jumpers) = solve_all(&line, &windy);
        // S1 entered from its last structure to its first.
        let mut rev = line.clone();
        let s1 = rev.sections.iter_mut().find(|s| s.id == "S1").unwrap();
        s1.points.reverse();
        // Its jumper too, from `to` to `from`.
        let j = &mut rev.jumpers[0];
        std::mem::swap(&mut j.from, &mut j.to);
        std::mem::swap(&mut j.angle_from_deg, &mut j.angle_to_deg);
        let (rshapes, rjumpers) = solve_all(&rev, &windy);
        // Each span's sideways offset from its chord (its centroid against
        // the chord's middle, to the left of the line): the same side, and
        // nearly the same (it is strung from its other end).
        let a = shapes.iter().find(|s| s.section == "S1").unwrap();
        let b = rshapes.iter().find(|s| s.section == "S1").unwrap();
        let n = a.spans.len();
        let offset = |s: &SectionShape, k: usize, left: Vector3<f64>| -> f64 {
            let pts = &s.spans[k].points;
            let c = pts.iter().map(|p| v(*p)).sum::<Vector3<f64>>() / pts.len() as f64;
            let m = 0.5 * (v(pts[0]) + v(*pts.last().unwrap()));
            (c - m).dot(&left)
        };
        for k in 0..n {
            let pts = &a.spans[k].points;
            let d = v(*pts.last().unwrap()) - v(pts[0]);
            let left = Vector3::new(-d.y, d.x, 0.0).normalize();
            let (f, r) = (offset(a, k, left), offset(b, n - 1 - k, left));
            assert!(f.abs() > 0.1, "span {k} is blown: {f}");
            assert!(
                f * r > 0.0 && (f - r).abs() < 0.1 * f.abs(),
                "span {k}: {f} {r}"
            );
        }
        // The jumper's low point: the same place.
        let (p, q) = (jumpers[0].low_point, rjumpers[0].low_point);
        // (reversed before, it swung ~1.3 m the other way; a few mm from S1
        // strung from its other end)
        assert!((v(p) - v(q)).norm() < 0.01, "{p:?} {q:?}");
    }

    /// A section through a jumper's end that did not solve: the jumper
    /// fails, naming it (not solved between data points).
    #[test]
    fn a_jumper_fails_when_a_section_at_its_end_is_not_solved() {
        let line = crate::tests::example();
        let (shapes, _) = solve_all(&line, &still(15.0));
        let j = &line.jumpers[0];
        let end = line
            .sections
            .iter()
            .find(|s| s.points.contains(j.from.point().unwrap()))
            .unwrap()
            .id
            .clone();
        let without: Vec<SectionShape> = shapes.into_iter().filter(|s| s.section != end).collect();
        let err = solve_jumpers(&line, &library(), &still(15.0), &without)
            .remove(0)
            .unwrap_err();
        assert!(err.to_string().contains(&format!("section {end}")), "{err}");
    }

    /// A rigid jumper: straight between its solved clamps in every case,
    /// whatever the temperature — never taut; it takes no length or sag.
    #[test]
    fn a_rigid_jumper_is_straight_between_its_clamps() {
        let mut line = crate::tests::example();
        line.jumpers[0].sag = None;
        line.jumpers[0].length = None;
        line.jumpers[0].rigid = true;
        line.validate().unwrap();
        for t in [-40.0, 15.0, 80.0] {
            let (_, j) = solve_all(&line, &still(t));
            let (a, b) = (v(j[0].points[0]), v(*j[0].points.last().unwrap()));
            assert_eq!(j[0].sag, 0.0);
            assert!(((b - a).norm() - j[0].unstressed_length).abs() < 1e-9);
            for q in &j[0].points {
                let q = v(*q);
                let along = (q - a).dot(&(b - a)) / (b - a).norm_squared();
                assert!((q - (a + (b - a) * along)).norm() < 1e-9);
            }
        }
        // Its end forces: half its weight, ice and wind each (decided
        // 2026-11-14: the wind was left out) — the wind as the line's on
        // every jumper, the vertical as before.
        let mut windy = still(15.0);
        windy.wind_pressure = Stress::from_si(500.0);
        let (_, calm) = solve_all(&line, &still(15.0));
        let (_, blown) = solve_all(&line, &windy);
        let cable = library().get(&line.jumpers[0].cable).unwrap().clone();
        let d = v(blown[0].points[0]) - v(*blown[0].points.last().unwrap());
        let along = line.jumper_direction(
            &line.jumpers[0],
            [blown[0].points[0][0], blown[0].points[0][1]],
        );
        let q = crate::solve::wire_load_in_line_wind(&windy, &cable, d, along, &Default::default());
        let bundle = f64::from(line.jumper_bundle(&line.jumpers[0]).count.max(1));
        let side: f64 = blown[0].end_forces.iter().map(|f| v(*f).xy().norm()).sum();
        let expected = q.xy().norm() * d.norm() * bundle;
        assert!(expected > 1.0, "{expected}");
        assert!(
            (side - expected).abs() < 1e-6 * expected,
            "{side} {expected}"
        );
        // The vertical per metre as before: its weight and ice.
        let vertical = windy
            .wire_load(cable.diameter, cable.weight())
            .vertical
            .si();
        assert!((q.z + vertical).abs() < 1e-9, "{} {vertical}", q.z);
        assert!(calm[0].end_forces.iter().all(|f| v(*f).xy().norm() < 1e-9));
        line.jumpers[0].sag = Some(0.1);
        assert!(
            line.validate()
                .unwrap_err()
                .to_string()
                .contains("no length, sag or tension")
        );
    }

    /// Weather for the solves compared: still air at the jumpers' own
    /// temperature, warmer, two winds, ice.
    fn weather() -> Vec<WeatherCase> {
        let windy = |pa: f64| WeatherCase {
            wind_pressure: Stress::from_pascals(pa),
            ..still(15.0)
        };
        let iced = WeatherCase {
            ice_thickness: ohl_core::units::Length::from_si(0.02),
            ..still(-5.0)
        };
        vec![still(15.0), still(60.0), windy(120.0), windy(900.0), iced]
    }

    /// Every Newton step of whole lines' jumpers solves its linear system
    /// looking at the band alone as it did looking at every entry, bit for
    /// bit: a jumper cut to its sag, one on a tap in a span, jumpers held by
    /// one string, by two, by a V at two clamps, in every weather.
    #[test]
    fn the_newton_steps_of_whole_lines_solve_as_in_full() {
        let lib = library();
        let lines = [
            crate::tests::example(),
            tapped().0,
            with_clamps(&[("H", 0.5, false)]).0,
            with_clamps(&[("H1", 0.35, false), ("H2", 0.7, false)]).0,
            with_clamps(&[("H1", 0.3, true), ("H2", 0.7, true)]).0,
        ];
        for (k, line) in lines.iter().enumerate() {
            for case in weather() {
                let shapes: Vec<_> = solve_line(line, &lib, &case)
                    .into_iter()
                    .map(Result::unwrap)
                    .collect();
                let (solved, steps) = crate::rod::lu::tests::compared(|| {
                    with_threads(1, || solve_jumpers(line, &lib, &case, &shapes))
                });
                assert!(solved.iter().any(Result::is_ok), "line {k}: {solved:?}");
                assert!(steps > 0, "line {k}: no Newton step");
            }
        }
    }

    /// The last solve of a jumper's cut is the one its still air at the same
    /// temperature asks: taken, the result is the one of solving it again,
    /// bit for bit; a solve that differs in any number is never taken.
    #[test]
    fn the_cuts_last_solve_is_taken_for_the_very_same_solve_alone() {
        let lib = library();
        let line = crate::tests::example();
        let jumper = &line.jumpers[0];
        let cable = lib.get(&jumper.cable).unwrap();
        let design = design_shapes(&line, &lib, jumper).unwrap();
        let cut = || cut_length(&line, jumper, &design, cable).unwrap();
        let mut given = jumper.clone();
        given.length = Some(cut().length);
        let in_case = |case: &WeatherCase, known: Option<FreeRod>| {
            let shapes: Vec<_> = solve_line(&line, &lib, case)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            solve_jumper_cut(
                &line,
                &given,
                &shapes,
                cable,
                case,
                &TapContext::default(),
                known.map(|rod| Cut {
                    rod: Some(rod),
                    ..given.length.unwrap().into()
                }),
            )
            .unwrap()
        };
        for (k, case) in weather().iter().enumerate() {
            let known = cut().rod.expect("a stiff free jumper");
            assert_eq!(
                format!("{:?}", in_case(case, Some(known))),
                format!("{:?}", in_case(case, None)),
                "{}",
                case.summary()
            );
            // Which cases take it: a mark on it comes through.
            let mut marked = cut().rod.unwrap();
            marked.rest.shape.max_tension = 12_345.0;
            let taken = in_case(case, Some(marked)).max_tension == 12_345.0;
            assert_eq!(taken, k == 0, "{}", case.summary());
        }
        // Every number of the solve is compared, to its last bit.
        let FreeRod { given, .. } = cut().rod.unwrap();
        let (a, b) = (Vector3::new(1.0, 2.0, 3.0), Vector3::new(5.0, 2.5, 3.5));
        let of = |x: [f64; 18]| {
            let at = |k: usize| Vector3::new(x[k], x[k + 1], x[k + 2]);
            let stiff = Stiff {
                start: Some(at(0)),
                end: Some(at(3)),
                ei: x[6],
            };
            FreeRodGiven::of(&stiff, a + at(7), b + at(10), x[13], at(14), x[17])
        };
        let mut x = [0.0; 18];
        for (k, v) in x.iter_mut().enumerate() {
            *v = 1.0 + k as f64;
        }
        assert_eq!(of(x), of(x));
        assert_ne!(of(x), given);
        for k in 0..x.len() {
            let mut y = x;
            // (The ends are sums here: a change that survives them.)
            y[k] += if (7..13).contains(&k) {
                1e-9
            } else {
                y[k] * f64::EPSILON
            };
            assert_ne!(of(x), of(y), "number {k}");
        }
        let hinged = |start: bool| {
            FreeRodGiven::of(
                &Stiff {
                    start: start.then_some(a),
                    end: Some(b),
                    ei: 1.0,
                },
                a,
                b,
                5.0,
                a,
                1.0,
            )
        };
        assert_ne!(hinged(true), hinged(false));
    }

    /// The cut a solve keeps (or makes) for jumper 0, and one made afresh.
    fn kept_and_fresh(line: &Line) -> (f64, f64) {
        let lib = library();
        let jumper = &line.jumpers[0];
        let cable = lib.get(&jumper.cable).unwrap();
        let kept = cut_once(line, &lib, jumper, cable).unwrap();
        let design = design_shapes(line, &lib, jumper).unwrap();
        let fresh = cut_length(line, jumper, &design, cable).unwrap();
        (kept.length, fresh.length)
    }

    /// A jumper given by its sag is cut once, kept for every weather case,
    /// and cut again when what it depends on changes — here a structure at
    /// the far end of a section it joins.
    #[test]
    fn a_jumper_cut_is_kept_until_what_it_depends_on_changes() {
        let mut line = crate::tests::example();
        assert!(line.jumpers[0].length.is_none() && line.jumpers[0].sag.is_some());
        solve_all(&line, &still(15.0));
        let (kept, fresh) = kept_and_fresh(&line);
        assert_eq!(kept, fresh);
        // In another case: the same cut, stretched by the temperature.
        let (_, hot) = solve_all(&line, &still(60.0));
        let alpha = library()
            .get(&line.jumpers[0].cable)
            .unwrap()
            .thermal_expansion();
        let t0 = line.jumpers[0].temperature;
        assert!((hot[0].unstressed_length - kept * (alpha * (60.0 - t0)).exp()).abs() < 1e-12);
        // The last structure of a section at the jumper raised 2 m: its
        // clamps move, the cut follows.
        let s = line
            .sections
            .iter()
            .find(|s| {
                s.points
                    .iter()
                    .any(|p| *p == line.jumpers[0].to || *p == line.jumpers[0].from)
            })
            .unwrap();
        let far = s.points.last().unwrap().structure.clone();
        assert!(far != line.jumpers[0].from.point().unwrap().structure);
        let st = line.structures.iter_mut().find(|t| t.id == far).unwrap();
        st.position[2] += 2.0;
        for a in st
            .points
            .iter_mut()
            .map(|p| &mut p.position)
            .chain(st.wires.iter_mut().map(|w| &mut w.position))
        {
            a[2] += 2.0;
        }
        let (kept2, fresh2) = kept_and_fresh(&line);
        assert_eq!(kept2, fresh2);
        assert!(kept2 != kept);
    }

    /// The cut of jumper 0 as kept (made on `before`, then asked for `after`)
    /// and as made from nothing for `after`: its end sections solved alone.
    fn cut_after_change(before: &Line, after: &Line) -> [f64; 3] {
        let lib = library();
        let cable = lib.get(&before.jumpers[0].cable).unwrap();
        let kept = |line: &Line| {
            cut_once(line, &lib, &line.jumpers[0], cable)
                .unwrap()
                .length
        };
        let jumper = &after.jumpers[0];
        let ends: Vec<&SectionPoint> = jumper.points().collect();
        let alone: Vec<SectionShape> = after
            .sections_at_points(&ends)
            .into_iter()
            .map(|s| crate::solve::solve_one(after, s, &lib, &design_case(jumper)).unwrap())
            .collect();
        let first = kept(before);
        let second = kept(after);
        // (The sections kept for the cuts are asked too.)
        let shapes = design_shapes(after, &lib, jumper).unwrap();
        let by_kept_sections = cut_length(after, jumper, &shapes, cable).unwrap().length;
        let fresh = cut_length(after, jumper, &alone, cable).unwrap().length;
        assert_eq!(by_kept_sections, fresh, "the sections kept");
        [first, second, fresh]
    }

    /// A jumper's cut is made again when the structures its sections hang on
    /// are moved by a reference state (2026-12-16: before, the key left the
    /// state out and the cut kept without it was taken).
    #[test]
    fn a_jumper_cut_follows_the_reference_state() {
        let line = crate::tests::example();
        let mut other = line.clone();
        other.reference = Some(crate::solve::leaning(&line, "T2", [0.1, 0.0, 0.0]));
        let [first, second, fresh] = cut_after_change(&line, &other);
        assert!(first != fresh, "{first} {fresh}");
        assert_eq!(second, fresh, "{:e} m off", second - fresh);
    }

    /// ... when a section is put on (or taken off) a string set of an assembly
    /// its sections hang in too: that clamp is then held, not free.
    #[test]
    fn a_jumper_cut_follows_the_sections_sharing_an_assembly() {
        let mut line = crate::tests::example();
        // A weight below the first section's clamp at T2, a set of its own.
        let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        let clamp = t2.wires[0].clone();
        assert_eq!(clamp.set, Some(1));
        t2.wires.push(crate::WirePoint {
            label: "BELOW".into(),
            position: [
                clamp.position[0] + 0.5,
                clamp.position[1],
                clamp.position[2] - 1.0,
            ],
            set: Some(99),
            weight: 2_000.0,
            ..clamp.clone()
        });
        t2.strings.push(crate::InsulatorString {
            label: "HANGS".into(),
            top: clamp.label.clone(),
            wire: "BELOW".into(),
            ..Default::default()
        });
        let mut other = line.clone();
        let mut section = other.sections[2].clone();
        section.id = "S9".into();
        section.points = vec![
            SectionPoint {
                structure: "T2".into(),
                set: 99,
            },
            SectionPoint {
                structure: "T6".into(),
                set: 1,
            },
        ];
        other.sections.push(section);
        let [first, second, fresh] = cut_after_change(&line, &other);
        assert!(first != fresh, "{first} {fresh}");
        assert_eq!(second, fresh, "{:e} m off", second - fresh);
    }

    /// ... when the line's stations change under an object placed by station
    /// in a span of its sections: it hangs elsewhere in the span.
    #[test]
    fn a_jumper_cut_follows_the_stations() {
        let mut line = crate::tests::example();
        let (a, b) = line.span_stations("T2", "T3").unwrap();
        line.sections[0].span_points[0].at = crate::SpanPlace::Station(0.5 * (a + b));
        let mut other = line.clone();
        // The alignment begins 60 m earlier.
        let first = &mut other.alignment_points[0];
        assert_eq!(first.id, "P1");
        first.position[0] -= 60.0;
        assert!(other.span_stations("T2", "T3").unwrap().0 > a + 50.0);
        let [first, second, fresh] = cut_after_change(&line, &other);
        assert!(first != fresh, "{first} {fresh}");
        assert_eq!(second, fresh, "{:e} m off", second - fresh);
    }

    /// The cut lengths of fixed examples with the method of
    /// [`CUT_METHOD`], to the last bit: lengths are kept between runs, so
    /// where one of them changes, **raise [`CUT_METHOD`]**, then put the new
    /// lengths here. (The last digits of a sine differ between kinds of
    /// computers: elsewhere than where they were found they are compared to
    /// 10⁻⁹.)
    #[test]
    fn the_cut_lengths_of_this_method() {
        use crate::condition::Calculation;
        let mut lib = library();
        let template = include_str!("../../../libraries/cables/TEMPLATE.ohlw.example");
        lib.add_toml(std::path::Path::new("template.ohlw"), template)
            .unwrap();
        let mut line = crate::tests::example();
        line.condition_cases.creep = Some(still(-5.0));
        // The jumper the lengths below were found with (the example's own is
        // longer since 2026-12-31; the method is the same).
        line.jumpers[0].sag = Some(1.5);
        type Change = fn(&mut Line);
        let examples: [(&str, Change); 9] = [
            ("as it is", |_| ()),
            ("a little sag", |l| l.jumpers[0].sag = Some(0.4)),
            ("a large sag", |l| l.jumpers[0].sag = Some(4.0)),
            ("hot", |l| l.jumpers[0].temperature = 80.0),
            ("hinged", |l| l.jumpers[0].bending_stiffness = Some(0.0)),
            ("steep clamps", |l| {
                l.jumpers[0].angle_from_deg = Some(80.0);
                l.jumpers[0].angle_to_deg = Some(5.0);
            }),
            ("wires with curves, after creep", |l| {
                for s in &mut l.sections {
                    s.cable = "acsr-example-26-7".into();
                    s.calculation = Calculation::CREEP_FE;
                }
            }),
            ("by the ruling span", |l| {
                for s in &mut l.sections {
                    s.calculation = Calculation::INITIAL_RS;
                }
            }),
            ("structures moved", |l| {
                l.reference = Some(crate::solve::leaning(l, "T3", [0.05, -0.02, 0.01]));
            }),
        ];
        let lengths: Vec<(&str, f64)> = examples
            .iter()
            .map(|(what, change)| {
                let mut l = line.clone();
                change(&mut l);
                let cable = lib.get(&l.jumpers[0].cable).unwrap();
                let design = design_shapes(&l, &lib, &l.jumpers[0]).unwrap();
                let cut = cut_length(&l, &l.jumpers[0], &design, cable).unwrap();
                (*what, cut.length)
            })
            .collect();
        let expected: (u32, [f64; 9]) = (
            4,
            [
                10.818_953_989_866_978,
                10.347_909_767_067_724,
                13.482_739_205_955_383,
                11.115_659_857_654_386,
                10.819_656_568_952_02,
                11.076_838_024_481_734,
                10.881_103_454_382_709,
                10.795_858_622_238_903,
                10.818_133_473_635_907,
            ],
        );
        let here = cfg!(all(target_os = "macos", target_arch = "aarch64"));
        let same = lengths.iter().zip(expected.1).all(|((_, a), b)| {
            if here {
                a.to_bits() == b.to_bits()
            } else {
                (a - b).abs() < 1e-9
            }
        });
        assert!(
            same,
            "the cut lengths changed: raise CUT_METHOD, then put them here: {lengths:?}"
        );
        assert_eq!(CUT_METHOD, expected.0, "the lengths are of another method");
    }

    /// What the key leaves out on purpose: the side of the line its sections
    /// run on changes no cut, to the last bit.
    #[test]
    fn a_jumper_cut_does_not_depend_on_the_lines_side() {
        let line = crate::tests::example();
        let mut other = line.clone();
        for a in &mut other.alignments {
            a.points.reverse();
        }
        let sides = crate::solve::sections_against_the_line(&other);
        assert_ne!(sides, crate::solve::sections_against_the_line(&line));
        let [first, second, fresh] = cut_after_change(&line, &other);
        assert_eq!([first, second], [fresh; 2]);
    }

    /// C3's question 21 (recommendation 2, decided 2026-12-11): a jumper's
    /// cut is cut again when another jumper on the sections at its ends
    /// changes (its estimated weight hangs on them in the design case):
    /// the cut kept is always the one a solve from scratch makes. Before,
    /// the key left the other jumpers out and the old cut was taken again.
    #[test]
    fn a_jumper_cut_follows_the_other_jumpers_on_its_sections() {
        let mut line = crate::tests::example();
        let mut other = line.jumpers[0].clone();
        other.id = "beside".into();
        other.sag = Some(other.sag.unwrap() * 2.0);
        line.jumpers.push(other);
        let (kept, fresh) = kept_and_fresh(&line);
        assert_eq!(kept, fresh);
        // The other jumper's sag (its length, so its weight) changed.
        let k = line.jumpers.len() - 1;
        line.jumpers[k].sag = Some(line.jumpers[k].sag.unwrap() * 3.0);
        let (kept2, fresh2) = kept_and_fresh(&line);
        assert_eq!(kept2, fresh2);
        assert!(kept2 != kept, "{kept2} {kept}");
        // And back: the first cut again, bit for bit.
        line.jumpers[k].sag = Some(line.jumpers[0].sag.unwrap() * 2.0);
        let (kept3, fresh3) = kept_and_fresh(&line);
        assert_eq!(kept3, fresh3);
        assert_eq!(kept3, kept);
    }

    /// The loads of the key ([`loads_reaching`]) are those the end
    /// sections' solves take in the design case ([`end_loads_on`] of the
    /// whole line, with the line's direction): on the example line with a
    /// jumper added beside its first, with a jumper on a tap in a span
    /// ([`tapped`]) and with one hanging on a tap on the first jumper; the
    /// lookups' index of the jumpers reaching them gives the same as
    /// without.
    #[test]
    fn the_key_holds_the_loads_the_design_solve_takes() {
        let mut beside = crate::tests::example();
        let mut other = beside.jumpers[0].clone();
        other.id = "beside".into();
        other.sag = Some(other.sag.unwrap() * 2.0);
        beside.jumpers.push(other);
        let mut hung = crate::tests::example();
        let host = hung.jumpers[0].id.clone();
        hung.jumpers[0].points.push(crate::JumperPoint {
            label: "K".into(),
            at: crate::JumperPlace::Fraction(0.5),
            description: String::new(),
            object: Some(crate::LineObject::clamp(20.0)),
        });
        let mut j = hung.jumpers[0].clone();
        j.id = "JJ".into();
        j.points.clear();
        j.from = crate::JumperEnd::tap(crate::Tap::Jumper {
            jumper: host,
            point: "K".into(),
        });
        j.to = hung.jumpers[0].from.clone();
        j.sag = None;
        j.length = Some(2.0);
        hung.jumpers.push(j);
        for line in [beside, tapped().0, hung] {
            same_loads_as_the_design_solve(&line);
        }
    }

    /// [`the_key_holds_the_loads_the_design_solve_takes`] on `line`.
    fn same_loads_as_the_design_solve(line: &Line) {
        let lib = library();
        for jumper in &line.jumpers {
            let ends: Vec<&SectionPoint> = jumper.points().collect();
            let sections = line.sections_at_points(&ends);
            let case = design_case(jumper);
            let key = loads_reaching(line, &lib, &sections, &case);
            let indexed = crate::lookups::indexed(line, Some(&lib), || {
                loads_reaching(line, &lib, &sections, &case)
            });
            assert_eq!(format!("{key:?}"), format!("{indexed:?}"));
            assert!(!key.is_empty());
            let mut taken = Vec::new();
            for s in &sections {
                let own = line.bimetallic.apply(lib.get(&s.cable).unwrap());
                let all = end_loads_on(line, &case, &s.cable, &own);
                taken.extend(
                    all.iter()
                        .filter(|(at, _)| match at {
                            crate::solve::LoadAt::Clamp(p) => s.points.contains(p),
                            crate::solve::LoadAt::Span(r) => r.section == s.id,
                            crate::solve::LoadAt::Jumper(..) => false,
                        })
                        .map(|(at, f)| (at.clone(), *f)),
                );
            }
            assert_eq!(key.len(), taken.len());
            for ((a, f), (b, g)) in key.iter().zip(&taken) {
                assert_eq!(a, b);
                // The same numbers (a zero's sign aside: == holds).
                assert!(f.iter().zip(g).all(|(x, y)| x == y), "{f:?} {g:?}");
            }
        }
    }

    /// The wind on what is on a jumper of a line without an alignment
    /// (2026-12-27; none before): the way its wire is blown, whichever way it
    /// was entered, a wind at an angle too; on an upright one across the
    /// structure's ahead axis. With an alignment across the line, as before.
    #[test]
    fn without_an_alignment_objects_are_blown_as_the_wire() {
        let with = crate::tests::example();
        let mut line = with.clone();
        line.routes.clear();
        line.alignments.clear();
        line.alignment_points.clear();
        let j = &line.jumpers[0];
        let library = library();
        let cable = library.get(&line.sections[0].cable).unwrap();
        let mut case = WeatherCase::still("wind", Temperature::from_celsius(15.0));
        case.wind_pressure = Stress::from_pascals(500.0);
        for side in [ohl_weather::WindSide::Right, ohl_weather::WindSide::Left] {
            case.wind_from = side;
            for angle in [None, Some(ohl_weather::WindDirection::Angle(45.0))] {
                case.wind_direction = angle;
                for d in [[3.0, 4.0, 1.0], [-3.0, -4.0, 0.0], [0.0, 2.0, -5.0]] {
                    let d = v(d);
                    let wire = wire_load_in_line_wind(&case, cable, d, None, &line.solver.wind);
                    let wire = Vector3::new(wire.x, wire.y, 0.0).normalize();
                    let on = towards_on_objects(&line, j, &case, None, d);
                    assert!((on - wire).norm() < 1e-12, "{on} for {wire}");
                }
                let on = towards_on_objects(&line, j, &case, None, v([0.0, 0.0, -2.0]));
                let structure = line.structure(j.from.structure().unwrap()).unwrap();
                let a = crate::post::ahead_of(structure);
                assert!((on.norm() - 1.0).abs() < 1e-12);
                assert!((on.x * a[0] + on.y * a[1]).abs() < 1e-12);
            }
            case.wind_direction = None;
            let on = towards_on_objects(&with, j, &case, Some([0.0, 1.0]), v([1.0, 0.0, 0.0]));
            assert_eq!([on.x, on.y], [-case.wind_from.to_left(), 0.0]);
        }
    }

    #[test]
    fn example_tap_jumper_has_its_sag_and_follows_the_clamps() {
        // The example joins the branch (S3, strain at T3) to the main L1
        // wire (S1, suspension clamp at T3) with a jumper of 3.5 m sag.
        let line = crate::tests::example();
        let (shapes, jumpers) = solve_all(&line, &still(15.0));
        let j = &jumpers[0];
        assert!((j.sag - 3.5).abs() < 1e-5, "{}", j.sag);
        // Ends at the solved clamps: S3's first point, S1's T3 point.
        let (first, last) = (v(j.points[0]), v(*j.points.last().unwrap()));
        assert!((first - v(shapes[2].clamps[0])).norm() < 1e-6);
        assert!((last - v(shapes[0].clamps[2])).norm() < 1e-6);
        // Cut once at its temperature (15 °C): in the heat only its thermal
        // stretch changes the length; the clamps move, so the sag is not
        // 3.5 m any more.
        let (_, hot) = solve_all(&line, &still(80.0));
        let lib = library();
        let alpha = lib.get(&line.jumpers[0].cable).unwrap().thermal_expansion();
        let expected = j.unstressed_length * (alpha * (80.0 - line.jumpers[0].temperature)).exp();
        assert!(
            (hot[0].unstressed_length - expected).abs() < 1e-9,
            "{} vs {expected}",
            hot[0].unstressed_length
        );
        assert!((hot[0].sag - 3.5).abs() > 0.01, "{}", hot[0].sag);
        // Wind blows it sideways.
        let mut windy = still(15.0);
        windy.wind_pressure = Stress::from_pascals(500.0);
        let (_, blown) = solve_all(&line, &windy);
        let shift = (v(blown[0].low_point) - v(j.low_point)).xy().norm();
        assert!(shift > 0.2, "{shift}");
    }

    #[test]
    fn given_length_reproduces_the_sag_length() {
        let mut line = crate::tests::example();
        let (_, jumpers) = solve_all(&line, &still(15.0));
        // Cutting the jumper to the length found from the sag gives that sag.
        line.jumpers[0].sag = None;
        line.jumpers[0].length = Some(jumpers[0].unstressed_length);
        let (_, again) = solve_all(&line, &still(15.0));
        // (Its weight on the clamps takes its length from still air when
        // it is given by its sag: the clamps settle a few mm otherwise.)
        assert!((again[0].sag - 3.5).abs() < 0.02, "{}", again[0].sag);
        line.validate().unwrap();
    }

    #[test]
    fn support_string_lifts_the_jumper() {
        let mut line = crate::tests::example();
        let (_, free) = solve_all(&line, &still(15.0));
        let length = free[0].unstressed_length;
        // A 1 m string 2 m above the free jumper's half-length point (its
        // middle point: pieces of equal length), holding it there: the
        // string lifts that point by 1 m. (Above the lowest point instead,
        // which is nearer the lower end, the fraction-0.5 point could not
        // reach without stretching the far half by 23 %: the first version
        // of this test did that.)
        let low = free[0].points[free[0].points.len() / 2];
        line.jumpers[0].sag = None;
        line.jumpers[0].length = Some(length);
        line.jumpers[0].set_support(Some(JumperSupport {
            point: [low[0], low[1], low[2] + 2.0],
            length: 1.0,
            weight: 100.0,
            fraction: 0.5,
        }));
        line.validate().unwrap();
        let (_, held) = solve_all(&line, &still(15.0));
        let s = &held[0].supports[0];
        let (top, clamp, force) = (s.strings[0].top, s.clamp, s.strings[0].force);
        // The string is taut at its length and carries the jumper's weight
        // near its middle: less sag than the free jumper.
        assert!(((v(top) - v(clamp)).norm() - 1.0).abs() < 1e-3);
        assert!(force > 50.0 && force < 5_000.0, "{force}");
        assert!(held[0].sag < free[0].sag);
    }

    /// A jumper's weight hangs on the clamps of the sections at its ends,
    /// in the weather case: heavier with ice; half of it at each end
    /// without supports, the share between an end and its support with
    /// one; the clamps it hangs on sit lower than without it.
    #[test]
    fn a_jumper_weighs_on_the_clamps_it_hangs_on() {
        let mut line = crate::tests::example();
        let lib = library();
        let j = line.jumpers[0].clone();
        let calm = still(15.0);
        let down = |l: &Line, c: &WeatherCase| -> std::collections::BTreeMap<SectionPoint, f64> {
            end_loads(l, c, |id| lib.get(id))
                .into_iter()
                .filter_map(|(k, f)| match k {
                    crate::solve::LoadAt::Clamp(p) => Some((p, -f[2])),
                    _ => None,
                })
                .collect()
        };
        let w = down(&line, &calm);
        let (a, b) = (w[j.from.point().unwrap()], w[j.to.point().unwrap()]);
        assert!(a > 0.0 && (a - b).abs() < 1e-9, "{a} {b}");
        let mut iced = calm.clone();
        iced.ice_thickness = ohl_core::units::Length::from_si(0.02);
        assert!(down(&line, &iced)[j.from.point().unwrap()] > 2.0 * a);
        // A support a quarter along: the first end carries an eighth.
        line.jumpers[0].set_support(Some(JumperSupport {
            point: [0.0, 0.0, 0.0],
            length: 1.0,
            weight: 0.0,
            fraction: 0.25,
        }));
        let w = down(&line, &calm);
        assert!((w[j.from.point().unwrap()] / (2.0 * a) - 0.125).abs() < 1e-9);
        assert!((w[j.to.point().unwrap()] / (2.0 * a) - 0.375).abs() < 1e-9);
        // The clamp it hangs on, lower than without it.
        line.jumpers[0].set_support(None);
        let (with, _) = solve_all(&line, &calm);
        let mut without = line.clone();
        without.jumpers.clear();
        let (alone, _) = solve_all(&without, &calm);
        let at = |shapes: &[SectionShape]| {
            let (k, sec) = line
                .sections
                .iter()
                .enumerate()
                .find(|(_, s)| s.points.contains(j.from.point().unwrap()))
                .unwrap();
            let i = sec.points.iter().position(|p| *p == j.from).unwrap();
            shapes[k].clamps[i]
        };
        assert!(
            at(&with)[2] < at(&alone)[2] - 1e-4,
            "{:?} {:?}",
            at(&with),
            at(&alone)
        );
    }

    /// The jumpers on the clamps: the estimate (the default) takes the
    /// wind on the jumper too, across the line — a push besides the same
    /// weight in a wind case; the jumper's own pull: its end forces carry
    /// its whole weight (still air: their vertical parts add up to it,
    /// their horizontal parts cancel), the sections and jumpers settle in
    /// a few passes, the clamps elsewhere than with the estimate; read
    /// back from the line file.
    /// The example with a tap: a clamp at 0.4 of S1's first span, a
    /// jumper from it to the first jumper's `to` end, 5 % longer than the
    /// still-air distance.
    fn tapped() -> (Line, String) {
        let mut line = crate::tests::example();
        let s1 = line.sections[0].id.clone();
        line.sections[0].span_points.push(crate::SpanPoint {
            label: "TAP".into(),
            span: 0,
            at: crate::SpanPlace::at_fraction(0.4),
            description: String::new(),
            object: Some(crate::LineObject::clamp(30.0)),
        });
        let mut j = line.jumpers[0].clone();
        j.id = "JT".into();
        j.from = crate::JumperEnd::tap(crate::Tap::Span(crate::SpanPointRef {
            section: s1.clone(),
            point: "TAP".into(),
        }));
        j.set_supports(Vec::new());
        j.set_support(None);
        j.sag = None;
        let a = approximate_end(&line, &j.from, 0).unwrap();
        let b = approximate_end(&line, &j.to, 0).unwrap();
        let chord = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        j.length = Some(1.05 * chord);
        line.jumpers.push(j);
        line.validate().unwrap();
        (line, s1)
    }

    /// A jumper from a tap on a span: its end where the tap is solved, a
    /// hinge; with the full loop (the default) the wire carries the
    /// jumper's own force there — the tap moves until settled — with one
    /// calculation the estimate. Refused: a point without a clamp, a sag,
    /// a ruling-span section; the tap joins the jumper to its wire's
    /// conductor path.
    #[test]
    fn a_jumper_hangs_on_a_tap_in_a_span() {
        let lib = library();
        let calm = still(15.0);
        let (line, s1) = tapped();
        assert_eq!(line.solver.taps, crate::TapLoads::Loop);
        let solve = |line: &Line| {
            let shapes: Vec<SectionShape> = crate::solve::solve_line(line, &lib, &calm)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            let jumpers = solve_jumpers(line, &lib, &calm, &shapes);
            (shapes, jumpers)
        };
        let tap = |shapes: &[SectionShape]| {
            shapes
                .iter()
                .find(|s| s.section == s1)
                .unwrap()
                .span_points
                .iter()
                .find(|(l, _)| l == "TAP")
                .unwrap()
                .1
        };
        let (looped, jumpers) = solve(&line);
        let jt = jumpers.last().unwrap().as_ref().unwrap();
        let at = tap(&looped);
        let gap = (0..3)
            .map(|k| (jt.points[0][k] - at[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(gap < 1e-9, "its end at the tap: {gap}");
        // One calculation: the estimate on the wire, the tap elsewhere.
        let mut once = line.clone();
        once.solver.taps = crate::TapLoads::Once;
        let (single, _) = solve(&once);
        let moved = (0..3)
            .map(|k| (tap(&single)[k] - at[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(moved > 1e-4, "{moved}");
        // The loop's force on the wire is the jumper's own pull.
        let estimate = end_loads(&line, &calm, |id| lib.get(id));
        let key = crate::solve::LoadAt::Span(crate::SpanPointRef {
            section: s1.clone(),
            point: "TAP".into(),
        });
        let est = estimate[&key];
        assert!(est[2] < 0.0, "the estimate: down {est:?}");
        // Without a tap nothing changes on the other sections' clamps.
        let mut results = crate::solve::solve_line(&line, &lib, &calm);
        let used = crate::solve::jumper_pull(
            &line,
            &lib,
            &calm,
            &ohl_wirefe::model::default_fe_budget(),
            &estimate,
            estimate.clone(),
            &mut results,
        );
        let pulled = used[&key];
        let f = jt.end_forces[0];
        assert!(
            (0..3).all(|k| (pulled[k] - f[k]).abs() < 0.05 * f[2].abs().max(1.0)),
            "{pulled:?} {f:?}"
        );
        // Refused.
        let mut bare = line.clone();
        bare.sections[0].span_points.last_mut().unwrap().object =
            Some(crate::LineObject::body(10.0, crate::Shape::Point));
        assert!(bare.validate().unwrap_err().to_string().contains("clamp"));
        let mut sagged = line.clone();
        sagged.jumpers.last_mut().unwrap().length = None;
        sagged.jumpers.last_mut().unwrap().sag = Some(1.0);
        assert!(
            sagged
                .validate()
                .unwrap_err()
                .to_string()
                .contains("length")
        );
        let mut ruling = line.clone();
        ruling.sections[0].calculation = crate::condition::Calculation::INITIAL_RS;
        assert!(ruling.validate().is_err());
        // One conductor path with its wire.
        let paths = crate::electrical::conductor_paths(&line);
        let to = line.jumpers.last().unwrap().to.point().unwrap().clone();
        let other = line
            .sections
            .iter()
            .find(|s| s.points.contains(&to))
            .unwrap();
        assert!(
            paths
                .iter()
                .any(|p| p.contains(&s1) && p.contains(&other.id))
        );
    }

    /// A jumper from a tap on another jumper: solved after it, its end at
    /// that jumper's point; that jumper carries it (its clamps more
    /// loaded); jumpers hanging on each other in a ring are refused; the
    /// incremental solve is the full one.
    #[test]
    fn a_jumper_hangs_on_a_tap_on_a_jumper() {
        let lib = library();
        let calm = still(15.0);
        let mut line = crate::tests::example();
        let host = line.jumpers[0].id.clone();
        line.jumpers[0].points.push(crate::JumperPoint {
            label: "K".into(),
            at: crate::JumperPlace::Fraction(0.5),
            description: String::new(),
            object: Some(crate::LineObject::clamp(20.0)),
        });
        let (_, before) = solve_all(&line, &calm);
        let mut j = line.jumpers[0].clone();
        j.id = "JJ".into();
        j.points.clear();
        j.set_supports(Vec::new());
        j.set_support(None);
        j.sag = None;
        j.from = crate::JumperEnd::tap(crate::Tap::Jumper {
            jumper: host.clone(),
            point: "K".into(),
        });
        // To the host's `from` end, 3 % slack.
        j.to = line.jumpers[0].from.clone();
        let a = approximate_end(&line, &j.from, 0).unwrap();
        let b = approximate_end(&line, &j.to, 0).unwrap();
        j.length = Some(1.03 * (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt());
        line.jumpers.push(j);
        line.validate().unwrap();
        assert_eq!(line.jumper_order().unwrap().len(), 2);
        let (_, after) = solve_all(&line, &calm);
        let (h, jj) = (&after[0], after.last().unwrap());
        let k = h.point_positions[0].1;
        let gap = (0..3)
            .map(|i| (jj.points[0][i] - k[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(gap < 1e-9, "{gap}");
        let down = |s: &JumperShape| -(s.end_forces[0][2] + s.end_forces[1][2]);
        assert!(
            down(h) > down(&before[0]) + 1.0,
            "{} {}",
            down(h),
            down(&before[0])
        );
        // A ring.
        let mut ring = line.clone();
        ring.jumpers[0].points[0].object = Some(crate::LineObject::clamp(1.0));
        ring.jumpers
            .last_mut()
            .unwrap()
            .points
            .push(crate::JumperPoint {
                label: "Q".into(),
                at: crate::JumperPlace::default(),
                description: String::new(),
                object: Some(crate::LineObject::clamp(1.0)),
            });
        ring.jumpers[0].from = crate::JumperEnd::tap(crate::Tap::Jumper {
            jumper: "JJ".into(),
            point: "Q".into(),
        });
        ring.jumpers[0].length = Some(10.0);
        ring.jumpers[0].sag = None;
        assert!(ring.validate().unwrap_err().to_string().contains("ring"));
        // Incremental = full (with the looped loads of the jumper on its
        // host).
        let estimate = end_loads(&line, &calm, |id| lib.get(id));
        let mut results = crate::solve::solve_line(&line, &lib, &calm);
        let used = crate::solve::jumper_pull(
            &line,
            &lib,
            &calm,
            &ohl_wirefe::model::default_fe_budget(),
            &estimate,
            estimate.clone(),
            &mut results,
        );
        let shapes: Vec<SectionShape> = results.into_iter().map(Result::unwrap).collect();
        let looped = solve_jumpers_with(&line, &lib, &calm, &shapes, &used);
        let jl = looped.last().unwrap().as_ref().unwrap();
        let full = crate::incremental::SolvedLine::solve(&line, &lib, &calm);
        let inc = full.jumper_shapes(&line);
        assert_eq!(inc.len(), line.jumpers.len());
        let p = &inc.last().unwrap().points[0];
        let q = &jl.points[0];
        assert!((0..3).all(|i| (p[i] - q[i]).abs() < 1e-6), "{p:?} {q:?}");
    }

    #[test]
    fn a_body_on_a_jumper_hangs_on_it() {
        let lib = library();
        let calm = still(15.0);
        let mut line = crate::tests::example();
        let j = line.jumpers[0].clone();
        let (_, bare) = solve_all(&line, &calm);
        line.jumpers[0].points.push(crate::JumperPoint {
            label: "B".into(),
            at: crate::JumperPlace::Fraction(0.5),
            description: String::new(),
            object: Some(crate::LineObject::body(
                200.0,
                crate::Shape::Sphere { diameter: 0.3 },
            )),
        });
        line.validate().unwrap();
        let (_, loaded) = solve_all(&line, &calm);
        let (b, l) = (&bare[0], &loaded[0]);
        // Its point reported, lower than the bare jumper there.
        let at = l.point_positions[0].1;
        assert_eq!(l.point_positions[0].0, "B");
        let low = |s: &JumperShape| s.points.iter().map(|q| q[2]).fold(f64::MAX, f64::min);
        // A nearly taut, inextensible jumper: the body pulls it tighter
        // rather than lower; its point below its ends.
        assert!(
            l.max_tension > 2.0 * b.max_tension,
            "{} {}",
            l.max_tension,
            b.max_tension
        );
        assert!(low(l) <= low(b) + 1e-9);
        assert!(at[2] < l.points[0][2].min(l.points.last().unwrap()[2]));
        // Its clamps carry its weight more (the pull).
        let down = |s: &JumperShape| -(s.end_forces[0][2] + s.end_forces[1][2]);
        assert!(
            ((down(l) - down(b)) - 200.0).abs() < 0.05 * 200.0,
            "{} {}",
            down(l),
            down(b)
        );
        // The estimate: half on each end without supports.
        let est = |line: &Line| end_loads(line, &calm, |id| lib.get(id));
        let bare_line = crate::tests::example();
        let at = crate::solve::LoadAt::of(&j.from);
        let more = est(&line)[&at][2] - est(&bare_line)[&at][2];
        assert!((more + 100.0).abs() < 1.0, "{more}");
        // A rigid jumper shares it by where it is.
        let mut rigid = line.clone();
        rigid.jumpers[0].rigid = true;
        rigid.jumpers[0].points[0].at = crate::JumperPlace::Fraction(0.25);
        let (_, r) = solve_all(&rigid, &calm);
        let mut plain = rigid.clone();
        plain.jumpers[0].points.clear();
        let (_, p0) = solve_all(&plain, &calm);
        let extra = |k: usize| p0[0].end_forces[k][2] - r[0].end_forces[k][2];
        // (Within the change of its own weight: the body's estimate on the
        // sections moves their clamps a little.)
        assert!((extra(0) - 150.0).abs() < 0.5 && (extra(1) - 50.0).abs() < 0.5);
        // By a length along it.
        assert!((place_fraction(&crate::JumperPlace::Length(2.0), 8.0, 6.0) - 0.25).abs() < 1e-12);
        assert!((place_fraction(&crate::JumperPlace::Distance(3.0), 8.0, 6.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn the_jumpers_pull_on_the_clamps_as_an_option() {
        use crate::JumperLoads;
        let mut line = crate::tests::example();
        let lib = library();
        let j = line.jumpers[0].clone();
        assert_eq!(line.solver.jumper_loads, JumperLoads::Estimate);
        let calm = still(15.0);
        let mut windy = still(15.0);
        windy.wind_pressure = ohl_core::units::Stress::from_pascals(600.0);
        let at = crate::solve::LoadAt::of(&j.from);
        let quiet = end_loads(&line, &calm, |id| lib.get(id))[&at];
        let blown = end_loads(&line, &windy, |id| lib.get(id))[&at];
        assert!(quiet[0] == 0.0 && quiet[1] == 0.0 && quiet[2] < 0.0);
        assert!((blown[2] - quiet[2]).abs() < 1e-9, "the same weight");
        assert!(blown[0].hypot(blown[1]) > 1.0, "a push: {blown:?}");
        // The pull: the jumper's whole weight on its two clamps.
        let (shapes, jumpers) = solve_all(&line, &calm);
        let s = &jumpers[0];
        let [fa, fb] = s.end_forces;
        let cable = lib.get(&j.cable).unwrap();
        let weight = cable.weight().si()
            * s.unstressed_length
            * f64::from(line.jumper_bundle(&j).count.max(1));
        assert!(fa[2] < 0.0 && fb[2] < 0.0, "{fa:?} {fb:?}");
        assert!(
            ((fa[2] + fb[2]).abs() / weight - 1.0).abs() < 0.03,
            "{} of {weight}",
            -(fa[2] + fb[2])
        );
        assert!((fa[0] + fb[0]).abs() < 0.03 * weight && (fa[1] + fb[1]).abs() < 0.03 * weight);
        // Solved with it: settled, the clamp elsewhere than with the
        // estimate.
        let clamp = |shapes: &[SectionShape]| {
            let (k, sec) = line
                .sections
                .iter()
                .enumerate()
                .find(|(_, s)| s.points.contains(j.from.point().unwrap()))
                .unwrap();
            let i = sec.points.iter().position(|p| *p == j.from).unwrap();
            shapes[k].clamps[i]
        };
        let estimated = clamp(&shapes);
        line.solver.jumper_loads = JumperLoads::Pull;
        let mut results = solve_line(&line, &lib, &calm);
        let pulled: Vec<SectionShape> = results.iter().map(|r| r.clone().unwrap()).collect();
        let moved = clamp(&pulled);
        assert!(
            (0..3)
                .map(|k| (moved[k] - estimated[k]).powi(2))
                .sum::<f64>()
                .sqrt()
                > 1e-5,
            "{moved:?} {estimated:?}"
        );
        // Settled: one more pass changes nothing.
        let estimate = end_loads(&line, &calm, |id| lib.get(id));
        let before = results.clone();
        let used = crate::solve::jumper_pull(
            &line,
            &lib,
            &calm,
            &ohl_wirefe::default_fe_budget(),
            &estimate,
            estimate.clone(),
            &mut results,
        );
        let again = crate::solve::jumper_pull(
            &line,
            &lib,
            &calm,
            &ohl_wirefe::default_fe_budget(),
            &estimate,
            used,
            &mut results,
        );
        assert!(!again.is_empty());
        let after: Vec<SectionShape> = results.iter().map(|r| r.clone().unwrap()).collect();
        let first: Vec<SectionShape> = before.iter().map(|r| r.clone().unwrap()).collect();
        assert!((0..3).all(|k| (clamp(&after)[k] - clamp(&first)[k]).abs() < 1e-3));
        // Written and read back with the line.
        let text = serde_json::to_string(&line).unwrap();
        assert!(text.contains("\"jumper_loads\":\"pull\""), "{text}");
        let back: Line = serde_json::from_str(&text).unwrap();
        assert_eq!(back.solver.jumper_loads, JumperLoads::Pull);
        assert_eq!(JumperLoads::parse("estimate"), Some(JumperLoads::Estimate));
    }

    #[test]
    fn a_bundled_jumper_shares_its_support_weight() {
        // As above, then the jumper as a 3-bundle under a string 3 × as
        // heavy: the same shape (per subconductor), 3 × the string force.
        let mut line = crate::tests::example();
        let (_, free) = solve_all(&line, &still(15.0));
        let low = free[0].points[free[0].points.len() / 2];
        line.jumpers[0].sag = None;
        line.jumpers[0].length = Some(free[0].unstressed_length);
        line.jumpers[0].set_support(Some(JumperSupport {
            point: [low[0], low[1], low[2] + 2.0],
            length: 1.0,
            weight: 100.0,
            fraction: 0.5,
        }));
        let (shapes, one) = solve_all(&line, &still(15.0));
        line.jumpers[0].bundle = Some(3);
        line.jumpers[0].bundle_spacing = Some(0.4);
        line.jumpers[0].edit_support(|s| s.as_mut().unwrap().weight = 300.0);
        line.validate().unwrap();
        // Between the same clamps (three times the jumper weighs more on
        // them, which moves them a little).
        let three: Vec<JumperShape> = solve_jumpers(&line, &library(), &still(15.0), &shapes)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        for (p, q) in one[0].points.iter().zip(&three[0].points) {
            assert!((v(*p) - v(*q)).norm() < 1e-9);
        }
        let (f1, f3) = (
            one[0].supports[0].strings[0].force,
            three[0].supports[0].strings[0].force,
        );
        assert!((3.0 * f1 - f3).abs() < 1e-6 * f3, "{f1} {f3}");
    }

    #[test]
    fn bad_jumpers_are_rejected() {
        let mut line = crate::tests::example();
        line.jumpers[0].length = Some(10.0);
        assert!(line.validate().unwrap_err().to_string().contains("either"));
        let mut line = crate::tests::example();
        line.jumpers[0].to = line.jumpers[0].from.clone();
        assert!(line.validate().is_err());
        let mut line = crate::tests::example();
        line.jumpers[0].sag = Some(0.0001);
        let lib = library();
        let shapes: Vec<_> = solve_line(&line, &lib, &still(15.0))
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let err = solve_jumpers(&line, &lib, &still(15.0), &shapes).remove(0);
        assert!(err.unwrap_err().to_string().contains("taut"));
    }

    /// The example's dead-end jumper leaves its clamp at the set angle
    /// below the conductor and swings less in the wind than with hinged
    /// ends (EI = 0, the jumper before bending stiffness).
    #[test]
    fn a_stiff_jumper_leaves_its_clamp_at_its_angle_and_swings_less() {
        let mut line = crate::tests::example();
        let mut windy = still(15.0);
        windy.wind_pressure = Stress::from_pascals(500.0);
        let moved = |line: &Line| {
            let (_, a) = solve_all(line, &still(15.0));
            let (_, b) = solve_all(line, &windy);
            let m = a[0].points.len() / 2;
            (v(b[0].points[m]) - v(a[0].points[m])).norm()
        };
        line.jumpers[0].angle_from_deg = Some(45.0);
        line.jumpers[0].angle_to_deg = Some(45.0);
        line.validate().unwrap();
        let (shapes, jumpers) = solve_all(&line, &still(15.0));
        // From its tension string's line (clamp to top).
        let clamp = end_position(&line, &shapes, line.jumpers[0].from.point().unwrap()).unwrap();
        let axis = string_axis(&line, line.jumpers[0].from.point().unwrap(), clamp).unwrap();
        // The tangent at the clamp, from the first two pieces.
        let p = &jumpers[0].points;
        let (d0, d1) = (
            (v(p[1]) - v(p[0])).normalize(),
            (v(p[2]) - v(p[1])).normalize(),
        );
        let first = d0 * 1.5 - d1 * 0.5;
        let elevation = |d: Vector3<f64>| d.z.atan2(d.xy().norm()).to_degrees();
        let below = elevation(axis) - elevation(first);
        assert!((below - 45.0).abs() < 3.0, "{below}");
        let stiff = moved(&line);
        line.jumpers[0].bending_stiffness = Some(0.0);
        let hinged = moved(&line);
        // One clamped end (the other a tap on a through wire) on a 10.8 m
        // jumper: ~10 % less (1.31 m against 1.45 m when written).
        assert!(stiff < 0.95 * hinged, "{stiff} vs {hinged}");
    }

    /// Along a wind path (2026-11-17, [`solve_jumpers_on`]): the default
    /// path is [`solve_jumpers`] bit for bit; a stiff jumper with one shape
    /// solved at 200 Pa of a 500 Pa case keeps it as the wind falls
    /// ([`Falling::Same`], no jump: its shape as rising, bit for bit); in
    /// still air it has no second shape; asked of neither, nothing is
    /// looked for.
    #[test]
    fn a_jumper_with_one_shape_keeps_it_as_the_wind_falls() {
        let line = crate::tests::example();
        let library = library();
        let mut at = still(15.0);
        at.wind_pressure = Stress::from_pascals(200.0);
        let shapes: Vec<SectionShape> = solve_line(&line, &library, &at)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let plain = solve_jumpers(&line, &library, &at, &shapes);
        let same = solve_jumpers_on(&line, &library, &at, &shapes, WindPath::default());
        assert_eq!(plain, same);
        assert_eq!(plain[0].as_ref().unwrap().falling, Falling::NotSolved);
        let path = WindPath {
            falling_from: Some(500.0),
            still_shapes: false,
        };
        let fell = solve_jumpers_on(&line, &library, &at, &shapes, path);
        let (a, b) = (plain[0].as_ref().unwrap(), fell[0].as_ref().unwrap());
        assert_eq!(b.falling, Falling::Same);
        assert!(b.jumps.is_empty(), "{:?}", b.jumps);
        assert_eq!(a.points, b.points);
        assert!(b.fallen().is_none());
        // Still air: one shape only.
        let calm = still(15.0);
        let shapes: Vec<SectionShape> = solve_line(&line, &library, &calm)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let path = WindPath {
            falling_from: None,
            still_shapes: true,
        };
        let s = solve_jumpers_on(&line, &library, &calm, &shapes, path);
        assert_eq!(s[0].as_ref().unwrap().other_still, None);
    }

    /// A clamp holds its jumper at its angle from its tension string's line
    /// (clamp to the string's top), turned within the conductor's plane:
    /// down in still air; towards the wind's side as the wind blows (the
    /// conductor swings); a steeper string, a steeper jumper.
    #[test]
    fn a_jumper_leaves_at_its_angle_from_its_tension_string() {
        let line = crate::tests::example();
        let (shapes, _) = solve_all(&line, &still(15.0));
        let j = &line.jumpers[0];
        let clamp = end_position(&line, &shapes, j.from.point().unwrap()).unwrap();
        let s = string_axis(&line, j.from.point().unwrap(), clamp).expect("a tension string");
        let down = Vector3::new(0.0, 0.0, -15.0);
        let d = clamp_direction(&line, &shapes, j.from.point().unwrap(), 30.0, down).unwrap();
        assert!((d.angle(&s).to_degrees() - 30.0).abs() < 1e-9);
        // In the vertical plane through the string, below it.
        let n = s.cross(&Vector3::z());
        assert!(d.dot(&n).abs() < 1e-9 && d.z < s.z, "{d:?} {s:?}");
        // Wind across the string: turned towards where the load pushes.
        let across = Vector3::new(-s.y, s.x, 0.0).normalize();
        let windy = clamp_direction(
            &line,
            &shapes,
            j.from.point().unwrap(),
            30.0,
            down + across * 8.0,
        )
        .unwrap();
        assert!((windy.angle(&s).to_degrees() - 30.0).abs() < 1e-9);
        assert!(windy.dot(&across) > 0.1, "{windy:?}");
        // 0°: along the string.
        let along = clamp_direction(&line, &shapes, j.from.point().unwrap(), 0.0, down).unwrap();
        assert!(along.angle(&s) < 1e-9);
        // The string's top 2 m higher: the jumper leaves steeper upwards.
        let mut steep = line.clone();
        let st = steep.structure(&j.from.point().unwrap().structure).unwrap();
        let w = st
            .wire_at_set(j.from.point().unwrap().set)
            .unwrap()
            .label
            .clone();
        let top = st.strings_to(&w).next().unwrap().top.clone();
        let st = steep
            .structures
            .iter_mut()
            .find(|x| x.id == j.from.point().unwrap().structure)
            .unwrap();
        st.points
            .iter_mut()
            .find(|p| p.label == top)
            .unwrap()
            .position[2] += 2.0;
        let up = clamp_direction(&steep, &shapes, j.from.point().unwrap(), 30.0, down).unwrap();
        assert!(up.z > d.z, "{} vs {}", up.z, d.z);
    }

    /// The example's jumper cut to its length, with strings on T3 for
    /// support clamps: for each `(label, at, legs)`, a wire point `label`
    /// 1 m above the free jumper's point at `at` of its length, hanging
    /// on one string 1 m long (I) or two from 0.4 m either side across the
    /// jumper and 1 m up (V, legs √1.16 m). Each string weighs 100 N. Also the free
    /// jumper.
    fn with_clamps(clamps: &[(&str, f64, bool)]) -> (Line, JumperShape) {
        use crate::{InsulatorString, JumperClamp, StructurePoint, WirePoint};
        let mut line = crate::tests::example();
        // The jumper these cases were made for (the example's own is longer
        // since 2026-12-31).
        line.jumpers[0].sag = Some(1.5);
        let (_, free) = solve_all(&line, &still(15.0));
        let free = free[0].clone();
        let (a, b) = (v(free.points[0]), v(*free.points.last().unwrap()));
        let across = Vector3::new(a.y - b.y, b.x - a.x, 0.0).normalize();
        line.jumpers[0].sag = None;
        line.jumpers[0].length = Some(free.unstressed_length);
        let st = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
        for &(label, at, v_string) in clamps {
            let k = ((free.points.len() - 1) as f64 * at).round() as usize;
            let q = v(free.points[k]);
            let w = q + Vector3::new(0.0, 0.0, 1.0);
            st.wires.push(WirePoint {
                description: Default::default(),
                label: label.into(),
                position: p(w),
                set: None,
                weight: 0.0,
            });
            let tops: Vec<Vector3<f64>> = if v_string {
                let up = Vector3::new(0.0, 0.0, 1.0);
                vec![w + across * 0.4 + up, w - across * 0.4 + up]
            } else {
                vec![w + Vector3::new(0.0, 0.0, 1.0)]
            };
            for (n, top) in tops.into_iter().enumerate() {
                let top_label = format!("{label}-top{n}");
                st.points.push(StructurePoint {
                    description: Default::default(),
                    label: top_label.clone(),
                    position: p(top),
                    ..Default::default()
                });
                st.strings.push(InsulatorString {
                    label: format!("{label}-string{n}"),
                    top: top_label,
                    wire: label.into(),
                    weight: 100.0,
                    ..Default::default()
                });
            }
            line.jumpers[0].edit_supports(|c| c.push(JumperClamp::new(label, at)));
        }
        line.validate().unwrap();
        (line, free)
    }

    /// A V that may push (a rigid frame) holding the jumper's middle 1 cm,
    /// then 10 cm, farther from both its ends than half the jumper: no
    /// shape exists. Said so in words — too short, how far beyond its
    /// reach the clamp is held and where — instead of a residual.
    #[test]
    fn a_jumper_too_short_for_its_v_says_by_how_much() {
        for cut in [0.01, 0.1] {
            let (mut line, free) = with_clamps(&[("H", 0.5, true)]);
            let lib = library();
            let case = still(15.0);
            let shapes: Vec<_> = solve_line(&line, &lib, &case)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            let jumper = &line.jumpers[0];
            let a = end_position(&line, &shapes, jumper.from.point().unwrap()).unwrap();
            let b = end_position(&line, &shapes, jumper.to.point().unwrap()).unwrap();
            let half = 0.5 * free.unstressed_length;
            // Above the chord's middle, `cut` beyond half the jumper from
            // both ends: the V's clamp, its legs 0.4 m either side across
            // and 1 m up, compression allowed.
            let chord = b - a;
            let across = Vector3::new(-chord.y, chord.x, 0.0).normalize();
            let up = chord.cross(&across).normalize();
            let up = if up.z < 0.0 { -up } else { up };
            let rise = ((half + cut).powi(2) - (0.5 * chord.norm()).powi(2)).sqrt();
            let clamp = 0.5 * (a + b) + up * rise;
            let st = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
            st.wires
                .iter_mut()
                .find(|w| w.label == "H")
                .unwrap()
                .position = p(clamp);
            for (n, side) in [1.0, -1.0].into_iter().enumerate() {
                let top = clamp + across * (0.4 * side) + Vector3::new(0.0, 0.0, 1.0);
                let label = format!("H-top{n}");
                st.points
                    .iter_mut()
                    .find(|x| x.label == label)
                    .unwrap()
                    .position = p(top);
                st.strings
                    .iter_mut()
                    .find(|s| s.label == format!("H-string{n}"))
                    .unwrap()
                    .compression = Some(1e5);
            }
            let e = solve_jumpers(&line, &lib, &case, &shapes)
                .remove(0)
                .unwrap_err()
                .to_string();
            assert!(
                e.contains("too short to reach where its strings hold it"),
                "{e}"
            );
            let mm: f64 = e
                .split("about ")
                .nth(1)
                .and_then(|x| x.split(" mm").next())
                .and_then(|x| x.parse().ok())
                .unwrap_or_else(|| panic!("{e}"));
            // About how far the clamp is held above the highest the
            // jumper's middle reaches (measured where the strings, nearly
            // rigid springs, let the rod hold it: a little aside, where
            // the V gives more easily).
            let reach = (half.powi(2) - (0.5 * chord.norm()).powi(2)).sqrt();
            let beyond = (rise - reach) * 1e3;
            assert!(
                mm > 0.8 * beyond && mm < 1.5 * beyond,
                "{mm} mm, not {beyond}: {e}"
            );
            assert!(!e.contains("residual"), "{e}");
        }
    }

    /// A helping string hanging below the conductor's suspension clamp
    /// (S1 at T3): its top is where that clamp is solved, and S1 carries
    /// it — its weight and its share of the jumper.
    #[test]
    fn a_helping_string_hangs_below_a_conductors_clamp() {
        use crate::{InsulatorString, JumperClamp, WirePoint};
        // A clamp at 0.9 of the jumper's length (near its end at S1's
        // clamp), on a 0.6 m string from S1's wire point at T3.
        let build = |chained: bool| {
            let mut line = crate::tests::example();
            let (_, free) = solve_all(&line, &still(15.0));
            let free = &free[0];
            line.jumpers[0].sag = None;
            line.jumpers[0].length = Some(free.unstressed_length);
            let t3 = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
            let conductor = t3.wires.iter().find(|w| w.set == Some(1)).unwrap().clone();
            // 0.6 m below S1's clamp: the string lifts the jumper there.
            let at = [
                conductor.position[0],
                conductor.position[1],
                conductor.position[2] - 0.6,
            ];
            t3.wires.push(WirePoint {
                description: Default::default(),
                label: "JW".into(),
                position: at,
                set: None,
                weight: 0.0,
            });
            if chained {
                t3.strings.push(InsulatorString {
                    label: "S-JW".into(),
                    top: conductor.label.clone(),
                    wire: "JW".into(),
                    weight: 100.0,
                    ..Default::default()
                });
            } else {
                // The same from a structure point where the clamp is.
                t3.points.push(crate::StructurePoint {
                    description: Default::default(),
                    label: "P-JW".into(),
                    position: conductor.position,
                    ..Default::default()
                });
                t3.strings.push(InsulatorString {
                    label: "S-JW".into(),
                    top: "P-JW".into(),
                    wire: "JW".into(),
                    weight: 100.0,
                    ..Default::default()
                });
            }
            line.place_strings().unwrap();
            line.jumpers[0].edit_supports(|c| c.push(JumperClamp::new("JW", 0.9)));
            line.validate().unwrap();
            line
        };
        let line = build(true);
        let plain = build(false);
        let case = still(15.0);
        let (shapes, jumpers) = solve_all(&line, &case);
        let s1 = shapes.iter().find(|x| x.section == "S1").unwrap();
        let clamp = end_position(&line, &shapes, &crate::SectionPoint::new("T3", 1)).unwrap();
        let top = v(jumpers[0].supports[0].strings[0].top);
        assert!((top - clamp).norm() < 1e-9, "{top} {clamp}");
        assert!(jumpers[0].supports[0].strings[0].force > 0.0);
        // The estimate on S1's clamp at T3: more than without the string
        // (its 100 N and its share of the jumper).
        let lib = library();
        let on = |l: &Line| {
            end_loads(l, &case, |id| lib.get(id))
                [&crate::solve::LoadAt::Clamp(crate::SectionPoint::new("T3", 1))][2]
        };
        assert!(
            on(&line) < on(&plain) - 100.0,
            "{} {}",
            on(&line),
            on(&plain)
        );
        assert!(!s1.spans.is_empty());
        // The pull: solved too.
        let mut pulled = line.clone();
        pulled.solver.jumper_loads = crate::JumperLoads::Pull;
        let (_, j) = solve_all(&pulled, &case);
        assert!(!crate::jumper::chained_pulls(&pulled, &j[0]).is_empty());
    }

    /// The clamp's piece in a solved jumper: straight through, its length
    /// as given, its middle the clamp. The angle between the directions
    /// in and out, radians.
    fn through_the_clamp(j: &JumperShape, s: &JumperSupportShape, length: f64) -> f64 {
        let k = j
            .points
            .windows(2)
            .position(|w| ((v(w[0]) + v(w[1])) * 0.5 - v(s.clamp)).norm() < 1e-9)
            .expect("a piece with its middle at the clamp");
        let piece = v(j.points[k + 1]) - v(j.points[k]);
        assert!((piece.norm() - length).abs() < 1e-9, "{}", piece.norm());
        let d = v(s.direction);
        assert!((d.norm() - 1.0).abs() < 1e-12);
        piece.normalize().angle(&d)
    }

    /// One I-held clamp in the middle of the example's jumper (stiff, and
    /// hinged with EI = 0): the string at its length, carrying weight; the
    /// jumper straight through the clamp and less sagged than free.
    #[test]
    fn a_support_clamp_holds_the_jumper_straight_through_it() {
        let (mut line, free) = with_clamps(&[("JW", 0.5, false)]);
        for ei in [None, Some(0.0)] {
            line.jumpers[0].bending_stiffness = ei;
            let started = std::time::Instant::now();
            let (_, held) = solve_all(&line, &still(15.0));
            let took = started.elapsed();
            let j = &held[0];
            assert_eq!(j.supports.len(), 1);
            let s = &j.supports[0];
            assert_eq!((s.structure.as_str(), s.wire.as_str()), ("T3", "JW"));
            assert_eq!(s.strings.len(), 1);
            let string = &s.strings[0];
            assert_eq!(string.label, "JW-string0");
            assert!(((v(string.top) - v(s.clamp)).norm() - 1.0).abs() < 1e-9);
            assert!(string.force > 50.0, "{}", string.force);
            let angle = through_the_clamp(j, s, crate::DEFAULT_CLAMP_LENGTH);
            assert!(angle < 1e-9, "{angle}");
            assert!(j.sag < free.sag, "{} vs {}", j.sag, free.sag);
            println!(
                "EI {ei:?}: string {:.1} N, sag {:.3} m (free {:.3} m), direction error {angle:.1e} rad, {took:.1?}",
                string.force, j.sag, free.sag
            );
        }
    }

    /// Two I-held clamps, each straight through, each string taut at its
    /// length; the jumper in order from `from` through both.
    #[test]
    fn two_support_clamps_hold_the_jumper() {
        let (line, _) = with_clamps(&[("JA", 0.3, false), ("JB", 0.7, false)]);
        let (_, held) = solve_all(&line, &still(15.0));
        let j = &held[0];
        assert_eq!(j.supports.len(), 2);
        for s in &j.supports {
            assert!(through_the_clamp(j, s, 0.1) < 1e-9);
            let string = &s.strings[0];
            assert!(((v(string.top) - v(s.clamp)).norm() - 1.0).abs() < 1e-9);
            assert!(string.force > 0.0, "{}", string.force);
        }
        // In order along the jumper.
        let along = |s: &JumperSupportShape| {
            j.points
                .iter()
                .position(|q| (v(*q) - v(s.clamp)).norm() < 0.06)
                .unwrap()
        };
        assert!(along(&j.supports[0]) < along(&j.supports[1]));
    }

    /// A V-held clamp: both legs hold in still air; in a strong wind
    /// across the clamp swings and the leg to leeward goes slack (no
    /// string pushes), the jumper still straight through the clamp.
    #[test]
    fn a_v_held_clamp_lets_a_leg_go_slack_in_the_wind() {
        let (line, _) = with_clamps(&[("JV", 0.5, true)]);
        let (_, calm) = solve_all(&line, &still(15.0));
        let s = &calm[0].supports[0];
        assert_eq!(s.strings.len(), 2);
        assert!(s.strings.iter().all(|x| x.force > 1.0), "{:?}", s.strings);
        let mut windy = still(15.0);
        windy.wind_pressure = Stress::from_pascals(800.0);
        let started = std::time::Instant::now();
        let (_, blown) = solve_all(&line, &windy);
        let took = started.elapsed();
        let w = &blown[0].supports[0];
        let forces: Vec<f64> = w.strings.iter().map(|x| x.force).collect();
        assert!(
            forces.iter().filter(|f| **f == 0.0).count() == 1 && forces.iter().any(|f| *f > 1.0),
            "{forces:?}"
        );
        for x in &w.strings {
            let d = (v(x.top) - v(w.clamp)).norm();
            if x.force > 0.0 {
                assert!((d - 1.16_f64.sqrt()).abs() < 1e-9, "{d}");
            } else {
                assert!(d < 1.16_f64.sqrt(), "{d}");
            }
        }
        assert!((v(w.clamp) - v(s.clamp)).xy().norm() > 0.05);
        assert!(through_the_clamp(&blown[0], w, 0.1) < 1e-9);
        println!("V in the wind: {forces:?} N, {took:.1?}");
    }

    /// The wind on a helping string's wind area pushes its clamp further
    /// across (half the string's area at the clamp), the string still at
    /// its length.
    #[test]
    fn the_wind_on_a_helping_string_swings_it_further() {
        let (mut line, _) = with_clamps(&[("JW", 0.5, false)]);
        let mut windy = still(15.0);
        windy.wind_pressure = Stress::from_pascals(600.0);
        let (_, calm) = solve_all(&line, &still(15.0));
        let (_, bare) = solve_all(&line, &windy);
        let structure = line.jumpers[0].supports()[0]
            .structure_id(&line.jumpers[0])
            .to_owned();
        let s = line
            .structures
            .iter_mut()
            .find(|s| s.id == structure)
            .unwrap();
        for x in s.strings.iter_mut().filter(|x| x.wire == "JW") {
            x.wind_area = 0.5;
        }
        let (_, blown) = solve_all(&line, &windy);
        let at = |j: &JumperShape| v(j.supports[0].clamp);
        let rest = at(&calm[0]);
        let (a, b) = (
            (at(&bare[0]) - rest).xy().norm(),
            (at(&blown[0]) - rest).xy().norm(),
        );
        assert!(
            b > a + 0.01,
            "without {a:.3} m, with its wind area {b:.3} m"
        );
        let x = &blown[0].supports[0].strings[0];
        assert!(x.force > 0.0);
        assert!(through_the_clamp(&blown[0], &blown[0].supports[0], 0.1) < 1e-9);
    }

    /// A V helping string whose legs may take compression keeps its
    /// clamp at both legs' lengths: one leg may push (negative force);
    /// tension-only legs may go slack instead.
    #[test]
    fn a_v_helping_string_that_may_push_holds_its_clamp() {
        let (mut line, _) = with_clamps(&[("JV", 0.5, true)]);
        let mut windy = still(15.0);
        windy.wind_pressure = Stress::from_pascals(800.0);
        let st = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
        for x in st.strings.iter_mut().filter(|x| x.wire == "JV") {
            x.compression = Some(50_000.0);
        }
        let (_, blown) = solve_all(&line, &windy);
        let s = &blown[0].supports[0];
        let forces: Vec<f64> = s.strings.iter().map(|x| x.force).collect();
        assert!(
            forces.iter().any(|f| *f < -1.0) && forces.iter().any(|f| *f > 1.0),
            "{forces:?}"
        );
        for x in &s.strings {
            assert!(((v(x.top) - v(s.clamp)).norm() - 1.16_f64.sqrt()).abs() < 1e-6);
        }
    }

    /// Support clamps that do not fit: each refused with what is wrong.
    #[test]
    fn bad_support_clamps_are_rejected() {
        use crate::{InsulatorString, JumperSupport, WirePoint};
        let (line, _) = with_clamps(&[("JW", 0.5, false)]);
        let err = |f: &dyn Fn(&mut Line)| {
            let mut l = line.clone();
            f(&mut l);
            l.validate().unwrap_err().to_string()
        };
        assert!(
            err(&|l| {
                l.jumpers[0].set_support(Some(JumperSupport {
                    point: [0.0; 3],
                    length: 1.0,
                    weight: 0.0,
                    fraction: 0.5,
                }));
            })
            .contains("not both")
        );
        assert!(
            err(&|l| {
                l.jumpers[0].length = None;
                l.jumpers[0].sag = Some(1.0);
            })
            .contains("needs a length")
        );
        assert!(
            err(&|l| l.jumpers[0].edit_supports(|c| c[0].at = 1.0)).contains("between 0 and 1")
        );
        assert!(
            err(&|l| l.jumpers[0].edit_supports(|c| c[0].at = 0.001))
                .contains("overlaps the jumper's start")
        );
        let e = err(&|l| l.jumpers[0].edit_supports(|c| c[0].clamp_length = 0.0));
        assert!(e.contains("above 0"), "{e}");
        let e = err(&|l| {
            let c = l.jumpers[0].supports()[0].clone();
            l.jumpers[0].edit_supports(|cs| {
                cs.push(crate::JumperClamp {
                    label: String::new(),
                    // (Just after it: clamps are taken in order.)
                    at: c.at + 0.001,
                    ..c
                })
            });
        });
        assert!(e.contains("overlaps clamp 1"), "{e}");
        assert!(
            err(&|l| l.jumpers[0].edit_supports(|c| c[0].wire = "nothing".into()))
                .contains("no wire point \"nothing\"")
        );
        assert!(
            err(&|l| l.jumpers[0].edit_supports(|c| c[0].structure = Some("T9".into())))
                .contains("unknown structure T9")
        );
        // A section's wire point (with a set).
        assert!(
            err(&|l| l.jumpers[0].edit_supports(|c| c[0].wire = "W1".into())).contains("has set")
        );
        fn t3(l: &mut Line) -> &mut crate::Structure {
            l.structures.iter_mut().find(|s| s.id == "T3").unwrap()
        }
        // Three strings.
        assert!(
            err(&|l| {
                let st = t3(l);
                for k in 1..3 {
                    let mut s = st.strings.last().unwrap().clone();
                    s.label = format!("extra{k}");
                    st.strings.push(s);
                }
            })
            .contains("3 strings")
        );
        // Hanging below another string: accepted (its top where that
        // string's wire point is in still air, no section clamped there).
        let ok = |f: &dyn Fn(&mut Line)| {
            let mut l = line.clone();
            f(&mut l);
            l.validate()
        };
        assert!(
            ok(&|l| {
                let st = t3(l);
                let jw = st.wire("JW").unwrap().position;
                st.wires.push(WirePoint {
                    description: Default::default(),
                    label: "JX".into(),
                    position: [jw[0], jw[1], jw[2] - 0.5],
                    set: None,
                    weight: 0.0,
                });
                st.strings.push(InsulatorString {
                    label: "below".into(),
                    top: "JW".into(),
                    wire: "JX".into(),
                    ..Default::default()
                });
                l.jumpers[0].edit_supports(|c| c[0].wire = "JX".into());
            })
            .is_ok()
        );
    }

    /// Tap and spacer clamps (decided 2026-11-14): a jumper does not start
    /// from a spacer clamp, a spacer does not end on a tap clamp, a
    /// jumper point takes no spacer clamp — each refused saying why; a
    /// clamp of either use takes both. One on each subconductor: the
    /// wire carries the clamp's weight × the subconductors (the same as
    /// one object of that whole weight); the line written as version 16
    /// only with them.
    #[test]
    fn tap_and_spacer_clamps_and_bundles() {
        use crate::{ClampFor, Tap};
        let (line, s1) = tapped();
        let spacer_clamp = |line: &mut Line| {
            let p = line.sections[0]
                .span_points
                .iter_mut()
                .find(|p| p.label == "TAP")
                .unwrap();
            p.object.as_mut().unwrap().clamp_for = Some(ClampFor::Spacer);
        };
        let mut bad = line.clone();
        spacer_clamp(&mut bad);
        let e = bad.validate().unwrap_err().to_string();
        assert!(e.contains("spacer clamp") && e.contains("tap clamp"), "{e}");
        let mut tap = line.clone();
        tap.sections[0]
            .span_points
            .last_mut()
            .unwrap()
            .object
            .as_mut()
            .unwrap()
            .clamp_for = Some(ClampFor::Tap);
        tap.validate().unwrap();
        // A spacer clamp on a jumper point.
        let mut on_jumper = line.clone();
        let j = on_jumper.jumpers.iter_mut().find(|j| j.id == "JT").unwrap();
        j.points.push(crate::JumperPoint {
            label: "C".into(),
            at: crate::JumperPlace::Fraction(0.5),
            description: String::new(),
            object: Some(crate::LineObject {
                clamp_for: Some(ClampFor::Spacer),
                ..crate::LineObject::clamp(10.0)
            }),
        });
        let e = on_jumper.validate().unwrap_err().to_string();
        assert!(
            e.contains("spacer clamp") && e.contains("span points"),
            "{e}"
        );
        // Either use: the line of before, version 15 or older on write.
        assert!(!line.to_json().contains("\"version\": 16"));
        assert!(tap.to_json().contains("\"version\": 16"));
        let back = Line::from_json(&tap.to_json()).unwrap();
        assert_eq!(back.sections[0].span_points, tap.sections[0].span_points);
        let _ = (s1, Tap::Span);
        // On a bundle: per subconductor = the whole weight once.
        let lib = library();
        let calm = still(15.0);
        let sag = |line: &Line| {
            crate::solve::solve_line(line, &lib, &calm)
                .into_iter()
                .map(Result::unwrap)
                .next()
                .unwrap()
                .spans[0]
                .points
                .iter()
                .map(|p| p[2])
                .fold(f64::INFINITY, f64::min)
        };
        let mut quad = crate::tests::example();
        quad.jumpers.clear();
        quad.sections[0].bundle = 4;
        quad.sections[0].bundle_spacing = Some(0.4);
        quad.sections[0].span_points.push(crate::SpanPoint {
            label: "W".into(),
            span: 0,
            at: crate::SpanPlace::at_fraction(0.5),
            description: String::new(),
            object: Some(crate::LineObject {
                per_subconductor: true,
                ..crate::LineObject::body(250.0, crate::Shape::Point)
            }),
        });
        let mut whole = quad.clone();
        let o = whole.sections[0]
            .span_points
            .last_mut()
            .unwrap()
            .object
            .as_mut()
            .unwrap();
        o.per_subconductor = false;
        o.weight = 1000.0;
        let mut one = whole.clone();
        one.sections[0]
            .span_points
            .last_mut()
            .unwrap()
            .object
            .as_mut()
            .unwrap()
            .weight = 250.0;
        let (each, all, single) = (sag(&quad), sag(&whole), sag(&one));
        assert!((each - all).abs() < 1e-9, "{each} {all}");
        assert!(
            each < single - 0.01,
            "4 × 250 N lower than 250 N: {each} {single}"
        );
    }

    /// At a post insulator's top the clamp holds a jumper in a direction
    /// fixed to the structure (decided 2026-11-14): level and towards the
    /// jumper's other end by default; its exit angle and direction when
    /// given (structure axes); no post: none.
    #[test]
    fn a_post_holds_the_jumper_in_a_fixed_direction() {
        let mut line = crate::tests::example();
        let t = line.structures[1].clone();
        let (a, w) = (t.points[0].clone(), t.wires[0].clone());
        let s = &mut line.structures[1];
        s.strings.retain(|x| x.wire != w.label && x.top != w.label);
        s.strings.push(crate::InsulatorString {
            label: "POST".into(),
            top: a.label.clone(),
            wire: w.label.clone(),
            length: 1.5,
            angle_deg: 180.0,
            post: true,
            ..Default::default()
        });
        let at = SectionPoint::new(t.id.clone(), w.set.unwrap());
        let other = SectionPoint::new(line.structures[2].id.clone(), 1);
        let d = post_direction(&line, &at, Some(&other)).expect("a post there");
        assert!(d.z.abs() < 1e-12 && (d.norm() - 1.0).abs() < 1e-12);
        let s = &mut line.structures[1];
        s.strings.last_mut().unwrap().exit_angle_deg = Some(30.0);
        s.strings.last_mut().unwrap().exit_direction_deg = Some(90.0);
        let o = s.orientation_deg;
        let d = post_direction(&line, &at, None).unwrap();
        let right = crate::links::from_structure_axes(o, [1.0, 0.0, 0.0]);
        let want = Vector3::new(right[0], right[1], 0.0) * 30f64.to_radians().cos()
            + Vector3::z() * 30f64.to_radians().sin();
        assert!((d - want).norm() < 1e-12, "{d:?} {want:?}");
        let plain = SectionPoint::new(line.structures[2].id.clone(), 1);
        assert!(post_direction(&line, &plain, None).is_none());
    }
}
