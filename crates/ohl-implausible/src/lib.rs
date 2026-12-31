// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Solutions that are no real wire (2026-12-29): with 1 N typed for
//! 1000 N a section still solves, its wire hanging many kilometres low, and
//! a check that looks as far beside the line as its wires reach then
//! searched a continent. Such a section counts as not solved, by its name
//! and with why; the others are checked as before.
//!
//! The measure tells typing errors, it is no limit of a standard: a wire
//! farther from the straight line between its clamps than that line is long
//! is more than twice as long as its span. Up to [`ROOM`] nothing is said (a
//! loop between two clamps close together hangs deeper than it is long, and
//! widens no search).
//!
//! **A solution that lost wire** ([`section`], 2026-12-29) is none either. A
//! section in the blocks rolls over its suspension clamps: the wire it was
//! strung with is shared out between its spans in every weather case. Where a
//! span hangs very slack (by more than a fifth of its length, on the lines
//! measured), the solve can end with less wire than that and say nothing: the
//! same wire for any smaller tension typed. It then hangs *higher* than
//! strung, so its distances to the ground are too large: NOT ON THE SAFE
//! SIDE. What tells it is the length of the wire, not its tension: over the
//! sheaves the spans of a sound section differ from the tension typed too (up
//! to 12 % on the lines measured), their wire only by rounding.

use std::collections::{BTreeMap, BTreeSet};

use ohl_cables::{Cable, Library};
use ohl_core::budget::Budget;
use ohl_line::condition::Method;
use ohl_line::jumper::JumperShape;
use ohl_line::sagging::{SaggingOptions, SaggingTable};
use ohl_line::solve::{SectionShape, clip_lengths};
use ohl_line::{InTheBlocks, Line, LineError, Section, Stringing, Tap};
use ohl_weather::WeatherCase;

/// How each reason of this module why a solution is none begins.
pub const NO_SOLUTION: &str = "no usable solution";

/// How far from the straight line between its clamps a wire may always
/// hang, m.
pub const ROOM: f64 = 100.0;

/// How far `p` is from the straight line from `a` to `b`, m.
fn from_segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot = |u: [f64; 3], v: [f64; 3]| (0..3).map(|k| u[k] * v[k]).sum::<f64>();
    let from = |q: [f64; 3]| -> [f64; 3] { std::array::from_fn(|k| p[k] - q[k]) };
    let d: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    let t = match dot(d, d) {
        long if long > 0.0 => (dot(from(a), d) / long).clamp(0.0, 1.0),
        _ => 0.0,
    };
    let off = from(std::array::from_fn(|k| a[k] + d[k] * t));
    dot(off, off).sqrt()
}

/// How far a wire hangs from the straight line between its clamps, over that
/// line's length, from which on its section is looked at for lost wire
/// ([`lost`]): half of the least at which any was lost (0.20), above what
/// ordinary spans have (0.06 at most on the lines measured).
const SLACK: f64 = 0.1;

/// The share of its wire a section may miss in a weather case, by the length
/// of its solved shape: the shape is a line of straight pieces, up to 5·10⁻⁵
/// short on the lines measured. (0.02 % of a 330 m span that hangs 78 m deep
/// is 5 cm of its sag.)
const MISSING: f64 = 2e-4;

/// The same at the stringing condition, where the lengths themselves are
/// compared: rounding (under 10⁻¹³ measured).
const MISSING_STRUNG: f64 = 1e-9;

/// How far the wire `points` hangs from the straight line between its ends
/// and how long that line is, m.
fn hangs(points: &[[f64; 3]]) -> Option<(f64, f64)> {
    let (a, b) = (*points.first()?, *points.last()?);
    let far = points
        .iter()
        .map(|&p| from_segment(p, a, b))
        // (One without a number is none either.)
        .fold(
            0.0,
            |m: f64, d| if d.is_nan() { f64::INFINITY } else { m.max(d) },
        );
    Some((far, from_segment(a, b, b)))
}

/// [`hangs`], where that is no real wire.
fn off(points: &[[f64; 3]]) -> Option<(f64, f64)> {
    hangs(points).filter(|&(far, long)| far.is_nan() || long.is_nan() || far > long.max(ROOM))
}

/// The wire the sections of a line are strung with, compared with what their
/// solves at the stringing condition hold of it (module docs). One for a run:
/// it copies the line once, when first asked of one of its sections.
pub struct Strung<'l> {
    line: &'l Line,
    /// The line with the simplified model, which takes each section's length
    /// as strung, unshared.
    whole: std::sync::OnceLock<Line>,
}

impl<'l> Strung<'l> {
    /// Of `line`.
    pub fn of(line: &'l Line) -> Self {
        Self {
            line,
            whole: std::sync::OnceLock::new(),
        }
    }

