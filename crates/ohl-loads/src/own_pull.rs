// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jumpers whose **own pull is missing** in the loads at their ends
//! (2026-12-29).
//!
//! With the estimate ([`JumperLoads::Estimate`], the default) a jumper's end
//! holds its share of the jumper's weight, ice and wind. The wire itself pulls
//! between its ends besides, and one hardly longer than its ends are apart
//! pulls many times harder than it weighs. The solve of the sections puts that
//! pull on their clamps only where a jumper is **taut** (its ends at least as
//! far apart as it is long) between two of them
//! ([`ohl_line::solve::pulls_when_taut`]). It is missing
//!
//! - where **no section ends**: on a fixed or a braced post, on a point fixed to
//!   the structure, on a string of the jumper alone. (Not where its other end
//!   has it: on a post that turns with its jumpers, on a span whose loop is
//!   solved with it, taut on a section's clamp. Then the loads have it at both,
//!   [`ohl_line::jumper::EndLoads::rests`].)
//! - on a section's clamp, of a jumper that is not taut. Where that clamp hangs
//!   on strings, [`crate::jumper_notes::estimate_note`] names it; here only if
//!   the pull is a large one ([`OwnPull`]), as of a jumper nearly taut.
//!
//! A riser (given by its tension) has its own pull always, and a rigid jumper
//! has none. [`note`] names them; no number is changed by it.

use std::collections::{BTreeMap, HashMap, HashSet};

use ohl_line::jumper::JumperShape;
use ohl_line::parameters::ParameterSets;
use ohl_line::solve::SectionShape;
use ohl_line::{Jumper, JumperEnd, JumperLoads, Line, SectionPoint, Tap, TapLoads};
use ohl_weather::WeatherCase;

use crate::CaseLoads;
use crate::jumper_notes::{OWN_PULL, hangs, list};

/// How [`note`] begins.
pub const MISSING: &str = "NOT ON THE SAFE SIDE for the loads at the ends of the jumpers below";

/// The least missing force that is said, N. (It must be more than the whole
/// estimate at that end too: a long, heavy jumper hanging freely is not
/// nearly taut.)
const SAID_FROM: f64 = 1000.0;

/// How much longer than its ends are apart a jumper between two sections'
/// clamps is looked at, as a share. (A usual one is a tenth longer or more.)
const NEARLY: f64 = 0.05;

/// What of a jumper's end its load is missing its own pull at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    /// No section ends there.
    Alone,
    /// A section's clamp fixed to the structure, or on a fixed post.
    Fixed,
    /// A section's clamp hanging on strings.
    Hanging,
}

/// An end of a jumper whose load is estimated.
struct End<'a> {
    point: &'a SectionPoint,
    at: At,
}

/// The jumpers of `line` whose load is estimated, each with its ends where the
/// own pull is missing. Not one with its own pull at an end (on a post that turns
/// with its jumpers, on a span with the full loop): the other end has what is
/// missing then ([`ohl_line::jumper::EndLoads::rests`]). Of the jumpers `on` holds
/// for (their numbers).
fn estimated<'a>(
    line: &'a Line,
    on: &dyn Fn(usize) -> bool,
) -> Vec<(usize, &'a Jumper, Vec<End<'a>>)> {
    let mut out = Vec::new();
    let jumpers = (line.jumpers.iter().enumerate())
        .filter(|(k, j)| j.tension.is_none() && !j.rigid && on(*k));
    let mut jumpers = jumpers.peekable();
    if line.solver.jumper_loads != JumperLoads::Estimate || jumpers.peek().is_none() {
        return out;
    }
    let held: HashSet<&SectionPoint> = line.sections.iter().flat_map(|s| &s.points).collect();
    // The posts that turn with their jumpers take their own pull.
    let (turning, _) = ohl_line::post::jumper_pivots(line);
    // (By id, a country-size line walked once.)
    let mut by_id = HashMap::new();
    for s in &line.structures {
        by_id.entry(s.id.as_str()).or_insert(s);
    }
    let has_it = |e: &JumperEnd| match e {
        JumperEnd::Wire(p) => !held.contains(p) && turning.iter().any(|t| t.point == *p),
        JumperEnd::Tap { tap: Tap::Span(_) } => line.solver.taps == TapLoads::Loop,
        JumperEnd::Tap { .. } => false,
    };
    for (number, jumper) in jumpers.filter(|(_, j)| !has_it(&j.from) && !has_it(&j.to)) {
        let ends = [&jumper.from, &jumper.to].into_iter().filter_map(|e| {
            let point = e.point()?;
            let structure = *by_id.get(point.structure.as_str())?;
            let wire = structure.wire_at_set(point.set)?;
            let at = match held.contains(point) {
                false => At::Alone,
                true if hangs(structure, &wire.label) => At::Hanging,
                true => At::Fixed,
            };
            Some(End { point, at })
        });
        let ends: Vec<End> = ends.collect();
        if !ends.is_empty() {
            out.push((number, jumper, ends));
        }
    }
    out
}

