// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A line's section made into a chain: from the program's own solves with
//! the ice and after it, nothing of them changed.
//!
//! - The wire's bars start where the solve with the ice puts them, each
//!   with the pull it has there; its unstretched length follows from the
//!   wire's law. The chain at rest must hang where that solve does.
//! - Each string is one bar between its ends, half its weight at each end;
//!   a dead end's strings swing like the others.
//! - What else hangs on a clamp (a jumper, a counterweight) is what the
//!   solve needs there for its balance: a steady force, and its weight's
//!   mass.
//! - A point on a span with an object (a marker ball, a weight, a damper)
//!   puts its weight, its wind and its mass on the two masses beside it, by
//!   the lever: each hangs where the wire with the object there hangs.
//! - After the drop the spans named carry the load of the solve after it.

use ohl_cables::Cable;
use ohl_cables::mechanics::{MaterialState, Mechanics};
use ohl_core::budget::Budget;
use ohl_core::units::{Force, STANDARD_GRAVITY, Temperature};
use ohl_line::condition::{Calculation, Condition, Method};
use ohl_line::solve::{
    SectionShape, SpanCases, final_state, solve_section_span_cases, strung_cable,
};
use ohl_line::{Line, Section};
use ohl_weather::WeatherCase;

use crate::chain::{Bar, Chain, Node, V3, dot, norm, sub};
use crate::follow::{FIRST_BARS, MOST_BARS, NoResult, Ready};
use crate::jump::Options;
use crate::law::Law;

/// How far the chain at rest may hang from the program's solve, as a share
/// of the span's sag.
pub const START_OFF: f64 = 1e-3;

/// The same in metres, for spans almost without sag.
const START_OFF_M: f64 = 1e-3;

/// What the wire does when stretched.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stretch {
    /// As the wire is in the program: its curves where it has some (up the
    /// initial curve above the pull it has carried, down its final modulus),
    /// and its outer strands pushed as far as its bimetallic model lets
    /// them.
    #[default]
    AsSolved,
    /// Outer strands that go slack and carry no push: below the knee point
    /// the core alone.
    OuterSlack,
    /// One straight line: the final modulus of the whole wire.
    FinalModulus,
}

/// What the ice on the objects of a span that sheds does (marker balls,
/// weights, dampers).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ObjectIce {
    /// It falls with the wire's.
    #[default]
    Falls,
    /// It stays on them.
    Stays,
}

/// A string as a bar.
#[derive(Debug, Clone, PartialEq)]
struct StringBar {
    label: String,
    top: End,
    bottom: End,
    length: f64,
    law: Law,
    dead_end: bool,
}

/// An end of a string.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    /// On the structure.
    Held(V3),
    /// A moving wire point, by its place in [`Hold::moving`].
    Moving(usize),
}

/// What holds the wire at one point of the section.
#[derive(Debug, Clone, PartialEq)]
struct Hold {
    structure: String,
    /// The moving wire points: place, steady force, mass. The clamp last.
    /// None: the clamp is on the structure.
    moving: Vec<(V3, V3, f64)>,
    strings: Vec<StringBar>,
    clamp: V3,
}

/// One span, per subconductor.
#[derive(Debug, Clone, PartialEq)]
struct Wire {
    /// The wire with its ice, evenly spaced along each of its pieces.
    points: Vec<V3>,
    /// Where its pieces begin (from one point with an object to the next):
    /// the place in `points`, and the share of the wire.
    pieces: Vec<(usize, f64)>,
    /// The objects on it.
    objects: Vec<Object>,
    /// Its pull on its first clamp, N.
    first: V3,
    /// The wire's own load with the ice, N.
    iced: V3,
    /// The wire's own load after the drop, N.
    after: V3,
    /// Its mass after the drop, kg.
    mass: f64,
    law: Law,
    sag: f64,
    shed: bool,
}

/// An object on a span, per subconductor.
#[derive(Debug, Clone, PartialEq)]
struct Object {
    /// The share of the wire it is at.
    at: f64,
    /// Its force on the wire with the ice, N.
    iced: V3,
    /// Its force on the wire after the drop, N.
    after: V3,
    /// The same if its ice falls, as in the solve after the drop.
    fallen: V3,
    /// Its mass after the drop, kg.
    mass: f64,
}

impl Wire {
    /// The load of the wire and of what is on it, N: with the ice, after
    /// the drop.
    fn whole(&self) -> [V3; 2] {
        self.objects
            .iter()
            .fold([self.iced, self.after], |[i, a], o| {
                [add(i, o.iced), add(a, o.after)]
            })
    }

