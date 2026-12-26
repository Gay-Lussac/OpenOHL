// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How far a check looks (2026-12-26): how far beside the spans' chords
//! points and ground have to be read for a check to see all it looks at
//! ([`read_width`]), and how far beside a wire a rule needs the ground
//! ([`ground_needed`]) or the points ([`points_needed`]). A width chosen beforehand (60 m by default) is
//! enough only while the wires' swing and the distance required stay
//! within it; what lay beyond was not looked at and not said.

use std::collections::HashMap;

use ohl_line::{JumperEnd, Line};

use crate::checks::{Wire, plan_reach};
use crate::geometry::{P3, closest_on_segment, distance};
use crate::rules::{Rule, Target};

fn flat(p: P3) -> P3 {
    [p[0], p[1], 0.0]
}

/// The chords of a line's spans in plan (wire point to wire point), as a
/// corridor along the spans is about them, and the ends of its jumpers.
pub struct Chords<'l> {
    spans: HashMap<(&'l str, usize), [P3; 2]>,
    jumpers: HashMap<&'l str, [P3; 2]>,
}

impl<'l> Chords<'l> {
    /// Of `line`.
    ///
    /// Cost: a look at each structure and each section's points once.
    pub fn of(line: &'l Line) -> Self {
        let mut structures: HashMap<&str, &ohl_line::Structure> = HashMap::new();
        for s in &line.structures {
            structures.entry(s.id.as_str()).or_insert(s);
        }
        let at = |structure: &str, set: u32| -> Option<P3> {
            Some(flat(structures.get(structure)?.wire_at_set(set)?.position))
        };
        let mut spans = HashMap::new();
        for s in &line.sections {
            for (k, w) in s.points.windows(2).enumerate() {
                if let (Some(a), Some(b)) =
                    (at(&w[0].structure, w[0].set), at(&w[1].structure, w[1].set))
                {
                    spans.entry((s.id.as_str(), k)).or_insert([a, b]);
                }
            }
        }
        let end = |e: &JumperEnd| match e {
            JumperEnd::Wire(p) => at(&p.structure, p.set),
            JumperEnd::Tap { .. } => None,
        };
        let jumpers = line
            .jumpers
            .iter()
            .filter_map(|j| Some((j.id.as_str(), [end(&j.from)?, end(&j.to)?])))
            .collect();
        Self { spans, jumpers }
    }

    /// How far a point of span `span` of `section` (`jumper:<id>`: of the
    /// jumper) lies in plan from the chords, m: from its own span's, a
    /// jumper's from the nearer of the two wire points it joins (ends of
    /// chords); of a wire not known by these (a jumper from a tap) from the
    /// nearest chord there is. 0 on a line without spans.
    pub fn off(&self, section: &str, span: usize) -> Box<dyn Fn(P3) -> f64 + '_> {
        if let Some(j) = section.strip_prefix("jumper:") {
            if let Some(&[a, b]) = self.jumpers.get(j) {
                return Box::new(move |p| distance(flat(p), a).min(distance(flat(p), b)));
            }
        } else if let Some(&[a, b]) = self.spans.get(&(section, span)) {
            return Box::new(move |p| distance(flat(p), closest_on_segment(flat(p), a, b).0));
        }
        Box::new(|p| {
            self.spans
                .values()
                .map(|&[a, b]| distance(flat(p), closest_on_segment(flat(p), a, b).0))
                .reduce(f64::min)
                .unwrap_or(0.0)
        })
    }

    /// How far the centre line of `wire` lies in plan from the chords at
    /// most, m ([`Chords::off`]).
    pub fn spread(&self, wire: &Wire) -> f64 {
        let off = self.off(&wire.section, wire.span);
        wire.points.iter().map(|p| off(*p)).fold(0.0, f64::max)
    }
}

/// How far beside the chords of `line`'s spans, in plan, points and ground
/// have to be read for `rules` to see all they look at from `wires`, m:
/// over the wires, the farthest a rule to the ground or to points looks
/// from the wire at its voltage ([`plan_reach`]) and how far the wire hangs
/// or swings from its chord ([`Chords::spread`]). 0: no such rule.
pub fn read_width<'a>(
    line: &Line,
    rules: impl IntoIterator<Item = &'a Rule>,
    wires: impl IntoIterator<Item = &'a Wire>,
) -> f64 {
    let rules: Vec<&Rule> = rules
        .into_iter()
        .filter(|r| matches!(r.target, Target::Ground | Target::Points { .. }))
        .collect();
    if rules.is_empty() {
        return 0.0;
    }
    let chords = Chords::of(line);
    wires
        .into_iter()
        .filter(|w| !w.points.is_empty())
        .filter_map(|w| {
            let looks = rules
                .iter()
                .filter(|r| r.checks_voltage(w.kv()) && r.wires.takes(&w.section))
                .map(|r| plan_reach(r, w, f64::INFINITY, [true, true]))
                .reduce(f64::max)?;
            Some(looks + chords.spread(w))
        })
        .fold(0.0, f64::max)
}

/// How far beside the centre line of `wire`, in plan, `rule` needs the
/// ground, m: the radial distance it requires (from the wire's outer
/// surface), and the band its vertical distance is taken in. None: under
/// the wire alone.
pub fn ground_needed(rule: &Rule, wire: &Wire) -> Option<f64> {
    let required = wire.required(rule);
    let radial = required.radial.map_or(0.0, |r| r + wire.outer_radius());
    let band = required.band.unwrap_or(rule.vertical_band);
    Some(radial.max(band)).filter(|r| *r > 0.0)
}

/// How far beside the centre line of `wire`, in plan, `rule` to points
/// needs the points, m ([`ground_needed`]; 0: under the wire alone).
pub fn points_needed(rule: &Rule, wire: &Wire) -> f64 {
    ground_needed(rule, wire).unwrap_or(0.0)
}

