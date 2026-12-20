// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How the wires are drawn (Project › Sections › Display options, each user's own):
//! coloured by circuit (each section's colour, else its phase's) or by
//! system (the system's colour, each phase in its own line code: the
//! first solid, the second ·–·–, the third ·––·––), and the direction of
//! each section and jumper in its circuit as arrows.

use std::collections::HashMap;

use ohl_line::Line;

/// What gives the wires their colour.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Coloring {
    /// Each section's colour (a circuit's sections share one), else its
    /// phase's.
    #[default]
    Circuits,
    /// Its system's colour, its phase in a line code; earth wires grey.
    Systems,
}

/// A line code's pattern in units (on, off, on, off…): `-` (or nothing)
/// solid, else each `.` a dot (1 unit) and each `-` a dash (5), each
/// followed by a gap (1.5), repeated.
pub fn pattern(code: &str) -> Vec<f64> {
    if code.trim().is_empty() || code.trim() == "-" {
        return Vec::new();
    }
    code.trim()
        .chars()
        .filter_map(|c| match c {
            '.' => Some(1.0),
            '-' => Some(5.0),
            _ => None,
        })
        .flat_map(|on| [on, 1.5])
        .collect()
}

/// A wire's colour and line code pattern (empty: solid).
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// Colour.
    pub color: [u8; 3],
    /// Line code ([`pattern`]).
    pub pattern: Vec<f64>,
}

/// The styles of a line's sections and jumpers, and their directions.
#[derive(Debug, Clone, Default)]
pub struct Styles {
    sections: HashMap<String, Style>,
    jumpers: HashMap<String, Style>,
    /// Directions in their circuits, once asked ([`Styles::directions`]).
    directions: std::sync::OnceLock<ohl_line::electrical::Directions>,
}

impl Styles {
    /// Styles of `line` coloured as `coloring` says (with the line's
    /// lookups open: each jumper's section looked up, not searched for;
    /// O17 phase W's question 27).
    pub fn new(line: &Line, coloring: Coloring) -> Self {
        ohl_line::lookups::indexed(line, None, || Self::made(line, coloring))
    }

    /// [`Styles::new`] within the line's lookups.
    fn made(line: &Line, coloring: Coloring) -> Self {
        let phases = match coloring {
            Coloring::Systems => line.section_phases().unwrap_or_default(),
            Coloring::Circuits => Default::default(),
        };
        let grey = crate::scene::rgb(ohl_line::NEUTRAL_COLOR);
        let style = |s: &ohl_line::Section| match coloring {
            Coloring::Circuits => Style {
                color: crate::scene::rgb(&line.section_color(s)),
                pattern: Vec::new(),
            },
            Coloring::Systems => match phases.get(&s.id).copied().flatten() {
                Some((k, p)) => Style {
                    color: crate::scene::rgb(&line.system_color(k)),
                    pattern: pattern(&line.systems[k].line_code(p)),
                },
                None => Style {
                    color: grey,
                    pattern: Vec::new(),
                },
            },
        };
        let sections: HashMap<String, Style> = line
            .sections
            .iter()
            .map(|s| (s.id.clone(), style(s)))
            .collect();
        let jumpers = line
            .jumpers
            .iter()
            .filter_map(|j| {
                let mut st = sections.get(&line.jumper_section(j)?.id).cloned()?;
                if coloring == Coloring::Circuits
                    && let Some(c) = &j.color
                {
                    st.color = crate::scene::rgb(c);
                }
                Some((j.id.clone(), st))
            })
            .collect();
        Self {
            sections,
            jumpers,
            directions: Default::default(),
        }
    }

    /// The directions of `line`'s (the line these are of) sections and
    /// jumpers in their circuits: worked out when first asked, that is
    /// with the arrows shown (2026-12-17: before, after every edit, most
    /// of the colours' time on a country network).
    pub fn directions(&self, line: &Line) -> &ohl_line::electrical::Directions {
        self.directions
            .get_or_init(|| ohl_line::electrical::directions(line))
    }

    /// A section's style.
    pub fn section(&self, id: &str) -> Style {
        self.sections.get(id).cloned().unwrap_or(Style {
            color: [176, 184, 192],
            pattern: Vec::new(),
        })
    }

    /// A jumper's style.
    pub fn jumper(&self, id: &str) -> Style {
        self.jumpers.get(id).cloned().unwrap_or(Style {
            color: [200, 200, 200],
            pattern: Vec::new(),
        })
    }
}

/// The styles kept between frames (2D views), taken again when what they
/// follow changes: the sections' circuits, phases, systems, colours and
/// points, the jumpers, the systems, the chosen circuit starts — from
/// those the model keeps for its line's version
/// ([`crate::model::Model::wire_styles`], shared with the 3D view; O17
/// phase W's question 27: each view made its own before).
#[derive(Debug, Default)]
pub struct StyleCache {
    key: Option<u64>,
    styles: std::sync::Arc<Styles>,
}

impl StyleCache {
    /// What the styles were last made from (a hash; none before).
    pub fn key(&self) -> Option<u64> {
        self.key
    }