    /// The place a share `t` along it.
    fn along(&self, t: f64) -> V3 {
        let k = self.pieces.iter().rposition(|p| p.1 <= t).unwrap_or(0);
        let (first, from) = self.pieces[k];
        let (last, to) = self
            .pieces
            .get(k + 1)
            .copied()
            .unwrap_or((self.points.len() - 1, 1.0));
        along(&self.points[first..=last], (t - from) / (to - from))
    }
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// A section ready to be made into chains.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    id: String,
    /// Subconductors.
    bundle: f64,
    /// Taken off every place, so that no digits are lost.
    origin: V3,
    holds: Vec<Hold>,
    wires: Vec<Wire>,
    /// The solve with the ice.
    pub iced: SectionShape,
    /// The solve after the drop.
    pub after: SectionShape,
    /// The wire took a new permanent stretch under this ice, so it hangs
    /// lower after the drop than the solve after it says.
    pub stretched: bool,
    /// The wire has stress-strain curves.
    pub curved: bool,
    /// Objects on spans that shed carry ice of their own.
    pub iced_objects: bool,
}

/// Where things are in a chain made from a section.
#[derive(Debug, Clone, PartialEq)]
pub struct Places {
    /// The chain.
    pub ready: Ready,
    /// The nodes of each span, clamps included.
    pub spans: Vec<Vec<usize>>,
    /// The bars of each point's strings.
    pub strings: Vec<Vec<usize>>,
    /// The node of each clamp.
    pub clamps: Vec<usize>,
    /// Where the nodes hang at rest after the drop.
    pub rest: Vec<V3>,
}

fn refused<T>(section: &Section, why: &str, what: &str) -> Result<T, NoResult> {
    Err(NoResult::Refused(format!(
        "section {}: {why}. {what}",
        section.id
    )))
}

const SIMPLIFIED: &str = "Take the simplified method for this section";

/// What the section holds that this calculation does not take.
fn check(line: &Line, section: &Section, cable: &Cable) -> Result<(), NoResult> {
    if section.calculation.method() == Method::Rs {
        return refused(
            section,
            "it is calculated with the ruling span, which has no strings that swing",
            "Set it to finite elements (Sections table, Calculation)",
        );
    }
    if cable.is_gap() {
        return refused(
            section,
            "a gap-type conductor's aluminium and core move apart",
            SIMPLIFIED,
        );
    }
    if !section.spreads.is_empty() {
        return refused(
            section,
            "it has a load spread along a part of a span, which is not in this calculation yet",
            SIMPLIFIED,
        );
    }
    let taps = |end: &ohl_line::JumperEnd| {
        end.as_tap()
            .is_some_and(|t| matches!(t, ohl_line::Tap::Span(p) if p.section == section.id))
    };
    if line.jumpers.iter().any(|j| taps(&j.from) || taps(&j.to)) {
        return refused(
            section,
            "a jumper hangs on one of its spans, away from a structure, and that is not in this \
             calculation yet",
            SIMPLIFIED,
        );
    }
    let spaced = |s: &ohl_line::Spacer| s.a.section == section.id || s.b.section == section.id;
    if line.spacers.iter().any(spaced) {
        return refused(section, "a spacer ties it to another wire", SIMPLIFIED);
    }
    Ok(())
}

/// The material state the section is solved in, and the shape with the ice
/// in it (of `Max Sag`, the condition that sags more with the ice).
fn solved(
    line: &Line,
    section: &Section,
    own: &Cable,
    cable: &Cable,
    cases: &SpanCases,
    budget: &Budget,
) -> Result<(Section, MaterialState, SectionShape), NoResult> {
    let failed = |e: ohl_line::LineError| NoResult::Refused(e.to_string());
    let conditions = match section.calculation.condition() {
        Condition::MaxSag => vec![
            (Condition::Creep, line.condition_cases.creep.is_some()),
            (Condition::Load, !line.condition_cases.loads.is_empty()),
        ],
        c => vec![(c, true)],
    };
    let sag = |s: &SectionShape| s.spans.iter().map(|x| x.sag).fold(0.0, f64::max);
    let mut best: Option<(Section, MaterialState, SectionShape)> = None;
    for (condition, _) in conditions.into_iter().filter(|c| c.1) {
        let mut section = section.clone();
        section.calculation = Calculation::of(condition, Method::Fe);
        let shape =
            solve_section_span_cases(line, &section, cable, cases, budget).map_err(failed)?;
        if best.as_ref().is_some_and(|b| sag(&b.2) >= sag(&shape)) {
            continue;
        }
        let material = match condition {
            Condition::Initial => MaterialState::Initial,
            c => {
                final_state(line, &section, own, c, budget)
                    .map_err(failed)?
                    .material
            }
        };
        best = Some((section, material, shape));
    }
    match best {
        Some(b) => Ok(b),
        None => refused(
            section,
            "no weather case is given for its final condition",
            "Give one under Criteria › Creep-Stretch",
        ),
    }
}