    /// The line with the simplified model, as `section` reads it. None: the
    /// section is clipped in (its spans each keep their own length) or of
    /// one span.
    fn simplified(&self, section: &Section) -> Option<std::borrow::Cow<'_, Line>> {
        use std::borrow::Cow;
        if section.stringing.clipped() || section.points.len() < 3 {
            return None;
        }
        let simplified = |line: &Line| {
            let mut line = line.clone();
            line.solver.blocks = InTheBlocks::EqualH;
            // (A section asked of it is under the line's own parameters.)
            for r in &mut line.routes {
                r.parameters = None;
            }
            line
        };
        Some(match self.line.for_section_alone(section) {
            // The part of the line the section reads.
            Some(own) => Cow::Owned(simplified(&own)),
            None => Cow::Borrowed(self.whole.get_or_init(|| simplified(self.line))),
        })
    }

    /// The unstressed wire `section` is strung with, m. None: as
    /// [`Strung::as_typed`].
    fn whole(&self, section: &Section, cable: &Cable) -> Option<f64> {
        let (lengths, _) = self.as_typed(section, cable)?;
        Some(lengths.iter().sum())
    }

    /// The unstressed length of each span of `section`, strung with `cable`,
    /// by the simplified model (one horizontal tension in every span), and
    /// their temperature: together all the wire it is strung with, however
    /// slack. None: it is clipped in, of one span, or cannot be strung at all.
    ///
    /// Expected cost: its stringing reference (kept from its solve).
    pub fn as_typed(&self, section: &Section, cable: &Cable) -> Option<(Vec<f64>, f64)> {
        clip_lengths(&*self.simplified(section)?, section, cable).ok()
    }

    /// [`ohl_line::solve::clip_lengths`], an error where they are less wire
    /// than `section` is strung with (module docs): nothing is clipped in
    /// with them.
    ///
    /// Expected cost: as [`Strung::missing`].
    pub fn clip_lengths(
        &self,
        section: &Section,
        cable: &Cable,
    ) -> Result<(Vec<f64>, f64), String> {
        let held = clip_lengths(self.line, section, cable).map_err(|e| e.to_string())?;
        let whole = self.as_typed(section, cable).map(|(l, _)| l.iter().sum());
        match whole.and_then(|whole| short_of(section, whole, &held.0)) {
            Some(why) => Err(why),
            None => Ok(held),
        }
    }

    /// Why the sagging table `table` of `section` (over the sheaves) is of
    /// less wire than the section is strung with, at its temperature or at
    /// that of clipping in; none: it has it all.
    ///
    /// Expected cost: a pass over its spans; for a section with a very slack
    /// span ([`SLACK`]) the table by the simplified model besides, and both
    /// again where it is clipped in at another temperature.
    fn missing_in(
        &self,
        section: &Section,
        cable: &Cable,
        table: &SaggingTable,
        budget: &Budget,
    ) -> Option<String> {
        let slack = |t: &SaggingTable| {
            (t.spans.iter()).any(|s| s.sag > SLACK * s.span.hypot(s.rise) || s.sag.is_nan())
        };
        if table.blocks != InTheBlocks::Sheaves || !slack(table) {
            return None;
        }
        let simplified = self.simplified(section)?;
        let at = |line: &Line, t: f64| {
            let options = SaggingOptions {
                temperature: Some(t),
                ..SaggingOptions::default()
            };
            ohl_line::sagging::sagging_table(line, section, cable, &options, budget).ok()
        };
        let ea = cable.axial_stiffness().si();
        let weight = {
            let cable = self.line.bimetallic.apply(cable);
            ohl_line::solve::strung_cable(section, &cable)
                .ok()?
                .weight()
                .si()
        };
        // The wire of its catenaries, without their stretch. (Both tables at
        // one temperature: as warm.)
        let wire = |t: &SaggingTable| -> f64 {
            (t.spans.iter())
                .map(|s| {
                    let c = s.horizontal_tension / weight;
                    let bow = 2.0 * c * (s.span / (2.0 * c)).sinh();
                    bow.hypot(s.rise) / (1.0 + s.horizontal_tension / ea)
                })
                .sum()
        };
        let short = |held: &SaggingTable| {
            let whole = wire(&at(&simplified, held.temperature)?);
            let missing = whole - wire(held);
            (missing > MISSING * whole).then(|| {
                let solved = format!(
                    ": {} at {:.0} °C",
                    pulls_words(held.spans.iter().map(|s| s.horizontal_tension)),
                    held.temperature
                );
                lost_words(section, (missing, whole), &solved)
            })
        };
        short(table).or_else(|| {
            let clipped = (table.clip_temperature != table.temperature)
                .then(|| at(self.line, table.clip_temperature))??;
            short(&clipped)
        })
    }

    /// Why `section` cannot be strung as typed: `held`, the unstressed length
    /// of each of its spans at the stringing condition
    /// ([`ohl_line::solve::clip_lengths`]), is less wire than that needs. None:
    /// it is all there.
    ///
    /// Expected cost: the section's stringing reference (kept from its solve).
    pub fn missing(&self, section: &Section, library: &Library, held: &[f64]) -> Option<String> {
        let cable = library.get(&wire(self.line, section))?;
        short_of(section, self.whole(section, cable)?, held)
    }

    /// [`section`]; the line is copied once for all its sections asked of the
    /// same [`Strung`].
    pub fn section(
        &self,
        section: &Section,
        library: &Library,
        case: &WeatherCase,
        shape: &SectionShape,
    ) -> Option<String> {
        let cable = || library.get(&wire(self.line, section));
        self.solved_with(section, &cable, case, shape)
    }

    /// The same of a section solved alone with the wire type `cable`
    /// ([`ohl_line::solve::solve_one`]: the one `section` names, which need
    /// not be the line's: a section being edited, a wire tried).
    pub fn alone(
        &self,
        section: &Section,
        cable: &Cable,
        case: &WeatherCase,
        shape: &SectionShape,
    ) -> Option<String> {
        self.solved_with(section, &|| Some(cable), case, shape)
    }

    fn solved_with<'c>(
        &self,
        section: &Section,
        cable: &dyn Fn() -> Option<&'c Cable>,
        case: &WeatherCase,
        shape: &SectionShape,
    ) -> Option<String> {
        let far = (shape.spans.iter().enumerate()).find_map(|(k, s)| Some((k, off(&s.points)?)));
        if let Some((k, span)) = far {
            return Some(words(
                &format!("the wire of its span {}", k + 1),
                span,
                "its tension first (its stringing), then its wire type",
            ));
        }
        let gone = lost(self, section, cable, case, shape)?;
        // (Those with a wire: not a broken one.)
        let spans = shape.spans.iter().filter(|s| !s.points.is_empty());
        let solved = format!(
            ": {} in this weather case",
            pulls_words(spans.map(|s| s.horizontal_tension))
        );
        Some(lost_words(section, gone, &solved))
    }
}