/// What is missing at an end of a jumper.
#[derive(Debug, Clone, PartialEq)]
struct Size {
    /// The force missing, N.
    missing: f64,
    /// The wire between the ends in that case, m.
    length: f64,
    /// The case.
    case: String,
}

/// Jumpers solved already (by their number), each under the first set it may be
/// under ([`crate::jumper_sets`]).
pub(crate) type Known = BTreeMap<usize, Result<JumperShape, String>>;

/// The size of what is missing at the ends of the jumpers where it is much
/// (from 1 kN on), the largest over the cases added, and why a jumper has none.
/// By structure and jumper.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnPull {
    sizes: BTreeMap<(String, String), Size>,
    /// Why no size is given, and the first case that is so in.
    without: BTreeMap<(String, String), (String, String)>,
}

impl OwnPull {
    /// The jumpers of `line` in one solve of its sections (`shapes`) in weather
    /// `w`, named `case`. A jumper between routes of different parameters under
    /// every set it may be under ([`crate::jumper_sets`]) that takes the
    /// estimate, the largest kept.
    ///
    /// The jumper is solved between its ends as they are in `shapes`: what it
    /// puts on them, less half its load (the estimate). A plain catenary is not
    /// enough: 3.36 m of Drake between ends 3.354 m apart pulls 0.26 kN as one,
    /// and 22.5 kN by its bending in the clamps. Where the ends hang on strings
    /// they give way to it, so with the own pull it is less than said here. No
    /// size but why: a jumper that does not solve, one whose solution is no real
    /// wire ([`crate::implausible`]) and one that pulls harder than its wire's
    /// rated strength.
    ///
    /// Expected cost: one walk through the sections and the jumpers; one jumper
    /// solve (some ms, side by side on the cores) for each that ends where no
    /// section does, and for each other one at most 5 % longer than its ends
    /// are apart. Several parameter sets: that for each.
    pub fn add<'a>(
        &mut self,
        line: &Line,
        library: &ohl_cables::Library,
        w: &WeatherCase,
        case: &str,
        shapes: impl Iterator<Item = &'a SectionShape> + Clone,
    ) {
        self.add_with(line, library, w, case, shapes, &Known::new());
    }

    /// [`OwnPull::add`], the jumpers in `known` not solved again.
    pub(crate) fn add_with<'a>(
        &mut self,
        line: &Line,
        library: &ohl_cables::Library,
        w: &WeatherCase,
        case: &str,
        shapes: impl Iterator<Item = &'a SectionShape> + Clone,
        known: &Known,
    ) {
        if line.jumpers.is_empty() {
            return;
        }
        let sets = (line.has_route_parameters())
            .then(|| line.parameter_sets())
            .filter(|s: &ParameterSets| !s.is_trivial());
        let Some(sets) = sets else {
            let known = |k| known.get(&k);
            return self.add_under(line, &|_| true, library, w, case, shapes, &known);
        };
        let own = crate::jumper_sets::of(line, &sets);
        for (i, set) in sets.sets.iter().enumerate() {
            if set.0.solver.jumper_loads != JumperLoads::Estimate {
                continue;
            }
            let on: Vec<usize> = (own.iter().enumerate())
                .filter(|(_, own)| own.contains(&i))
                .map(|(k, _)| k)
                .collect();
            if on.is_empty() {
                continue;
            }
            let under = crate::jumper_sets::under_set(line, &sets, i, &on);
            let takes = |k: usize| on.binary_search(&k).is_ok();
            let known = |k: usize| known.get(&k).filter(|_| own[k][0] == i);
            self.add_under(&under, &takes, library, w, case, shapes.clone(), &known);
        }
    }

    /// [`OwnPull::add`] of the jumpers `on` holds for (their numbers), under
    /// the parameters of `line`; `known` of those solved under them already.
    #[allow(clippy::too_many_arguments)]
    fn add_under<'a, 'k>(
        &mut self,
        line: &Line,
        on: &dyn Fn(usize) -> bool,
        library: &ohl_cables::Library,
        w: &WeatherCase,
        case: &str,
        shapes: impl Iterator<Item = &'a SectionShape> + Clone,
        known: &dyn Fn(usize) -> Option<&'k Result<JumperShape, String>>,
    ) {
        let solved_as = shapes.clone();
        let mut jumpers = estimated(line, on);
        if jumpers.is_empty() {
            return;
        }
        // Where the clamps are: strings are drawn hanging down, and a strain
        // string's clamp is up to its length from there.
        let mut sections = HashMap::new();
        for s in &line.sections {
            sections.entry(s.id.as_str()).or_insert(s);
        }
        let mut clamps: HashMap<&SectionPoint, [f64; 3]> = HashMap::new();
        for shape in shapes.clone() {
            if let Some(section) = sections.get(shape.section.as_str()) {
                for (p, at) in section.points.iter().zip(&shape.clamps) {
                    clamps.entry(p).or_insert(*at);
                }
            }
        }
        let place = |end: &JumperEnd| {
            let solved = end.point().and_then(|p| clamps.get(p)).copied();
            solved.or_else(|| ohl_line::jumper::approximate_end(line, end, 0))
        };
        jumpers.retain(|(_, j, ends)| {
            ends.iter().any(|e| e.at == At::Alone)
                || (place(&j.from).zip(place(&j.to))).is_some_and(|(a, b)| nearly(j, a, b))
        });
        if jumpers.is_empty() {
            return;
        }
        // Those not solved yet, side by side, on the sections at their ends.
        let mut solved: BTreeMap<usize, Result<JumperShape, String>> = BTreeMap::new();
        let left: Vec<usize> = (jumpers.iter())
            .map(|(k, _, _)| *k)
            .filter(|k| known(*k).is_none())
            .collect();
        if !left.is_empty() {
            let mut beside = HashSet::new();
            for &k in &left {
                for end in [&line.jumpers[k].from, &line.jumpers[k].to] {
                    match end {
                        JumperEnd::Wire(p) => {
                            beside.extend(line.sections_at_point(p).map(|s| &*s.id));
                        }
                        JumperEnd::Tap { tap } => {
                            beside.extend(line.tap_section(tap, 0).map(|s| &*s.id));
                        }
                    }
                }
            }
            let shapes: Vec<SectionShape> = shapes
                .filter(|s| beside.contains(s.section.as_str()))
                .cloned()
                .collect();
            let one = |k: usize| {
                let jumper = &line.jumpers[k];
                ohl_line::jumper::solve_one_jumper(line, library, w, &shapes, jumper)
                    .map_err(|e| e.to_string())
            };
            let threads = ohl_core::parallel::count();
            let shapes = ohl_line::lookups::indexed(line, Some(library), || {
                crate::jumper_sets::side_by_side(&left, threads, one)
            });
            solved.extend(left.into_iter().zip(shapes));
        }
        let pulls = std::cell::OnceCell::new();
        for (k, jumper, ends) in &jumpers {
            let Some(cable) = library.get(&jumper.cable) else {
                continue;
            };
            let Some(shape) = known(*k).or_else(|| solved.get(k)) else {
                continue;
            };
            let why = match shape {
                Ok(s) => crate::implausible::jumper(s),
                Err(e) => Some(e.clone()),
            };
            for end in ends {
                let key = (end.point.structure.clone(), jumper.id.clone());
                let s = match (&why, shape) {
                    (None, Ok(s)) => s,
                    (why, _) => {
                        self.put_without(key, why.clone().unwrap_or_default(), case);
                        continue;
                    }
                };
                // A taut jumper's pull is on the sections' clamps already where
                // they were solved with it, and at its other end.
                if s.taut
                    && ends.iter().any(|e| e.at != At::Alone)
                    && *pulls
                        .get_or_init(|| ohl_line::solve::pulls_when_taut(line, solved_as.clone()))
                {
                    continue;
                }
                let at = usize::from(jumper.from.point() != Some(end.point));
                match missing(line, jumper, cable, w, s, at) {
                    Ok(Some(missing)) => {
                        let size = Size {
                            missing,
                            length: s.unstressed_length,
                            case: case.to_owned(),
                        };
                        self.put(key, size);
                    }
                    Ok(None) => {}
                    Err(why) => self.put_without(key, why, case),
                }
            }
        }
    }

    fn put(&mut self, key: (String, String), size: Size) {
        match self.sizes.get_mut(&key) {
            Some(s) if s.missing >= size.missing => {}
            Some(s) => *s = size,
            None => {
                self.sizes.insert(key, size);
            }
        }
    }

    fn put_without(&mut self, key: (String, String), why: String, case: &str) {
        (self.without.entry(key)).or_insert_with(|| (why, case.to_owned()));
    }

    /// Those of another solve too.
    pub fn merge(&mut self, other: &Self) {
        for (key, size) in &other.sizes {
            self.put(key.clone(), size.clone());
        }
        for (key, (why, case)) in &other.without {
            self.put_without(key.clone(), why.clone(), case);
        }
    }

    /// Only those on the structures `keep` holds for.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.sizes.retain(|(structure, _), _| keep(structure));
        self.without.retain(|(structure, _), _| keep(structure));
    }
}