/// The wire's law in one span: `state` and the permanent stretch that the
/// pull `mean` (N) with the ice leaves. With it, for a wire with
/// stress-strain curves: whether that is more than it had.
fn wire_law(
    wire: &Cable,
    state: &MaterialState,
    temperature: Temperature,
    mean: f64,
    most: f64,
    stretch: Stretch,
) -> Result<(Law, Option<bool>), String> {
    let mechanics = Mechanics::from_cable(wire).map_err(|e| e.to_string())?;
    let strength = wire.rated_tensile_strength.si();
    // Up to a pull no wire holds: straight on beyond.
    let up_to = if strength.is_finite() && strength > 0.0 {
        strength.max(2.0 * most)
    } else {
        4.0 * most
    };
    if stretch == Stretch::FinalModulus {
        return Ok((Law::straight(wire.axial_stiffness().si(), false), None));
    }
    let set = mechanics
        .permanent_set(Force::from_si(mean), temperature, &MaterialState::Initial)
        .map_err(|e| e.to_string())?;
    let zeros = |n: usize| vec![0.0; n];
    let (state, more) = match (state, set) {
        (state, MaterialState::Final { permanent: new }) => {
            let old = match state {
                MaterialState::Final { permanent } => permanent.clone(),
                _ => zeros(new.len()),
            };
            let more = new.iter().zip(&old).any(|(n, o)| *n > o + 1e-7);
            // On the initial curve: it leaves it down its final modulus.
            let initial = !matches!(state, MaterialState::Final { .. });
            let permanent = new
                .iter()
                .zip(&old)
                .map(|(&n, &o)| if initial { n } else { n.max(o) })
                .collect();
            let curved = new.iter().any(|n| n.abs() > 1e-9);
            (MaterialState::Final { permanent }, curved.then_some(more))
        }
        (state, _) => (state.clone(), None),
    };
    Ok((Law::of_wire(&mechanics, temperature, &state, up_to)?, more))
}

/// Solves `section` with the ice (`iced`) and after the drop (`after`), and
/// takes from both what its chains need. `cable`: the wire as in the
/// library. The two may differ in the ice of the spans that shed only.
/// Of `options`: what the wire does when stretched, and the objects' ice.
pub fn prepare(
    line: &Line,
    section: &Section,
    cable: &Cable,
    iced: &SpanCases,
    after: &SpanCases,
    options: &Options,
    budget: &Budget,
) -> Result<Prepared, NoResult> {
    let stretch = options.stretch;
    let alone = line.for_section_alone(section);
    let line = alone.as_deref().unwrap_or(line);
    let applied = line.bimetallic.apply(cable);
    let own: &Cable = &applied;
    check(line, section, own)?;
    let failed = |e: ohl_line::LineError| NoResult::Refused(e.to_string());
    let (solved_section, material, before) = solved(line, section, own, cable, iced, budget)?;
    let bare =
        solve_section_span_cases(line, &solved_section, cable, after, budget).map_err(failed)?;
    if !before.lifted.is_empty() || !bare.lifted.is_empty() {
        return refused(
            section,
            "the wire lifts one of its strings",
            "Hold the string down first (a counterweight, another structure height), then \
             calculate the jump",
        );
    }
    let wire = strung_cable(&solved_section, own).map_err(failed)?;
    let mut law_wire = wire.clone().into_owned();
    if stretch == Stretch::OuterSlack && law_wire.core.is_some() {
        law_wire.bimetallic_behavior = Some(ohl_cables::BimetallicBehavior::BirdCage);
        law_wire.max_virtual_compression = None;
    }
    let bundle = f64::from(section.bundle.max(1));
    let origin = before.clamps[0];
    let per = |f: V3| [f[0] / bundle, f[1] / bundle, f[2] / bundle];
    let (mut stretched, mut curved, mut iced_objects) = (false, false, false);
    let mut wires = Vec::with_capacity(before.spans.len());
    for (k, (s, b)) in before.spans.iter().zip(&bare.spans).enumerate() {
        let total = |s: &ohl_line::solve::SpanShape| {
            let [i, j] = s.end_pulls;
            per([i[0] + j[0], i[1] + j[1], i[2] + j[2]])
        };
        let first = per(s.end_pulls[0]);
        let (load, load_after) = (total(s), total(b));
        // The span's mean pull (at its middle).
        let middle = norm([
            first[0] - load[0] / 2.0,
            first[1] - load[1] / 2.0,
            first[2] - load[2] / 2.0,
        ]);
        let t = iced.of(k).temperature;
        if t != after.of(k).temperature {
            return refused(
                section,
                "the weather after the drop has another temperature",
                "Give the case after the drop the temperature of the case with the ice",
            );
        }
        let (law, more) = wire_law(&law_wire, &material, t, middle, s.max_tension, stretch)
            .map_err(|e| NoResult::Refused(format!("section {}: {e}", section.id)))?;
        stretched |= more == Some(true);
        curved |= more.is_some();
        let points: Vec<V3> = s.points.iter().map(|&q| sub(q, origin)).collect();
        let long: f64 = points.windows(2).map(|w| norm(sub(w[1], w[0]))).sum();
        let own_mass = wire.mass_per_length.si() * long / (1.0 + law.strain(middle).unwrap_or(0.0));
        let shed = iced.of(k) != after.of(k);
        let (pieces, objects) = objects(
            section,
            &wire,
            k,
            [iced.of(k), after.of(k)],
            shed && options.objects == ObjectIce::Stays,
            &before,
        )?;
        iced_objects |= shed && objects.iter().any(|o| o.ice);
        let objects: Vec<Object> = objects.into_iter().map(|o| o.object).collect();
        // What is left is the wire's own.
        let (load, load_after) = objects.iter().fold((load, load_after), |(i, a), o| {
            (sub(i, o.iced), sub(a, o.fallen))
        });
        wires.push(Wire {
            points,
            pieces,
            objects,
            first,
            iced: load,
            after: load_after,
            // What is left of the ice weighs too.
            mass: own_mass.max(-load_after[2] / STANDARD_GRAVITY),
            law,
            sag: s.sag,
            shed,
        });
    }
    let holds = (0..section.points.len())
        .map(|k| hold(line, section, &before, k, bundle, origin))
        .collect::<Result<_, _>>()?;
    Ok(Prepared {
        id: section.id.clone(),
        bundle,
        origin,
        holds,
        wires,
        iced: before,
        after: bare,
        stretched,
        curved,
        iced_objects,
    })
}

