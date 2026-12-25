// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A wire's tension against its strain ([`curves`]), as the solver takes
//! it ([`ohl_cables::mechanics`]): what OHL-Design's wire library, a
//! span's properties and the wire data sheet draw, and its drawing for a
//! printed page ([`svg`]). Tension per subconductor; strain the total
//! strain of the wire (its mechanical strain plus its thermal expansion
//! from the curves' reference temperature).

use std::fmt::Write as _;

use ohl_cables::Cable;
use ohl_cables::mechanics::{MaterialState, Mechanics};
use ohl_core::units::{Force, Temperature};
use ohl_document::esc;

use crate::figure::grid_step;

/// A curve: its name and its points (strain in %, tension in kN).
pub type Curve = (String, Vec<[f64; 2]>);

/// A final state: its name, the material state and (linear models) the
/// permanent stretch added to the strain.
pub type Final = (String, MaterialState, f64);

/// What the graph draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Curves {
    /// Each curve: its name and its points (strain %, tension kN).
    pub lines: Vec<(String, Vec<[f64; 2]>)>,
    /// The rated tensile strength, kN.
    pub rts: f64,
    /// The temperature, °C.
    pub temperature: f64,
    /// A span's state: its name and its points (strain %, tension kN),
    /// the horizontal tension's and the largest.
    pub marked: Option<(String, [[f64; 2]; 2])>,
    /// What could not be drawn, and why.
    pub notes: Vec<String>,
}

/// Points per curve.
const POINTS: usize = 80;

/// The curves of `cable` at `temperature`, with the `finals` given; up to
/// the rated tensile strength.
pub fn curves(cable: &Cable, temperature: Temperature, finals: &[Final]) -> Result<Curves, String> {
    let m = Mechanics::from_cable(cable).map_err(|e| e.to_string())?;
    let rts = cable.rated_tensile_strength.si();
    if rts.is_nan() || rts <= 0.0 {
        return Err("no rated tensile strength".into());
    }
    let strain = |t: f64, s: &MaterialState| {
        m.strain(Force::from_si(t), temperature, s)
            .map_err(|e| e.to_string())
    };
    let (lo, hi) = (
        strain(0.0, &MaterialState::Initial)?,
        strain(rts, &MaterialState::Initial)?,
    );
    let line = |s: &MaterialState, from: f64, shift: f64| -> Vec<[f64; 2]> {
        (0..=POINTS)
            .filter_map(|k| {
                let e = from + (hi - from) * k as f64 / POINTS as f64;
                let t = m.tension(e, temperature, s).si();
                (t >= 0.0 && t <= 1.05 * rts).then_some([(e + shift) * 100.0, t / 1e3])
            })
            .collect()
    };
    let mut lines = vec![("initial".to_owned(), line(&MaterialState::Initial, lo, 0.0))];
    if m.is_nonlinear() {
        let creep = line(&MaterialState::Creep, lo, 0.0);
        if creep != lines[0].1 {
            lines.push(("creep".to_owned(), creep));
        }
    }
    for (name, s, shift) in finals {
        let from = strain(0.0, s)?.min(hi);
        lines.push((name.clone(), line(s, from, *shift)));
    }
    Ok(Curves {
        lines,
        rts: rts / 1e3,
        temperature: temperature.celsius(),
        marked: None,
        notes: Vec::new(),
    })
}

/// The point at `tension` (N) on state `s` (+ `shift`), strain %, kN.
pub fn point(
    cable: &Cable,
    temperature: Temperature,
    s: &MaterialState,
    shift: f64,
    tension: f64,
) -> Result<[f64; 2], String> {
    let m = Mechanics::from_cable(cable).map_err(|e| e.to_string())?;
    let e = m
        .strain(Force::from_si(tension), temperature, s)
        .map_err(|e| e.to_string())?;
    Ok([(e + shift) * 100.0, tension / 1e3])
}

/// The initial curve of each of the components of `cable` (the outer
/// strands, the core) at `temperature` over the strains of [`curves`],
/// each named: the loads that add up to the whole wire's. Empty for a
/// wire of one component.
pub fn component_curves(cable: &Cable, temperature: Temperature) -> Result<Vec<Curve>, String> {
    if cable.core.is_none() {
        return Ok(Vec::new());
    }
    let whole = curves(cable, temperature, &[])?;
    let m = Mechanics::from_cable(cable).map_err(|e| e.to_string())?;
    let mut out: Vec<(String, Vec<[f64; 2]>)> = ["outer strands", "core"]
        .into_iter()
        .map(|n| (format!("{n}, initial"), Vec::new()))
        .collect();
    for p in &whole.lines[0].1 {
        let loads = m.component_loads(p[0] / 100.0, temperature, &MaterialState::Initial);
        for (line, load) in out.iter_mut().zip(loads) {
            line.1.push([p[0], load / 1e3]);
        }
    }
    Ok(out)
}

/// The width and height of [`svg`], px, and its margins (left, right, top,
/// bottom).
const SIZE: [f64; 2] = [620.0, 300.0];
const MARGINS: [f64; 4] = [46.0, 14.0, 34.0, 32.0];

/// The colour, the width and the dashes of each line of [`svg`]: told apart
/// without colours too.
const STYLES: [(&str, f64, &str); 4] = [
    ("#1f4e9c", 2.0, ""),
    ("#b3541e", 2.0, "7 4"),
    ("#2f7d4f", 1.4, "2 3"),
    ("#6b4a9c", 1.4, "9 3 2 3"),
];