/// Why the unstressed lengths `held` of the spans of `section` are less than
/// the `whole` wire it is strung with, m; none: they are not.
fn short_of(section: &Section, whole: f64, held: &[f64]) -> Option<String> {
    let missing = whole - held.iter().sum::<f64>();
    (missing > MISSING_STRUNG * whole).then(|| lost_words(section, (missing, whole), ""))
}

/// The sagging table of `section` ([`ohl_line::sagging::sagging_table`]), an
/// error where its solve lost some of the wire (module docs).
///
/// Expected cost: the table's; for a section with a very slack span once or
/// thrice that besides.
pub fn sagging_table(
    line: &Line,
    section: &Section,
    cable: &Cable,
    options: &SaggingOptions,
    budget: &Budget,
) -> Result<SaggingTable, String> {
    let table = ohl_line::sagging::sagging_table(line, section, cable, options, budget)
        .map_err(|e| e.to_string())?;
    match Strung::of(line).missing_in(section, cable, &table, budget) {
        Some(why) => Err(why),
        None => Ok(table),
    }
}

/// The wire of `section` as `line` reads it, by its route's own wire library
/// too.
fn wire(line: &Line, section: &Section) -> String {
    let there = line.sections.iter().position(|s| s.id == section.id);
    match there {
        Some(k) if line.route_libraries.has_wires() => line.route_wires().sections.swap_remove(k),
        Some(k) => line.sections[k].cable.clone(),
        None => section.cable.clone(),
    }
}