/// The first point and the way along the wire of each piece.
type Pieces = Vec<(usize, f64)>;

/// An object found on a span.
struct Found {
    object: Object,
    /// Its ice weighs something.
    ice: bool,
}

/// The pieces of span `k` between the points on it, and the objects at
/// them (`shape`: the solve with the ice; `cases`: the span's with the ice
/// and after the drop; `stays`: the objects keep their ice). An object at a
/// clamp is not one of them: the clamp holds it, as the solve does.
fn objects(
    section: &Section,
    wire: &Cable,
    k: usize,
    cases: [&WeatherCase; 2],
    stays: bool,
    shape: &SectionShape,
) -> Result<(Pieces, Vec<Found>), NoResult> {
    let points = &shape.spans[k].points;
    let mut sums = vec![0.0];
    for w in points.windows(2) {
        sums.push(sums[sums.len() - 1] + norm(sub(w[1], w[0])));
    }
    let last = points.len() - 1;
    let mut pieces = vec![(0, 0.0)];
    let mut out = Vec::new();
    let here = |c: &WeatherCase| {
        let c = c
            .with_wind_factor(section.wind_factor(k))
            .with_ice_factor(section.ice_factor(k));
        match section.case_span(k) {
            Some(x) => c
                .with_wind_factor(x.wind)
                .with_ice_load_factor(x.ice, wire.diameter),
            None => c,
        }
    };
    let [iced, bare] = cases.map(here);
    let kept = WeatherCase {
        ice_thickness: iced.ice_thickness,
        ice_load: iced.ice_load,
        ice_density: iced.ice_density,
        ..bare.clone()
    };
    let chord = sub(points[last], points[0]);
    let plan = chord[0].hypot(chord[1]);
    let ahead = [chord[0] / plan, chord[1] / plan, 0.0];
    let left = [-ahead[1], ahead[0], 0.0];
    let bundle = f64::from(section.bundle.max(1));
    for p in section.span_points.iter().filter(|p| p.span == k) {
        let place = shape.span_points.iter().find(|q| q.0 == p.label);
        let near = place.and_then(|(_, at)| {
            (0..=last)
                .map(|i| (i, norm(sub(points[i], *at))))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|n| n.1 < 1e-6)
        });
        let Some((i, _)) = near else {
            return Err(NoResult::NotProven(format!(
                "section {}: span {}: the point {} is not on the wire as solved. {SIMPLIFIED}, and \
                 tell us of it",
                section.id,
                k + 1,
                p.label
            )));
        };
        if i == 0 || i == last {
            continue;
        }
        let at = sums[i] / sums[last];
        if !pieces.iter().any(|p| p.0 == i) {
            pieces.push((i, at));
        }
        let Some(o) = &p.object else { continue };
        let force = |c: &WeatherCase| {
            let [down, across] = o.bundle_forces(c, wire.diameter.si(), section.bundle);
            if across != 0.0 && c.oblique().is_some() {
                return refused(
                    section,
                    &format!(
                        "the wind blows at an angle on the object at the point {}, and that is \
                         not in this calculation yet",
                        p.label
                    ),
                    SIMPLIFIED,
                );
            }
            let across = across * c.wind_from.to_left() - o.force_across;
            Ok([
                (left[0] * across + ahead[0] * o.force_along) / bundle,
                (left[1] * across + ahead[1] * o.force_along) / bundle,
                -down / bundle,
            ])
        };
        let (iced, fallen) = (force(&iced)?, force(&bare)?);
        let after = if stays { force(&kept)? } else { fallen };
        out.push(Found {
            object: Object {
                at,
                iced,
                after,
                fallen,
                mass: -after[2] / STANDARD_GRAVITY,
            },
            ice: iced[2] < fallen[2],
        });
    }
    pieces.sort_by_key(|p| p.0);
    Ok((pieces, out))
}