/// The drawing of `lines` (each a name and its points: strain %, tension
/// kN) with the rated tensile strength `rts` (kN), at `temperature` °C.
pub fn svg(lines: &[(String, Vec<[f64; 2]>)], rts: f64, temperature: f64) -> String {
    let points = || lines.iter().flat_map(|l| &l.1);
    let range = |k: usize| {
        points().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p[k]), b.max(p[k]))
        })
    };
    let ((x0, x1), (low, high)) = (range(0), range(1));
    if !(x0.is_finite() && x1 > x0) {
        return String::new();
    }
    // (The outer strands can be in compression.)
    let (y0, y1) = (low.min(0.0), 1.08 * high.max(rts));
    let [left, right, top, bottom] = MARGINS;
    let x = |v: f64| left + (v - x0) / (x1 - x0) * (SIZE[0] - left - right);
    let y = |v: f64| SIZE[1] - bottom - (v - y0) / (y1 - y0) * (SIZE[1] - top - bottom);
    let mut o = format!(
        "<svg viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" font-family=\"sans-serif\" \
         font-size=\"10\" role=\"img\">",
        w = SIZE[0],
        h = SIZE[1]
    );
    let digits = |step: f64| (-step.log10().floor()).max(0.0) as usize;
    let ticks = |a: f64, b: f64| -> (Vec<f64>, usize) {
        let step = grid_step(b - a);
        let first = (a / step - 1e-9).ceil() as i64;
        let last = (b / step + 1e-9).floor() as i64;
        (
            (first..=last).map(|k| k as f64 * step).collect(),
            digits(step),
        )
    };
    let (xs, xd) = ticks(x0, x1);
    let (ys, yd) = ticks(y0, y1);
    o.push_str("<g stroke=\"#e2e2e2\" stroke-width=\"1\">");
    for &v in &xs {
        let _ = write!(
            o,
            "<line x1=\"{0:.1}\" y1=\"{1:.1}\" x2=\"{0:.1}\" y2=\"{2:.1}\"/>",
            x(v),
            y(y1),
            y(y0)
        );
    }
    for &v in &ys {
        let _ = write!(
            o,
            "<line x1=\"{1:.1}\" y1=\"{0:.1}\" x2=\"{2:.1}\" y2=\"{0:.1}\"/>",
            y(v),
            x(x0),
            x(x1)
        );
    }
    o.push_str("</g><g fill=\"#444\">");
    for &v in &xs {
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{v:.xd$}</text>",
            x(v),
            y(y0) + 13.0
        );
    }
    for &v in &ys {
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{v:.yd$}</text>",
            left - 5.0,
            y(v) + 3.5
        );
    }
    let _ = write!(
        o,
        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">Strain (%), at {temperature:.0} °C\
         </text><text x=\"4\" y=\"12\">Tension (kN)</text></g>",
        x((x0 + x1) / 2.0),
        SIZE[1] - 5.0
    );
    let _ = write!(
        o,
        "<line x1=\"{1:.1}\" y1=\"{0:.1}\" x2=\"{2:.1}\" y2=\"{0:.1}\" stroke=\"#a00\" \
         stroke-width=\"1\" stroke-dasharray=\"4 3\"/><text x=\"{3:.1}\" y=\"{4:.1}\" \
         fill=\"#a00\">rated tensile strength</text>",
        y(rts),
        x(x0),
        x(x1),
        x(x0) + 4.0,
        y(rts) - 3.0
    );
    // The lines, and a legend above the frame.
    let mut at = 84.0;
    for (k, (name, line)) in lines.iter().enumerate() {
        let (colour, width, dashes) = STYLES[k % STYLES.len()];
        let style = format!(
            "fill=\"none\" stroke=\"{colour}\" stroke-width=\"{width}\"{}",
            if dashes.is_empty() {
                String::new()
            } else {
                format!(" stroke-dasharray=\"{dashes}\"")
            }
        );
        let _ = write!(o, "<polyline {style} points=\"");
        for p in line {
            let _ = write!(o, "{:.1},{:.1} ", x(p[0]), y(p[1]));
        }
        o.push_str("\"/>");
        let _ = write!(
            o,
            "<line x1=\"{at:.1}\" y1=\"9\" x2=\"{:.1}\" y2=\"9\" {style}/><text x=\"{:.1}\" \
             y=\"12.5\" fill=\"#222\">{}</text>",
            at + 26.0,
            at + 30.0,
            esc(name)
        );
        at += 44.0 + 5.4 * name.chars().count() as f64;
    }
    o.push_str("</svg>");
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::root;

    /// The components' curves add up to the whole wire's, and the drawing
    /// holds every line.
    #[test]
    fn the_components_add_up_and_are_drawn() {
        let lib = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
        let cable = lib.get("acsr-drake-26-7").unwrap();
        let t = Temperature::from_celsius(20.0);
        let whole = curves(cable, t, &[]).unwrap();
        let parts = component_curves(cable, t).unwrap();
        assert_eq!(parts.len(), 2);
        for (k, p) in whole.lines[0].1.iter().enumerate() {
            let sum = parts[0].1[k][1] + parts[1].1[k][1];
            assert!((sum - p[1]).abs() < 1e-9, "{sum} for {}", p[1]);
        }
        let mut lines = whole.lines.clone();
        lines.extend(parts);
        let drawn = svg(&lines, whole.rts, whole.temperature);
        assert_eq!(drawn.matches("<polyline").count(), lines.len());
        assert!(drawn.contains("Strain (%), at 20 °C") && !drawn.contains("NaN"));
    }
}