/// The force missing at end `k` of `jumper`, solved as `shape` in weather `w`,
/// N: what it puts there less half its load. None: not much. Err: why it is
/// given none, for a wire pulled harder than it holds.
fn missing(
    line: &Line,
    jumper: &Jumper,
    cable: &ohl_cables::Cable,
    w: &WeatherCase,
    shape: &JumperShape,
    k: usize,
) -> Result<Option<f64>, String> {
    let half = half_load(line, jumper, cable, w, shape.unstressed_length);
    let f = shape.end_forces[k];
    // (The wind's half can be on either side: the size is not much of one where
    // that matters.)
    let missing = (f[0].hypot(f[1]) - half[0]).hypot(f[2] + half[1]);
    if missing < SAID_FROM || missing <= half[0].hypot(half[1]) {
        return Ok(None);
    }
    let wires = f64::from(line.jumper_bundle(jumper).count.max(1));
    let holds = cable.rated_tensile_strength.si();
    let pull = f.iter().map(|c| c * c).sum::<f64>().sqrt() / wires;
    if pull.is_nan() || (holds > 0.0 && pull > holds) {
        return Err(format!(
            "it would pull harder than its wire's rated strength, {:.0} kN. Look at its length first",
            holds / 1000.0
        ));
    }
    Ok(Some(missing))
}