/// What holds the wire at point `k`.
fn hold(
    line: &Line,
    section: &Section,
    shape: &SectionShape,
    k: usize,
    bundle: f64,
    origin: V3,
) -> Result<Hold, NoResult> {
    let point = &section.points[k];
    let missing = || {
        NoResult::Refused(format!(
            "section {}: no wire point of set {} on structure {}",
            section.id, point.set, point.structure
        ))
    };
    let structure = line.structure(&point.structure).ok_or_else(missing)?;
    let wire = structure.wire_at_set(point.set).ok_or_else(missing)?;
    let at = format!("the wire is held at {} by", structure.id);
    if structure.any_post_at(&wire.label).is_some() {
        return refused(
            section,
            &format!("{at} a post insulator, which bends, and that is not in this calculation yet"),
            SIMPLIFIED,
        );
    }
    let clamp = sub(shape.clamps[k], origin);
    let mut out = Hold {
        structure: structure.id.clone(),
        moving: Vec::new(),
        strings: Vec::new(),
        clamp,
    };
    if shape.strings[k].is_empty() {
        return Ok(out);
    }
    // The moving wire points, the clamp last.
    let labels: Vec<&str> = shape.nodes[k]
        .iter()
        .map(|n| n.0.as_str())
        .filter(|l| *l != wire.label)
        .chain([wire.label.as_str()])
        .collect();
    let shared = structure
        .moving_component(&wire.label)
        .wires
        .iter()
        .any(|&w| {
            let w = &structure.wires[w];
            w.label != wire.label
                && w.set.is_some_and(|set| {
                    line.sections.iter().any(|s| {
                        s.points
                            .iter()
                            .any(|q| q.structure == structure.id && q.set == set)
                    })
                })
        });
    if shared {
        return refused(
            section,
            &format!("{at} strings that hold another wire too"),
            SIMPLIFIED,
        );
    }
    let mut mass = vec![0.0; labels.len()];
    // What the solve needs at each moving point for its balance.
    let mut force = vec![[0.0; 3]; labels.len()];
    let pull = shape.pulls[k];
    let last = labels.len() - 1;
    for a in 0..3 {
        force[last][a] -= pull[a] / bundle;
    }
    for s in &shape.strings[k] {
        let Some(given) = structure.string(&s.label) else {
            return Err(missing());
        };
        let end = |label: &str, at: V3| match labels.iter().position(|l| *l == label) {
            Some(n) => End::Moving(n),
            None => End::Held(sub(at, origin)),
        };
        let (top, bottom) = (end(&given.top, s.top), end(&given.wire, s.bottom));
        let d = sub(s.bottom, s.top);
        let l = norm(d);
        let pulls = s.force / bundle;
        for (e, sign) in [(top, 1.0), (bottom, -1.0)] {
            if let End::Moving(n) = e {
                mass[n] += given.weight / bundle / 2.0 / STANDARD_GRAVITY;
                for a in 0..3 {
                    force[n][a] -= sign * pulls * d[a] / l;
                }
            }
        }
        let stiffness = given.stiffness.unwrap_or(line.defaults.insulator_stiffness);
        let length = if s.slack || pulls == 0.0 {
            structure.string_length(given).unwrap_or(l)
        } else {
            l / (1.0 + pulls / stiffness)
        };
        out.strings.push(StringBar {
            label: s.label.clone(),
            top,
            bottom,
            length,
            law: Law::straight(stiffness, given.compression.is_some()),
            dead_end: s.strain,
        });
    }
    for (n, label) in labels.iter().enumerate() {
        let place = shape.nodes[k]
            .iter()
            .find(|q| q.0 == *label)
            .map_or(shape.clamps[k], |q| q.1);
        let mass = mass[n].max(-force[n][2] / STANDARD_GRAVITY);
        if n != last && mass <= 0.0 {
            return refused(
                section,
                &format!(
                    "the point {label} between strings of structure {} has no weight",
                    structure.id
                ),
                "Give these strings their weight (the structure's strings, or the insulator \
                 library)",
            );
        }
        out.moving.push((sub(place, origin), force[n], mass));
    }
    Ok(out)
}