/// How much wire the solution `shape` of `section` in `case` lost and how
/// much the section is strung with, m; none: it has it all (module docs).
///
/// Expected cost: a pass over the shape's points; for a section with a very
/// slack span ([`SLACK`]) a copy of the line and its solve at the stringing
/// condition besides. With a wire broken only the wire missing at the
/// stringing condition is found, not one lost in this case alone.
fn lost<'c>(
    strung: &Strung<'_>,
    section: &Section,
    cable: &dyn Fn() -> Option<&'c Cable>,
    case: &WeatherCase,
    shape: &SectionShape,
) -> Option<(f64, f64)> {
    let slack = |s: &ohl_line::solve::SpanShape| {
        hangs(&s.points).is_some_and(|(far, long)| far > SLACK * long)
    };
    if section.points.len() < 3
        || shape.spans.len() + 1 != section.points.len()
        || !shape.spans.iter().any(slack)
    {
        return None;
    }
    let cable = cable()?;
    let whole = strung.whole(section, cable)?;
    let own = strung.line.for_section_alone(section);
    let line = own.as_deref().unwrap_or(strung.line);
    // (The ruling span's own solve does not share the length out so.)
    if section.calculation.method() == Method::Fe
        && let Ok((held, _)) = clip_lengths(line, section, cable)
    {
        let missing = whole - held.iter().sum::<f64>();
        if missing > MISSING_STRUNG * whole {
            return Some((missing, whole));
        }
    }
    // (A span whose wire is broken has none: how much the others should hold
    // in this case is not known.)
    if !shape.broken_spans.is_empty() {
        return None;
    }
    let cable = line.bimetallic.apply(cable);
    let warmer = case.temperature.celsius() - section.stringing.temperature();
    // Its least stretch: that of its horizontal tension.
    let pull = (shape.spans.iter())
        .map(|s| s.horizontal_tension)
        .fold(f64::INFINITY, f64::min);
    let stretch = cable.free_thermal_strain(warmer) + pull / cable.axial_stiffness().si();
    let length: f64 = (shape.spans.iter())
        .flat_map(|s| s.points.windows(2))
        .map(|w| from_segment(w[0], w[1], w[1]))
        .sum();
    let missing = whole * (1.0 + stretch) - length;
    (missing > MISSING * whole).then_some((missing, whole))
}

/// What a section is strung by, as typed.
fn typed(stringing: &Stringing) -> String {
    let t = stringing.temperature();
    match stringing {
        Stringing::Tension {
            horizontal_tension, ..
        } => format!("the {horizontal_tension:.0} N at {t:.0} °C typed"),
        Stringing::CatenaryConstant { constant, .. } => {
            format!("the catenary constant of {constant:.0} m at {t:.0} °C typed")
        }
        Stringing::Sag { sag, .. } => format!("the sag of {sag:.1} m at {t:.0} °C typed"),
        Stringing::UnstressedLengths { .. } => "its lengths".into(),
    }
}

/// The words for a section whose solution lost wire; `solved`: with what
/// tension.
fn lost_words(section: &Section, (missing, whole): (f64, f64), solved: &str) -> String {
    let missing = match missing {
        m if m < 10.0 => format!("{m:.1} m"),
        m => length(m),
    };
    format!(
        "{NO_SOLUTION}: {missing} of its {} of wire are missing in it. The wire solved hangs \
         higher than with {}{solved}. So slack a wire cannot be solved rolling over its \
         suspension clamps. Look at its tension first (its stringing); if it really hangs so \
         slack, Calculation options › Sections in the blocks › Simplified (equal H) solves it",
        length(whole),
        typed(&section.stringing),
    )
}

/// The smallest and the largest of the horizontal tensions `pulls`, in words.
fn pulls_words(pulls: impl Iterator<Item = f64> + Clone) -> String {
    format!(
        "{:.0} to {:.0} N",
        pulls.clone().fold(f64::INFINITY, f64::min),
        pulls.fold(0.0, f64::max)
    )
}

fn length(m: f64) -> String {
    match m {
        m if !m.is_finite() => "endlessly far".into(),
        m if m < 1e4 => format!("{m:.0} m"),
        m if m < 1e7 => format!("{:.0} km", m / 1e3),
        m => format!("{:.0e} km", m / 1e3),
    }
}

fn words(what: &str, (far, long): (f64, f64), look: &str) -> String {
    format!(
        "{NO_SOLUTION}: {what} hangs {} from the straight line between its ends, which is \
         {long:.0} m long. No real wire does. Look at {look}",
        length(far)
    )
}

/// Why the solution `shape` of `section` of `line` in `case` is no real wire,
/// or lost some of it (module docs); none: it is one.
pub fn section(
    line: &Line,
    section: &Section,
    library: &Library,
    case: &WeatherCase,
    shape: &SectionShape,
) -> Option<String> {
    Strung::of(line).section(section, library, case, shape)
}

/// The spans of `section` of `line`, solved as `shape` with a wire of it
/// broken, that hang by more than a tenth of their length: how far, and how
/// long they are, m. Whether that solve lost wire is not looked at ([`section`]
/// finds then only what is missing at the stringing condition). None where no
/// wire can be lost: none is broken, the section is clipped in or of one span,
/// or it is solved by the simplified model.
///
/// Expected cost: a pass over the shape's points.
pub fn not_looked_at(
    line: &Line,
    section: &Section,
    shape: &SectionShape,
) -> Vec<(usize, [f64; 2])> {
    let own = line.for_section_alone(section);
    let rolls = own.as_deref().unwrap_or(line).solver.blocks == InTheBlocks::Sheaves
        && !section.stringing.clipped()
        && section.points.len() > 2;
    if !rolls || shape.broken_spans.is_empty() {
        return Vec::new();
    }
    (shape.spans.iter().enumerate())
        .filter_map(|(k, s)| Some((k, hangs(&s.points)?)))
        .filter(|(_, (far, long))| *far > SLACK * long)
        .map(|(k, (far, long))| (k, [far, long]))
        .collect()
}

