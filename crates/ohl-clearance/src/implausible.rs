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

use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;

use crate::geometry::{P3, closest_on_segment, distance};

/// How far from the straight line between its clamps a wire may always
/// hang, m.
pub const ROOM: f64 = 100.0;

/// How far the wire `points` hangs from the straight line between its ends
/// and how long that line is, m, where that is no real wire.
fn off(points: &[P3]) -> Option<(f64, f64)> {
    let (a, b) = (*points.first()?, *points.last()?);
    let far = points
        .iter()
        .map(|&p| distance(p, closest_on_segment(p, a, b).0))
        // (One without a number is none either.)
        .fold(
            0.0,
            |m: f64, d| if d.is_nan() { f64::INFINITY } else { m.max(d) },
        );
    let long = distance(a, b);
    (far.is_nan() || long.is_nan() || far > long.max(ROOM)).then_some((far, long))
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
        "no usable solution: {what} hangs {} from the straight line between its ends, which is \
         {long:.0} m long. No real wire does. Look at {look}",
        length(far)
    )
}

/// Why the solved section `shape` is no real wire; none: it is one.
pub fn section(shape: &SectionShape) -> Option<String> {
    let (k, span) =
        (shape.spans.iter().enumerate()).find_map(|(k, s)| Some((k, off(&s.points)?)))?;
    Some(words(
        &format!("the wire of its span {}", k + 1),
        span,
        "its tension first (its stringing), then its wire type",
    ))
}

/// Why the solved jumper `shape` is no real wire; none: it is one.
pub fn jumper(shape: &JumperShape) -> Option<String> {
    Some(words(
        "it",
        off(&shape.points)?,
        "its length first, then its wire type",
    ))
}

/// The solution of a section, one that is no real wire as not solved.
pub fn real_section<E: std::fmt::Display>(
    solved: Result<SectionShape, E>,
) -> Result<SectionShape, String> {
    let shape = solved.map_err(|e| e.to_string())?;
    section(&shape).map_or(Ok(shape), Err)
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
    use ohl_core::budget::Budget;
    use ohl_core::units::Temperature;
    use ohl_line::{Line, Stringing};
    use ohl_weather::WeatherCase;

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

    /// The example's sections are real wires in every case of its file; the
    /// first, cut to its one span T3–T4 (over several the solve itself gives
    /// up) and strung with 1 N, is none: said in the wind positions, as in the
    /// zones' states, by its name, and the others stay as they are.
    #[test]
    fn a_section_strung_with_one_newton_is_not_solved() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let ex = root.join("examples/synthetic-line");
        let line = Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
        let cases = ohl_weather::WeatherCases::load(&ex.join("weather-cases.ohlwc")).unwrap();
        for c in &cases.cases {
            for r in ohl_line::solve::solve_line(&line, &library, c) {
                assert_eq!(section(&r.unwrap()), None, "{}", c.name);
            }
        }
        let mut bad = line.clone();
        let Stringing::Tension {
            horizontal_tension, ..
        } = &mut bad.sections[0].stringing
        else {
            panic!("strung otherwise");
        };
        *horizontal_tension = 1.0;
        bad.sections[0].points = line.sections[0].points[2..4].to_vec();
        bad.sections[0].span_points.clear();
        let id = bad.sections[0].id.clone();
        let still = [WeatherCase::still("still", Temperature::from_celsius(10.0))];
        let limit = std::time::Duration::from_secs(20);
        let budget = Budget::new().time_limit(limit);
        let of = |line: &Line| {
            let options = Default::default();
            crate::positions::solve_positions(line, &library, &still, options, &budget).unwrap()
        };
        let (as_is, with) = (of(&line), of(&bad));
        let marked = format!("{}: case \"still\"", crate::not_checked::MARK);
        let named = format!("section {id} not solved: no usable solution");
        let said = |n: &&String| n.starts_with(&marked) && n.contains(&named);
        assert_eq!(
            with.notes.iter().filter(said).count(),
            1,
            "{:?}",
            with.notes
        );
        assert!(with.spans.iter().all(|s| s.wire.section != id));
        assert!(with.plan_spread(&bad) <= as_is.plan_spread(&line));
        let others = as_is.spans.iter().filter(|s| s.wire.section != id).count();
        assert!(others > 0 && with.spans.len() == others);

        let states = crate::zone::wind_states(&still, |_| true, &Default::default());
        let done = std::sync::atomic::AtomicUsize::new(0);
        let solved =
            crate::zone::solve_states(&bad, &library, &states, &[], true, &budget, &done).unwrap();
        assert!(
            (solved.failed.iter()).any(|f| f.starts_with(&id) && f.contains("no usable solution")),
            "{:?}",
            solved.failed
        );
        assert!((solved.shapes.iter().flatten()).all(|s| s.section != id));

        // At the pressures between the band's too, where jumpers are solved.
        let j = line.jumpers[0].id.clone();
        let part = crate::jumper_swaps::jumpers_part(&bad, std::slice::from_ref(&j));
        assert!(part.sections.iter().any(|s| s.id == id), "beside it");
        let wanted = [(ohl_weather::WindSide::Left, 0.0, vec![j])];
        let at = |_, _| still[0].clone();
        let swaps =
            crate::jumper_swaps::solve_swaps(&bad, &library, &wanted, 0.0, at, &budget).unwrap();
        assert!(
            swaps[0].failed.iter().any(|f| f.starts_with(&named)),
            "{:?}",
            swaps[0].failed
        );
    }
}