impl Prepared {
    /// The spans that shed their ice.
    pub fn shed(&self) -> Vec<bool> {
        self.wires.iter().map(|w| w.shed).collect()
    }

    /// Subconductors of a phase.
    pub fn bundle(&self) -> f64 {
        self.bundle
    }

    /// The structure and the label of each string, and whether it is a dead
    /// end's, by point.
    pub fn strings(&self) -> Vec<Vec<(&str, &str, bool)>> {
        self.holds
            .iter()
            .map(|h| {
                h.strings
                    .iter()
                    .map(|s| (h.structure.as_str(), s.label.as_str(), s.dead_end))
                    .collect()
            })
            .collect()
    }

    /// `at` as the line gives places.
    pub fn place(&self, at: V3) -> V3 {
        [
            at[0] + self.origin[0],
            at[1] + self.origin[1],
            at[2] + self.origin[2],
        ]
    }

    /// A place of the line as the chains give places.
    pub(crate) fn back_in_place(&self, at: V3) -> V3 {
        sub(at, self.origin)
    }

    /// The slowest period of the wires and strings, s: a span swinging as a
    /// taut string, 2 L √(m / T), with the least pull it has at rest before
    /// or after the drop; a string's as a pendulum.
    pub fn period(&self) -> f64 {
        let span = |w: &Wire, load: V3, pull: f64| {
            let long: f64 = w.points.windows(2).map(|p| norm(sub(p[1], p[0]))).sum();
            2.0 * (long * norm(load) / STANDARD_GRAVITY / pull).sqrt()
        };
        let strings = self
            .holds
            .iter()
            .flat_map(|h| &h.strings)
            .map(|s| std::f64::consts::TAU * (s.length / STANDARD_GRAVITY).sqrt());
        self.wires
            .iter()
            .zip(self.iced.spans.iter().zip(&self.after.spans))
            .flat_map(|(w, (a, b))| {
                let [iced, after] = w.whole();
                [
                    span(w, iced, a.horizontal_tension),
                    span(w, after, b.horizontal_tension),
                ]
            })
            .chain(strings)
            .fold(0.0, f64::max)
    }

    /// The bars of each span with `bars` in the longest one: half as many,
    /// or a quarter, in the shorter ones that keep their ice.
    fn divided(&self, bars: usize) -> Vec<usize> {
        let long = |w: &Wire| norm(sub(w.points[w.points.len() - 1], w.points[0]));
        let longest = self.wires.iter().map(long).fold(0.0, f64::max);
        self.wires
            .iter()
            .map(|w| {
                let share = long(w) / longest;
                match share {
                    _ if w.shed => bars,
                    s if s <= 0.25 => bars / 4,
                    s if s <= 0.5 => bars / 2,
                    _ => bars,
                }
            })
            .collect()
    }