/// Whether `jumper` is at most [`NEARLY`] longer than its ends `a` and `b` are
/// apart.
fn nearly(jumper: &Jumper, a: [f64; 3], b: [f64; 3]) -> bool {
    let apart = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    match (jumper.length, jumper.sag) {
        (Some(l), _) => l <= apart * (1.0 + NEARLY),
        // (L ≈ c + 8 s²/3c.)
        (None, Some(s)) => 8.0 * s * s <= 3.0 * apart * apart * NEARLY,
        (None, None) => false,
    }
}

/// Half the load of the bundle of `jumper`, `length` m long, in weather `w`:
/// across and down, N. Its supports and what hangs on it are left out (small
/// beside what is said).
fn half_load(
    line: &Line,
    jumper: &Jumper,
    cable: &ohl_cables::Cable,
    w: &WeatherCase,
    length: f64,
) -> [f64; 2] {
    let mut w = (w.with_wind_factor(line.jumper_wind_factor(jumper)))
        .with_ice_factor(line.jumper_local_ice_factor(jumper));
    if let Some((ice, _)) = line.jumper_case_factors(jumper) {
        w = w.with_ice_load_factor(ice, cable.diameter);
    }
    let cable = ohl_line::jumper::cut_cable(cable, jumper);
    let load = w.wire_load(cable.diameter, cable.weight());
    let half = length * f64::from(line.jumper_bundle(jumper).count.max(1)) / 2.0;
    [load.horizontal.si(), load.vertical.si()].map(|q| q * half)
}