    /// The styles of `line` (`model`'s line, or a line it shows) coloured
    /// as `coloring` says.
    pub fn get(
        &mut self,
        model: &crate::model::Model,
        line: &Line,
        coloring: Coloring,
    ) -> std::sync::Arc<Styles> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        coloring.hash(&mut h);
        // The line worked on: by its version (2026-12-17: every section
        // and jumper read in every frame, 5 ms on a country network).
        if std::ptr::eq(line, &*model.line) && !crate::kept::searched() {
            model.line_version.hash(&mut h);
            return self.kept_as(h.finish(), model, line, coloring);
        }
        for s in &line.sections {
            (
                &s.id,
                &s.circuit_name,
                &s.phase_label,
                &s.system,
                &s.color,
                &s.points,
            )
                .hash(&mut h);
        }
        for j in &line.jumpers {
            (&j.id, &j.from, &j.to, &j.color).hash(&mut h);
        }
        for s in &line.systems {
            (&s.id, &s.color).hash(&mut h);
            for p in &s.phases {
                (&p.label, &p.code).hash(&mut h);
            }
        }
        line.circuit_starts.hash(&mut h);
        self.kept_as(h.finish(), model, line, coloring)
    }

    /// The styles kept for `key`, else made.
    fn kept_as(
        &mut self,
        key: u64,
        model: &crate::model::Model,
        line: &Line,
        coloring: Coloring,
    ) -> std::sync::Arc<Styles> {
        if self.key != Some(key) {
            self.styles = model.wire_styles(line, coloring);
            self.key = Some(key);
        }
        self.styles.clone()
    }
}

/// `points` cut into the dashes of a line code's `pattern` ([`pattern`]),
/// `unit` long each unit (the same unit as the points: metres in 3D,
/// pixels on screen); solid: the polyline itself.
pub fn dashes(points: &[[f64; 3]], pattern: &[f64], unit: f64) -> Vec<Vec<[f64; 3]>> {
    if pattern.is_empty() || points.len() < 2 || unit <= 0.0 {
        return vec![points.to_vec()];
    }
    let lengths: Vec<f64> = pattern.iter().map(|u| u * unit).collect();
    let (mut out, mut current) = (Vec::new(), vec![points[0]]);
    let (mut k, mut left, mut on) = (0, lengths[0], true);
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
        let mut at = 0.0;
        while d - at > left {
            at += left;
            let p = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * at / d);
            if on {
                current.push(p);
                out.push(std::mem::take(&mut current));
            } else {
                current = vec![p];
            }
            on = !on;
            k = (k + 1) % lengths.len();
            left = lengths[k];
        }
        left -= d - at;
        if on {
            current.push(b);
        } else {
            current = vec![b];
        }
    }
    if on && current.len() > 1 {
        out.push(current);
    }
    out
}

/// An arrow head (two short lines) at the middle of `points` (by length),
/// pointing along them (`forward`) or back; `size` long, opened in the
/// plane of `side` (a direction across the polyline). `None`: too short.
pub fn chevron(
    points: &[[f64; 3]],
    forward: bool,
    size: f64,
    side: impl Fn([f64; 3]) -> [f64; 3],
) -> Option<[[[f64; 3]; 2]; 2]> {
    let lengths: Vec<f64> = points
        .windows(2)
        .map(|w| {
            (0..3)
                .map(|i| (w[1][i] - w[0][i]).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .collect();
    let total: f64 = lengths.iter().sum();
    if total < 1e-9 {
        return None;
    }
    let (mut run, mut k) = (0.0, 0);
    while k + 1 < lengths.len() && run + lengths[k] < total / 2.0 {
        run += lengths[k];
        k += 1;
    }
    let (a, b) = (points[k], points[k + 1]);
    let t = [0, 1, 2].map(|i| (b[i] - a[i]) / lengths[k].max(1e-12));
    let f = ((total / 2.0 - run) / lengths[k].max(1e-12)).clamp(0.0, 1.0);
    let mid = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * f);
    let t = if forward { t } else { t.map(|v| -v) };
    let s = side(t);
    let tip = [0, 1, 2].map(|i| mid[i] + t[i] * size / 2.0);
    let leg = |sign: f64| [0, 1, 2].map(|i| mid[i] - t[i] * size / 2.0 + sign * s[i] * size / 2.0);
    Some([[leg(1.0), tip], [leg(-1.0), tip]])
}

/// Across a direction, horizontally (3D and plan); straight up for a
/// vertical one.
pub fn across(t: [f64; 3]) -> [f64; 3] {
    let n = t[0].hypot(t[1]);
    if n < 1e-9 {
        [1.0, 0.0, 0.0]
    } else {
        [-t[1] / n, t[0] / n, 0.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_codes_cut_a_wire_into_dashes() {
        let line = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [22.0, 0.0, 0.0]];
        assert_eq!(dashes(&line, &pattern("-"), 1.0), vec![line.clone()]);
        // ·–·–: 1 on, 1.5 off, 5 on, 1.5 off (9 a period).
        assert_eq!(pattern(".-"), vec![1.0, 1.5, 5.0, 1.5]);
        let d = dashes(&line, &pattern(".-"), 1.0);
        let len = |p: &Vec<[f64; 3]>| p.last().unwrap()[0] - p[0][0];
        // [0, 1], [2.5, 7.5], [9, 10], [11.5, 16.5], [18, 19], [20.5, 22].
        assert_eq!(d.len(), 6);
        assert!((len(&d[0]) - 1.0).abs() < 1e-9 && (len(&d[1]) - 5.0).abs() < 1e-9);
        assert!((d[1][0][0] - 2.5).abs() < 1e-9);
        // A dash across the bend keeps the corner.
        assert!(d.iter().any(|p| p.len() == 3));
        // ·––·––: two dashes after the dot.
        let d = dashes(&line, &pattern(".--"), 1.0);
        assert!((len(&d[2]) - 5.0).abs() < 1e-9 && (len(&d[3]) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_chevron_points_along_or_back() {
        let line = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let [a, b] = chevron(&line, true, 2.0, across).unwrap();
        assert_eq!(a[1], [6.0, 0.0, 0.0]);
        assert_eq!((a[0], b[0]), ([4.0, 1.0, 0.0], [4.0, -1.0, 0.0]));
        let [a, _] = chevron(&line, false, 2.0, across).unwrap();
        assert_eq!(a[1], [4.0, 0.0, 0.0]);
    }
}