    /// The chain with `bars` in its longest span, hanging at rest with its
    /// ice, and ready to be let go. An error where it does not hang where
    /// the program's solve does. `held_ends`: the clamps of dead ends held
    /// where they are (to see what their swinging does).
    pub fn chain(&self, bars: usize, held_ends: bool, budget: &Budget) -> Result<Places, NoResult> {
        assert!(bars.is_power_of_two() && (FIRST_BARS..=MOST_BARS).contains(&bars));
        let mut chain = Chain::default();
        // What the ice adds to each node's load.
        let mut iced: Vec<V3> = Vec::new();
        let mut clamps = Vec::new();
        let mut spans: Vec<Vec<usize>> = Vec::new();
        let mut strings: Vec<Vec<usize>> = Vec::new();
        let mut wire_bars: Vec<Vec<usize>> = Vec::new();
        let mut tops: Vec<(usize, V3)> = Vec::new();
        let divided = self.divided(bars);
        for (k, hold) in self.holds.iter().enumerate() {
            let first = chain.nodes.len();
            for &(at, load, mass) in &hold.moving {
                chain.nodes.push(Node {
                    at,
                    mass,
                    load,
                    fixed: held_ends && hold.strings.iter().any(|s| s.dead_end),
                });
                iced.push([0.0; 3]);
            }
            if hold.moving.is_empty() {
                chain.nodes.push(Node {
                    at: hold.clamp,
                    mass: 0.0,
                    load: [0.0; 3],
                    fixed: true,
                });
                iced.push([0.0; 3]);
            }
            let clamp = chain.nodes.len() - 1;
            clamps.push(clamp);
            let mut of_point = Vec::new();
            for s in &hold.strings {
                let law = chain.laws.len();
                chain.laws.push(s.law.clone());
                let bar = chain.bars.len();
                let (mut i, mut j) = (usize::MAX, usize::MAX);
                for (end, n) in [(s.top, &mut i), (s.bottom, &mut j)] {
                    match end {
                        End::Moving(m) => *n = first + m,
                        End::Held(at) => tops.push((bar, at)),
                    }
                }
                chain.bars.push(Bar {
                    i,
                    j,
                    length: s.length,
                    law,
                });
                of_point.push(bar);
            }
            strings.push(of_point);
            let Some(w) = self.wires.get(k) else { break };
            let n = divided[k];
            let law = chain.laws.len();
            chain.laws.push(w.law.clone());
            let share = |f: V3, s: f64| [f[0] * s, f[1] * s, f[2] * s];
            let each = 1.0 / n as f64;
            let after = share(w.after, each);
            let ice = share(sub(w.iced, w.after), each);
            let mut nodes = vec![clamp];
            let mut of_span = Vec::new();
            let half = |chain: &mut Chain, iced: &mut Vec<V3>, n: usize| {
                for a in 0..3 {
                    chain.nodes[n].load[a] += after[a] / 2.0;
                    iced[n][a] += ice[a] / 2.0;
                }
                chain.nodes[n].mass += w.mass * each / 2.0;
            };
            half(&mut chain, &mut iced, clamp);
            // The clamp at its end comes after the wire: its first node is
            // the first free one of the next hold.
            for b in 0..n {
                let here = w.along(b as f64 * each);
                let there = w.along((b + 1) as f64 * each);
                let gone = (b as f64 + 0.5) * each;
                let mut pull = [
                    w.first[0] - w.iced[0] * gone,
                    w.first[1] - w.iced[1] * gone,
                    w.first[2] - w.iced[2] * gone,
                ];
                for o in &w.objects {
                    let (at, there) = beside(o.at, n);
                    let before = match at.cmp(&b) {
                        std::cmp::Ordering::Less => 1.0,
                        std::cmp::Ordering::Equal => 1.0 - there,
                        std::cmp::Ordering::Greater => 0.0,
                    };
                    pull = sub(pull, share(o.iced, before));
                }
                let pull = norm(pull);
                let strain = w.law.strain(pull).ok_or_else(|| {
                    NoResult::Refused(format!(
                        "section {}: the wire's stress-strain curve does not reach {:.1} kN",
                        self.id,
                        pull / 1000.0
                    ))
                })?;
                let i = *nodes.last().expect("the clamp");
                let j = if b + 1 == n {
                    chain.nodes.len() + self.holds[k + 1].moving.len().max(1) - 1
                } else {
                    chain.nodes.push(Node {
                        at: there,
                        mass: w.mass * each,
                        load: after,
                        fixed: false,
                    });
                    iced.push(ice);
                    chain.nodes.len() - 1
                };
                of_span.push(chain.bars.len());
                chain.bars.push(Bar {
                    i,
                    j,
                    length: norm(sub(there, here)) / (1.0 + strain),
                    law,
                });
                nodes.push(j);
            }
            wire_bars.push(of_span);
            spans.push(nodes);
        }
        // The far half of each span's last bar, on the clamp it ends at.
        for (k, w) in self.wires.iter().enumerate() {
            let each = 1.0 / divided[k] as f64;
            let n = clamps[k + 1];
            let node = &mut chain.nodes[n];
            for (a, ice) in iced[n].iter_mut().enumerate() {
                node.load[a] += w.after[a] * each / 2.0;
                *ice += (w.iced[a] - w.after[a]) * each / 2.0;
            }
            node.mass += w.mass * each / 2.0;
            for o in &w.objects {
                let (at, there) = beside(o.at, divided[k]);
                for (n, part) in [(spans[k][at], 1.0 - there), (spans[k][at + 1], there)] {
                    let node = &mut chain.nodes[n];
                    for (a, ice) in iced[n].iter_mut().enumerate() {
                        node.load[a] += o.after[a] * part;
                        *ice += (o.iced[a] - o.after[a]) * part;
                    }
                    node.mass += o.mass * part;
                }
            }
        }
        // The strings' ends on the structure, last in the list.
        for (bar, at) in tops {
            let n = chain.nodes.len();
            chain.nodes.push(Node {
                at,
                mass: 0.0,
                load: [0.0; 3],
                fixed: true,
            });
            iced.push([0.0; 3]);
            let b = &mut chain.bars[bar];
            if b.i == usize::MAX { b.i = n } else { b.j = n }
        }
        // At rest with the ice.
        let mut before = chain.clone();
        for (n, ice) in before.nodes.iter_mut().zip(&iced) {
            for (load, ice) in n.load.iter_mut().zip(ice) {
                *load += ice;
            }
        }
        let start = before.at_rest(budget)?;
        for (k, (nodes, w)) in spans.iter().zip(&self.wires).enumerate() {
            let off = nodes
                .iter()
                .map(|&n| norm(sub(start[n], before.nodes[n].at)))
                .fold(0.0, f64::max);
            if off > (START_OFF * w.sag).max(START_OFF_M) {
                return Err(NoResult::NotProven(format!(
                    "section {}: span {}: at rest with its ice the wire of this calculation hangs \
                     {:.1} cm from the line's own ({:.2} m of sag; 0.1 % allowed). {SIMPLIFIED}, \
                     and tell us of it",
                    self.id,
                    k + 1,
                    100.0 * off,
                    w.sag
                )));
            }
        }
        for (n, &at) in chain.nodes.iter_mut().zip(&start) {
            n.at = at;
        }
        let rest = chain.at_rest(budget)?;
        let mut pulls = wire_bars;
        pulls.extend(strings.iter().flatten().map(|&b| vec![b]));
        let ready = Ready {
            chain,
            start,
            rises: spans.clone(),
            pulls,
            period: self.period(),
        };
        Ok(Places {
            ready,
            spans,
            strings,
            clamps,
            rest,
        })
    }