/// The jumpers whose own pull is missing in the loads of the structures `at`
/// holds for, NOT ON THE SAFE SIDE, in one note, those where it is much with its
/// size (`sizes`). None: no such jumper, or the line takes the jumpers' own
/// pull. With parameters per route: the jumpers on routes that take the
/// estimate.
///
/// Expected cost: one walk through the sections and the jumpers.
pub fn note(line: &Line, sizes: &OwnPull, at: &dyn Fn(&str) -> bool) -> Option<String> {
    let line = &*crate::jumper_sets::with_loads(line, JumperLoads::Estimate)?;
    // The largest first, one per jumper.
    let mut sized: Vec<(&str, &Size)> = (sizes.sizes.iter())
        .filter(|((structure, _), _)| at(structure))
        .map(|((_, jumper), size)| (jumper.as_str(), size))
        .collect();
    sized.sort_by(|a, b| (b.1.missing.total_cmp(&a.1.missing)).then(a.0.cmp(b.0)));
    let mut said = HashSet::new();
    sized.retain(|(id, _)| said.insert(*id));
    // Those without a size, and why: together where it is the same.
    let mut whys: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    let mut told = HashSet::new();
    for ((structure, jumper), (why, case)) in &sizes.without {
        if at(structure) && told.insert(jumper.as_str()) {
            let same = whys.entry((case, why)).or_default();
            same.push(jumper.clone());
        }
    }
    let without: Vec<String> = (whys.into_iter())
        .map(|((case, why), names)| format!("{} (in \"{case}\": {why})", list(names)))
        .collect();
    said.extend(told);
    let others: Vec<String> = (estimated(line, &|_| true).iter())
        .filter(|(_, j, _)| !said.contains(j.id.as_str()))
        .filter(|(_, _, ends)| {
            (ends.iter()).any(|e| e.at != At::Hanging && at(e.point.structure.as_str()))
        })
        .map(|(_, j, _)| j.id.clone())
        .collect();
    let mut named = Vec::new();
    if !sized.is_empty() {
        let one = |(id, s): (&str, &Size)| {
            format!(
                "{id}: {:.1} kN ({:.3} m of wire, in \"{}\")",
                s.missing / 1000.0,
                s.length,
                s.case
            )
        };
        named.push(format!(
            "Missing at an end, with the ends where they are (less where they give way): {}",
            list(sized.into_iter().map(one).collect())
        ));
    }
    if !without.is_empty() {
        named.push(format!("Without a size: {}", list(without)));
    }
    if !others.is_empty() {
        let more = if named.is_empty() { "" } else { "Also: " };
        named.push(format!("{more}{}", list(others)));
    }
    (!named.is_empty()).then(|| {
        format!(
            "{MISSING}: estimated, each end with its share of the jumper's weight, ice and wind \
             alone. Left out: the wire's own pull between its ends and its bending at the clamps. \
             Unsafe: the structure, its foundation, and the posts and strings there carry more \
             than computed; a wire hardly longer than its ends are apart pulls many times harder \
             than it weighs. Safe: {OWN_PULL}. {}",
            named.join(". ")
        )
    })
}

/// Whether `text` is a [`note`].
pub fn is_note(text: &str) -> bool {
    text.starts_with(MISSING)
}

/// Says it in every case of `cases` in the same words, with the largest sizes
/// of all of them ([`CaseLoads::own_pull`]); what an earlier run over fewer
/// cases said is replaced.
pub fn say<'a>(line: &Line, cases: impl Iterator<Item = &'a mut CaseLoads>) {
    let cases: Vec<&mut CaseLoads> = cases.collect();
    let mut all = OwnPull::default();
    for c in &cases {
        all.merge(&c.own_pull);
    }
    let said = note(line, &all, &|_| true);
    for c in cases {
        c.notes.retain(|n| !is_note(n));
        c.notes.extend(said.clone());
    }
}

#[cfg(test)]
mod tests;