/// Points are read again farther out to the next this many metres, so that
/// weather cases swinging a little farther each are not each read for.
const READ_STEP: f64 = 10.0;

/// How far beside the chords to read again where `read` m is not as far as
/// the `width` m looked at ([`read_width`]), m; none: it is.
pub fn read_again(width: f64, read: f64) -> Option<f64> {
    (width > read).then(|| (width / READ_STEP).ceil() * READ_STEP)
}

/// Said where more was read than the width asked for (`asked`, m, in words
/// `words`: `--corridor 60 m`).
pub fn read_within(width: f64, asked: f64, words: &str) -> Option<String> {
    (width > asked).then(|| {
        format!(
            "read within {width:.1} m of the spans' chords, as far as the check looks ({words})"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RuleSet;

    fn wire(section: &str, points: Vec<P3>) -> Wire {
        Wire {
            section: section.into(),
            span: 0,
            circuit: "c".into(),
            phase: "L1".into(),
            points,
            ends: vec![],
            potential: Some(ohl_line::electrical::Potential {
                kind: ohl_line::electrical::SystemKind::Ac,
                nominal_kv: 380.0,
                frequency_hz: Some(50.0),
                to_earth: [380.0 / 3f64.sqrt(), 0.0],
            }),
            bundle: vec![[0.2, 0.0], [-0.2, 0.0]],
            surface_radius: 0.01,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    /// Two spans along x from A over B to C and a jumper at B.
    fn line() -> Line {
        Line::from_json(
            r#"{
  "format": "ohl-line", "version": 17, "name": "reach", "crs": "local",
  "structures": [
    {"id": "A", "position": [0, 0, 0], "wires": [{"label": "W", "position": [0, 0, 20], "set": 1}]},
    {"id": "B", "position": [100, 0, 0], "wires": [
      {"label": "W", "position": [98, 0, 20], "set": 1},
      {"label": "V", "position": [102, 0, 20], "set": 2}]},
    {"id": "C", "position": [200, 0, 0], "wires": [{"label": "W", "position": [200, 0, 20], "set": 2}]}
  ],
  "sections": [
    {"id": "S", "cable": "x", "circuit_name": "c", "phase_label": "L1",
     "points": [{"structure": "A", "set": 1}, {"structure": "B", "set": 1}],
     "stringing": {"kind": "tension", "horizontal_tension": 1000, "temperature": 15}},
    {"id": "R", "cable": "x", "circuit_name": "c", "phase_label": "L1",
     "points": [{"structure": "B", "set": 2}, {"structure": "C", "set": 2}],
     "stringing": {"kind": "tension", "horizontal_tension": 1000, "temperature": 15}}
  ],
  "jumpers": [
    {"id": "J", "cable": "x", "from": {"structure": "B", "set": 1},
     "to": {"structure": "B", "set": 2}, "length": 5, "temperature": 15}
  ]
}"#,
        )
        .unwrap()
    }

    /// By hand: a wire blown 9 m out at mid-span; a jumper blown 1.5 m out
    /// half way between its ends 2 m on each side, 2.5 m from them; a wire
    /// of no span known from the nearest chord.
    #[test]
    fn how_far_a_wire_lies_from_its_chord() {
        let line = line();
        let chords = Chords::of(&line);
        let blown = wire(
            "S",
            vec![[0.0, 0.0, 20.0], [49.0, 9.0, 12.0], [98.0, 0.0, 20.0]],
        );
        assert_eq!(chords.spread(&blown), 9.0);
        let jumper = vec![[98.0, 0.0, 20.0], [100.0, 1.5, 18.0], [102.0, 0.0, 20.0]];
        assert_eq!(chords.spread(&wire("jumper:J", jumper.clone())), 2.5);
        assert_eq!(chords.spread(&wire("jumper:tapped", jumper)), 2.5);
    }

    /// 5 m and 0.02 m/kV at 380 kV: 12.6 m, 5 m of search margin and 0.21 m
    /// to the bundle's surface beside a wire 9 m out: 26.81 m; the rule
    /// between wires and one for another voltage do not count. The ground is
    /// needed as far as required, without the margin.
    #[test]
    fn the_width_read_by_hand() {
        let rules = RuleSet::parse(
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"t\"\n\
             [[rule]]\nname = \"G\"\ntarget = \"ground\"\n\
             radial = { base = \"5 m\", per_kv = 0.02 }\n\
             [[rule]]\nname = \"110\"\ntarget = \"ground\"\nradial = \"40 m\"\n\
             voltages = [110]\n\
             [[rule]]\nname = \"W\"\ntarget = \"same_line\"\nradial = \"50 m\"\n\
             [[rule]]\nname = \"V\"\ntarget = \"ground\"\nvertical = \"8 m\"\n",
        )
        .unwrap()
        .rules;
        let line = line();
        let blown = wire(
            "S",
            vec![[0.0, 0.0, 20.0], [49.0, 9.0, 12.0], [98.0, 0.0, 20.0]],
        );
        let width = |rules: &[Rule]| read_width(&line, rules, std::slice::from_ref(&blown));
        assert!((width(&rules) - 26.81).abs() < 1e-3, "{}", width(&rules));
        assert_eq!(width(&rules[2..3]), 0.0);
        assert!((ground_needed(&rules[0], &blown).unwrap() - 12.81).abs() < 1e-9);
        assert_eq!(ground_needed(&rules[3], &blown), None);
        assert_eq!(read_within(60.0, 60.0, "--corridor 60 m"), None);
        assert_eq!(read_again(60.0, 60.0), None);
        assert_eq!(read_again(60.1, 60.0), Some(70.0));
    }
}