    /// How far the chain at rest after the drop hangs from the program's
    /// solve after it, m, by span: the largest distance of its nodes from
    /// that wire.
    pub fn rest_off(&self, places: &Places) -> Vec<f64> {
        places
            .spans
            .iter()
            .zip(&self.after.spans)
            .map(|(nodes, s)| {
                let wire: Vec<V3> = s.points.iter().map(|&q| sub(q, self.origin)).collect();
                nodes
                    .iter()
                    .map(|&n| {
                        wire.windows(2)
                            .map(|w| from_segment(places.rest[n], w[0], w[1]))
                            .fold(f64::INFINITY, f64::min)
                    })
                    .fold(0.0, f64::max)
            })
            .collect()
    }
}

/// The bar of `n` a share `t` of the wire is on, and the share of the bar:
/// what hangs there is held by the bar's two ends by the lever, so that
/// they hang where the wire with that weight does.
fn beside(t: f64, n: usize) -> (usize, f64) {
    let x = t * n as f64;
    let bar = (x.floor() as usize).min(n - 1);
    (bar, x - bar as f64)
}

/// The distance of `p` from the segment `a`–`b`.
fn from_segment(p: V3, a: V3, b: V3) -> f64 {
    let (d, q) = (sub(b, a), sub(p, a));
    let t = (dot(q, d) / dot(d, d)).clamp(0.0, 1.0);
    norm([q[0] - t * d[0], q[1] - t * d[1], q[2] - t * d[2]])
}

/// The place a share `t` along a wire given by points at even shares, by
/// the cubic through the four nearest ones (a point itself where `t` is on
/// one).
fn along(points: &[V3], t: f64) -> V3 {
    let last = points.len() - 1;
    let x = t * last as f64;
    let near = x.round();
    if (x - near).abs() < 1e-9 || last < 3 {
        return points[near as usize];
    }
    let from = (x.floor() as usize).saturating_sub(1).min(last - 3);
    let u = x - from as f64;
    let mut out = [0.0; 3];
    for i in 0..4 {
        let share: f64 = (0..4)
            .filter(|&j| j != i)
            .map(|j| (u - j as f64) / (i as f64 - j as f64))
            .product();
        for (o, p) in out.iter_mut().zip(&points[from + i]) {
            *o += share * p;
        }
    }
    out
}