/// Why the solved jumper `shape` is no real wire; none: it is one.
pub fn jumper(shape: &JumperShape) -> Option<String> {
    Some(words(
        "it",
        off(&shape.points)?,
        "its length first, then its wire type",
    ))
}

/// Why no wire holds the pull of the solved jumper `shape`: more than its rated
/// strength (2026-12-30). None: it does.
pub fn beyond_strength(shape: &JumperShape) -> Option<String> {
    (shape.strength_use > 1.0).then(|| {
        format!(
            "it would pull {:.0} kN, {:.0} % of its wire's rated strength: such a wire breaks. It \
             is too short between its ends in this weather, or a length was typed wrong",
            shape.max_tension / 1000.0,
            shape.strength_use * 100.0
        )
    })
}

/// The solution of section `of` of `line` in `case`, one that is no real wire
/// or lost some of it as not solved ([`section`]).
pub fn real_section<E: std::fmt::Display>(
    line: &Line,
    of: &Section,
    library: &Library,
    case: &WeatherCase,
    solved: Result<SectionShape, E>,
) -> Result<SectionShape, String> {
    let shape = solved.map_err(|e| e.to_string())?;
    section(line, of, library, case, &shape).map_or(Ok(shape), Err)
}

/// The solutions of every section of `line` in `case`, in its order, each by
/// [`real_section`].
pub fn real_sections<E: std::fmt::Display>(
    line: &Line,
    library: &Library,
    case: &WeatherCase,
    solved: Vec<Result<SectionShape, E>>,
) -> Vec<Result<SectionShape, String>> {
    let strung = Strung::of(line);
    (line.sections.iter().zip(solved))
        .map(|(s, r)| {
            let shape = r.map_err(|e| e.to_string())?;
            strung
                .section(s, library, case, &shape)
                .map_or(Ok(shape), Err)
        })
        .collect()
}

/// The solutions `solved` of the sections of `line` in `case`, in its order,
/// as the solver gives them: one that is no real wire or lost some of it
/// ([`section`]) as not solved, the others as they are.
pub fn as_solved(
    line: &Line,
    library: &Library,
    case: &WeatherCase,
    solved: Vec<Result<SectionShape, LineError>>,
) -> Vec<Result<SectionShape, LineError>> {
    let strung = Strung::of(line);
    (line.sections.iter().zip(solved))
        .map(|(of, r)| {
            let shape = r?;
            strung
                .section(of, library, case, &shape)
                .map_or(Ok(shape), |why| Err(LineError::Invalid(why)))
        })
        .collect()
}

/// The jumpers of `line` that hang on one of the sections `lost`, by an end
/// or a tap, or on such a jumper, each with why it has no usable solution
/// either: a solve of the whole line has them on the wrong wire.
///
/// Expected cost: none without a section lost; else a pass over the jumpers
/// per jumper in the longest chain of taps.
pub fn jumpers_on(line: &Line, lost: &BTreeSet<&str>) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    if lost.is_empty() {
        return out;
    }
    let not_solved = "is not solved in this weather case";
    loop {
        let more: Vec<(String, String)> = (line.jumpers.iter())
            .filter(|j| !out.contains_key(&j.id))
            .filter_map(|j| {
                let end = j.points().find_map(|p| {
                    let s = (line.sections_at_point(p)).find(|s| lost.contains(s.id.as_str()))?;
                    let (id, at) = (&s.id, &p.structure);
                    Some(format!("section {id} at its end at {at} {not_solved}"))
                });
                let tap = || {
                    j.taps().find_map(|t| match t {
                        Tap::Span(r) => (lost.contains(r.section.as_str()))
                            .then(|| format!("section {} {not_solved}", r.section)),
                        Tap::Jumper { jumper, .. } => (out.contains_key(jumper))
                            .then(|| format!("jumper {jumper} {not_solved}")),
                    })
                };
                Some((j.id.clone(), end.or_else(tap)?))
            })
            .collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}

/// [`real_section`] of one solved alone with the wire type `section` names
/// ([`Strung::alone`]).
pub fn real_alone(
    line: &Line,
    section: &Section,
    library: &Library,
    case: &WeatherCase,
    solved: Result<SectionShape, LineError>,
) -> Result<SectionShape, String> {
    let shape = solved.map_err(|e| e.to_string())?;
    let why = (library.get(&section.cable))
        .and_then(|cable| Strung::of(line).alone(section, cable, case, &shape));
    why.map_or(Ok(shape), Err)
}

