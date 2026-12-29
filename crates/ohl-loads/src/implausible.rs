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

/// How far the wire `points` hangs from the straight line between its ends
/// and how long that line is, m, where that is no real wire.
fn off(points: &[[f64; 3]]) -> Option<(f64, f64)> {
    let (a, b) = (*points.first()?, *points.last()?);
    let far = points
        .iter()
        .map(|&p| from_segment(p, a, b))
        // (One without a number is none either.)
        .fold(
            0.0,
            |m: f64, d| if d.is_nan() { f64::INFINITY } else { m.max(d) },
        );
    let long = from_segment(a, b, b);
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
}