/// The solution of a jumper, one that is no real wire as not solved.
pub fn real_jumper<E: std::fmt::Display>(
    solved: Result<JumperShape, E>,
) -> Result<JumperShape, String> {
    let shape = solved.map_err(|e| e.to_string())?;
    jumper(&shape).map_or(Ok(shape), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_core::units::Temperature;

    /// By hand: 90 m below a span of 80 m is within the room; 300 m of a
    /// span of 300 m is just one, 301 m none, nor is one without a number.
    #[test]
    fn how_far_a_wire_may_hang() {
        let v = |sag: f64, long: f64| off(&[[0.0; 3], [long / 2.0, 0.0, -sag], [long, 0.0, 0.0]]);
        assert_eq!(v(90.0, 80.0), None);
        assert_eq!(v(300.0, 300.0), None);
        assert_eq!(v(301.0, 300.0), Some((301.0, 300.0)));
        assert!(v(f64::NAN, 300.0).is_some() && v(f64::INFINITY, 300.0).is_some());
        assert!(v(1.0, f64::NAN).is_some());
        assert_eq!(off(&[]), None);
    }

    fn example() -> (Line, Library) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        (
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap(),
            Library::load(&root.join("libraries/cables")).unwrap(),
        )
    }

    /// The solution of the line's section `k` in `case`, by [`real_section`].
    fn solve(
        line: &Line,
        library: &Library,
        k: usize,
        case: &WeatherCase,
    ) -> Result<SectionShape, String> {
        let s = &line.sections[k];
        let shape = ohl_line::solve::solve_one(line, s, library, case);
        real_section(line, s, library, case, shape)
    }

    fn still(celsius: f64) -> WeatherCase {
        WeatherCase::still("still", Temperature::from_celsius(celsius))
    }

    /// S1 of the example (four spans) strung with 150 to 3 200 N is solved
    /// with the same wire, at some 3 300 N (2026-12-29): the section is not
    /// solved, with what was typed and what was solved. From 3 300 N on, by
    /// the simplified model, by ruling span and clipped in it has its wire,
    /// however slack.
    #[test]
    fn a_solution_that_lost_wire_is_none() {
        let (line, library) = example();
        let strung = |stringing: Stringing| {
            let mut line = line.clone();
            line.sections[0].stringing = stringing;
            line
        };
        let pull = |h: f64| strung(Stringing::tension(h, 15.0));
        for h in [150.0, 1000.0, 2000.0, 3000.0, 3200.0] {
            for t in [-20.0, 10.0, 80.0] {
                let e = solve(&pull(h), &library, 0, &still(t)).expect_err("lost wire");
                let typed = format!("than with the {h:.0} N at 15 °C typed: 3");
                assert!(e.starts_with("no usable solution: "), "{e}");
                assert!(
                    e.contains(&typed) && e.contains(" of wire are missing"),
                    "{e}"
                );
            }
        }
        let e = solve(&pull(1000.0), &library, 0, &still(15.0)).expect_err("lost wire");
        // Its four catenaries of 1 000 N are 3 086 m long; 1 383 m are left.
        assert!(e.contains("1703 m of its 308"), "{e}");
        let sag = strung(Stringing::Sag {
            sag: 90.0,
            temperature: 15.0,
            span: None,
            condition: ohl_line::StrungAt::Initial,
        });
        let e = solve(&sag, &library, 0, &still(15.0)).expect_err("lost wire");
        assert!(
            e.contains("than with the sag of 90.0 m at 15 °C typed"),
            "{e}"
        );

        for h in [3300.0, 4000.0, 8000.0, 25_000.0] {
            for t in [-20.0, 10.0, 80.0, 150.0] {
                let r = solve(&pull(h), &library, 0, &still(t));
                assert!(r.is_ok(), "{h} N, {t} °C: {r:?}");
            }
        }
        let mut simplified = pull(2000.0);
        simplified.solver.blocks = InTheBlocks::EqualH;
        let mut ruling = pull(2000.0);
        ruling.sections[0].calculation.method = Method::Rs;
        let mut clipped = pull(8000.0);
        let (lengths, _) = clip_lengths(
            &clipped,
            &clipped.sections[0],
            library.get(&clipped.sections[0].cable).unwrap(),
        )
        .unwrap();
        clipped.sections[0].stringing = Stringing::UnstressedLengths {
            lengths: lengths.iter().map(|l| 1.2 * l).collect(),
            temperature: 15.0,
            sagged: None,
        };
        for (what, line) in [
            ("simplified", simplified),
            ("ruling span", ruling),
            ("clipped in", clipped),
        ] {
            for t in [-20.0, 10.0, 80.0] {
                let shape =
                    solve(&line, &library, 0, &still(t)).unwrap_or_else(|e| panic!("{what}: {e}"));
                let slack = (shape.spans.iter()).map(|s| s.sag).fold(0.0, f64::max);
                assert!(slack > 80.0, "{what}: {slack}");
            }
        }
    }

    /// A route's own version of the wire type, lighter than the line's: a
    /// section on it is measured with that one (2026-12-30: with the line's,
    /// so it had lost wire it never had).
    #[test]
    fn the_wire_of_the_routes_own_library() {
        use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
        let (mut line, mut library) = example();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let wires = root.join("libraries/cables/acsr-examples.ohlw");
        let own = std::fs::read_to_string(&wires).unwrap();
        let (own, at) = (own.replace("-26-7\"", "-26-7__2\""), "own.ohlw");
        let own = own.replace("\"1.094 lbm/ft\"", "\"0.9 lbm/ft\"");
        library.add_toml(std::path::Path::new(at), &own).unwrap();
        for s in &mut line.structures {
            let route = if matches!(s.id.as_str(), "T6" | "T7") {
                "branch"
            } else {
                "main"
            };
            s.routes = vec![route.into()];
        }
        let cable = line.sections[0].cable.clone();
        let entry = [(cable.clone(), format!("{cable}__2"))].into();
        line.route_libraries = std::sync::Arc::new(RouteLibraries {
            sets: vec![RouteLibrary {
                routes: vec!["main".into()],
                entries: [("cables".into(), entry)].into(),
                words: String::new(),
            }],
            ..RouteLibraries::default()
        });
        assert_eq!(line.route_wires().sections[0], format!("{cable}__2"));
        let mut solved = |pull: f64| {
            line.sections[0].stringing = Stringing::tension(pull, 15.0);
            let shapes = ohl_line::solve::solve_line(&line, &library, &still(15.0));
            as_solved(&line, &library, &still(15.0), shapes).swap_remove(0)
        };
        let sound = solved(4000.0);
        assert!(sound.is_ok(), "{sound:?}");
        assert!(solved(1500.0).is_err());
    }

    /// Two spans of 60 and 500 m strung with 3 000 N have their wire in still
    /// air; under ice it is lost (2026-12-29): not solved in that case alone.
    #[test]
    fn wire_lost_in_one_weather_case_alone_is_said() {
        let (mut line, library) = example();
        line.sections[2].stringing = Stringing::tension(3000.0, 15.0);
        // T6, between the section's two spans of 280 m.
        let t6 = (line.structures.iter_mut()).find(|s| s.id == "T6").unwrap();
        let by = |p: &mut [f64; 3]| {
            p[1] -= 220.0;
            p[2] += 60.0;
        };
        by(&mut t6.position);
        t6.points.iter_mut().for_each(|p| by(&mut p.position));
        t6.wires.iter_mut().for_each(|p| by(&mut p.position));
        for t in [-20.0, 10.0, 80.0] {
            let r = solve(&line, &library, 2, &still(t));
            assert!(r.is_ok(), "{t}: {r:?}");
        }
        let mut ice = still(-5.0);
        ice.ice_thickness = ohl_core::units::Length::from_si(0.02);
        let e = solve(&line, &library, 2, &ice).expect_err("lost wire");
        assert!(e.contains(" of wire are missing"), "{e}");
    }

    /// A section solved alone with a wire type other than the line's is judged
    /// with its own: the same length strung as wire, not the line's
    /// (2026-12-30: a sound one was refused, or one that lost wire passed).
    #[test]
    fn one_with_another_wire_type_is_judged_with_its_own() {
        let (mut line, library) = example();
        let (mut falsely, mut own) = (0, 0);
        for pull in [2000.0, 3300.0, 4000.0, 6000.0, 9000.0] {
            line.sections[0].stringing = Stringing::tension(pull, 15.0);
            let first = library.get(&line.sections[0].cable).unwrap();
            for cable in library.iter() {
                let mut other = line.sections[0].clone();
                other.cable = cable.id.clone();
                let mut whole = line.clone();
                whole.sections[0] = other.clone();
                let case = still(15.0);
                let Ok(shape) = ohl_line::solve::solve_one(&line, &other, &library, &case) else {
                    continue;
                };
                let right = section(&whole, &whole.sections[0], &library, &case, &shape);
                let alone = Strung::of(&line).alone(&other, cable, &case, &shape);
                assert_eq!(alone, right, "{} {pull} N", cable.id);
                let as_line = Strung::of(&line).alone(&other, first, &case, &shape);
                falsely += usize::from(as_line.is_some() != right.is_some());
                own += usize::from(right.is_some());
            }
        }
        assert!(falsely > 0 && own > 0, "{falsely} {own}");
    }

    /// Its sagging table and the lengths to clip in with are refused too, at
    /// each temperature of the table; the simplified model and a tighter wire
    /// give them as before.
    #[test]
    fn no_table_and_no_clipping_in_with_less_wire() {
        let (mut line, library) = example();
        let cable = library.get(&line.sections[0].cable).unwrap();
        let budget = ohl_wirefe::default_fe_budget();
        let table = |line: &Line, options: &SaggingOptions| {
            sagging_table(line, &line.sections[0], cable, options, &budget)
        };
        let clip = |line: &Line| Strung::of(line).clip_lengths(&line.sections[0], cable);
        let at = |t: f64, clipped: f64| SaggingOptions {
            temperature: Some(t),
            clip_temperature: Some(clipped),
            ..SaggingOptions::default()
        };
        for pull in [1000.0, 2000.0, 3000.0] {
            line.sections[0].stringing = Stringing::tension(pull, 15.0);
            for t in [-20.0, 15.0, 80.0] {
                let e = table(&line, &at(t, 15.0)).expect_err("lost wire");
                assert!(e.starts_with(NO_SOLUTION) && e.contains("equal H"), "{e}");
                assert!(e.contains(&format!(" N at {t:.0} °C. So slack")), "{e}");
            }
            assert!(clip(&line).is_err());
            let mut simplified = line.clone();
            simplified.solver.blocks = InTheBlocks::EqualH;
            assert!(table(&simplified, &at(15.0, 35.0)).is_ok());
            // All its wire: what the bill of materials counts.
            let section = &line.sections[0];
            let whole = clip(&simplified).unwrap();
            assert_eq!(Strung::of(&line).as_typed(section, cable), Some(whole));
        }
        for pull in [3300.0, 4000.0, 8000.0, 25_000.0] {
            line.sections[0].stringing = Stringing::tension(pull, 15.0);
            for (t, clipped) in [(-20.0, -20.0), (15.0, 80.0), (150.0, 15.0)] {
                let options = at(t, clipped);
                let plain = ohl_line::sagging::sagging_table(
                    &line,
                    &line.sections[0],
                    cable,
                    &options,
                    &budget,
                );
                assert_eq!(table(&line, &options), Ok(plain.unwrap()), "{pull} N");
            }
            let plain = clip_lengths(&line, &line.sections[0], cable).unwrap();
            assert_eq!(clip(&line), Ok(plain));
        }
    }

    /// The jumper between S3 and S1 (at T3) goes with either of them, and one
    /// that taps it with it.
    #[test]
    fn a_jumper_goes_with_its_section() {
        let (mut line, _) = example();
        assert_eq!(line.jumpers.len(), 1);
        let mut second = line.jumpers[0].clone();
        second.id = "J2".into();
        second.from = ohl_line::JumperEnd::Tap {
            tap: Tap::Jumper {
                jumper: line.jumpers[0].id.clone(),
                point: "P".into(),
            },
        };
        second.to = second.from.clone();
        line.jumpers.insert(0, second);
        for id in ["S1", "S3"] {
            let on = jumpers_on(&line, &BTreeSet::from([id]));
            let names: Vec<&str> = on.keys().map(String::as_str).collect();
            assert_eq!(names, ["J-T3-branch", "J2"], "{on:?}");
            assert_eq!(
                on["J-T3-branch"],
                format!("section {id} at its end at T3 is not solved in this weather case")
            );
        }
        assert!(jumpers_on(&line, &BTreeSet::from(["S2"])).is_empty());
        assert!(jumpers_on(&line, &BTreeSet::new()).is_empty());
    }

    /// No section of the example is taken as one that lost wire, though its
    /// spans' tensions differ from the one typed (over the sheaves): none is
    /// slack enough to be looked at closely.
    #[test]
    fn sound_sections_have_their_wire() {
        let (line, library) = example();
        let mut off = 0.0_f64;
        for (k, s) in line.sections.iter().enumerate() {
            for t in [-30.0, 15.0, 80.0, 200.0] {
                let shape = solve(&line, &library, k, &still(t)).unwrap();
                for p in &shape.spans {
                    let (far, long) = hangs(&p.points).unwrap();
                    assert!(far < SLACK * long, "{}: {far} of {long}", s.id);
                }
                if let (
                    Stringing::Tension {
                        horizontal_tension: h,
                        ..
                    },
                    true,
                ) = (&s.stringing, t == 15.0)
                {
                    for p in &shape.spans {
                        off = off.max((p.horizontal_tension / h - 1.0).abs());
                    }
                }
            }
            if let Some(cable) = library.get(&s.cable) {
                let (held, _) = clip_lengths(&line, s, cable).unwrap();
                assert_eq!(
                    Strung::of(&line).missing(s, &library, &held),
                    None,
                    "{}",
                    s.id
                );
            }
        }
        assert!(off > 1e-3, "{off}");
    }
}
