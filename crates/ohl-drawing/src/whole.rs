// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A line and its solved wires looked up once for the drawings of its
//! alignments ([`Whole`]; 2026-12-17). The profile draws every alignment
//! one after another: each went through every section, span, jumper and
//! structure of the line, and found each section by a search from the
//! front (80 s on a country network). Here each alignment looks only at
//! what stands on it or passes near it; what is drawn is the same, in the
//! same order.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_line::{AlignmentView, Jumper, Line, Point, Section};
use ohl_terrain::Terrain;

use crate::{
    AlignmentMark, CircuitInfo, Mark, Options, ProfileLines, RouteDrawing, mark_of, trace_of,
};

/// The side of the squares the line is looked up by, m.
const CELL: f64 = 1_000.0;

/// Objects by the squares of the plan their points' boxes touch.
#[derive(Debug, Default)]
struct Cells {
    by: HashMap<[i64; 2], Vec<usize>>,
    /// How many objects there are.
    len: usize,
    /// Those of a box without end (a point not a number) or of too many
    /// squares: looked at always.
    always: Vec<usize>,
}

impl Cells {
    /// Object `k`, the next, with `points`.
    fn add<'p>(&mut self, k: usize, points: impl Iterator<Item = &'p Point>) {
        self.len = self.len.max(k + 1);
        let Some(of) = Self::squares(points, 0.0) else {
            self.always.push(k);
            return;
        };
        for c in of {
            self.by.entry(c).or_default().push(k);
        }
    }

    /// The squares of the box of `points` grown by `by`; none: more than
    /// a thousand, or no box.
    fn squares<'p>(points: impl Iterator<Item = &'p Point>, by: f64) -> Option<Vec<[i64; 2]>> {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in points {
            if !(p[0].is_finite() && p[1].is_finite()) {
                return None;
            }
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        let at = |v: f64| (v / CELL).floor();
        let (a, b) = (lo.map(|v| at(v - by)), hi.map(|v| at(v + by)));
        let n = (b[0] - a[0] + 1.0) * (b[1] - a[1] + 1.0);
        if !(1.0..=1_000.0).contains(&n) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation)]
        let (a, b) = (a.map(|v| v as i64), b.map(|v| v as i64));
        Some(
            (a[0]..=b[0])
                .flat_map(|x| (a[1]..=b[1]).map(move |y| [x, y]))
                .collect(),
        )
    }

    /// The objects that can be within `by` of the polyline `centre`, in
    /// their order.
    fn near(&self, centre: &[Point], by: f64) -> Vec<usize> {
        let mut squares = HashSet::new();
        for w in centre.windows(2) {
            // (A long piece in parts: the box of a slanted one is wide.)
            let n = ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) / (4.0 * CELL)).ceil();
            if !(n.is_finite() && n < 1_000.0) {
                return (0..self.len).collect();
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let n = (n as usize).max(1);
            #[allow(clippy::cast_precision_loss)]
            let at = |k: usize| {
                let t = k as f64 / n as f64;
                [
                    w[0][0] + t * (w[1][0] - w[0][0]),
                    w[0][1] + t * (w[1][1] - w[0][1]),
                    0.0,
                ]
            };
            for k in 0..n {
                match Self::squares([at(k), at(k + 1)].iter(), by) {
                    Some(c) => squares.extend(c),
                    None => return (0..self.len).collect(),
                }
            }
        }
        let mut out = self.always.clone();
        out.extend(squares.iter().filter_map(|c| self.by.get(c)).flatten());
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// A solved span: its shape, place, section and end structures.
#[derive(Debug, Clone, Copy)]
struct Span<'a> {
    shape: &'a SectionShape,
    k: usize,
    section: &'a Section,
    ends: [&'a str; 2],
}

/// A solved jumper, the line's own, and the structures at its ends.
#[derive(Debug)]
struct Jumped<'a> {
    shape: &'a JumperShape,
    def: &'a Jumper,
    ends: Vec<String>,
}

/// A line and its solved wires, looked up once for the drawings of its
/// alignments ([`Whole::build`]).
///
/// Expected cost: one pass over the line (about 0.2 s for 30 000
/// sections), then what stands on and near each alignment.
#[derive(Debug)]
pub struct Whole<'a> {
    line: &'a Line,
    electrical: Arc<Electrical>,
    span: Vec<Span<'a>>,
    jumper: Vec<Jumped<'a>>,
    /// The spans ending at each structure.
    spans_at: HashMap<&'a str, Vec<usize>>,
    /// The jumpers with an end at each structure.
    jumpers_at: HashMap<String, Vec<usize>>,
    structures: Cells,
    spans: Cells,
    jumpers: Cells,
}

/// What the drawings take of a line's systems and circuits: the potential
/// of each section and the circuits. Worked out from the whole line (a
/// fifth of a route's drawing on a country network): kept by a caller
/// while the line is the same ([`Whole::with`]).
#[derive(Debug, Default)]
pub struct Electrical {
    potentials: BTreeMap<String, Option<ohl_line::electrical::Potential>>,
    circuits: Vec<CircuitInfo>,
}

impl Electrical {
    /// Those of `line`.
    pub fn of(line: &Line) -> Self {
        ohl_line::lookups::indexed(line, None, || Self {
            // (Voltages are for the styles only: a line whose systems do
            // not read is drawn without them.)
            potentials: line.potentials().unwrap_or_default(),
            circuits: circuits(line),
        })
    }
}

impl<'a> Whole<'a> {
    /// `line` with its solved `shapes` and `jumpers`.
    pub fn of(
        line: &'a Line,
        shapes: impl IntoIterator<Item = &'a SectionShape>,
        jumpers: &'a [JumperShape],
    ) -> Self {
        ohl_line::lookups::indexed(line, None, || {
            Self::with(line, shapes, jumpers, Arc::new(Electrical::of(line)))
        })
    }

    /// [`Whole::of`] with the line's [`Electrical`] (`electrical`: those of
    /// `line`, kept).
    pub fn with(
        line: &'a Line,
        shapes: impl IntoIterator<Item = &'a SectionShape>,
        jumpers: &'a [JumperShape],
        electrical: Arc<Electrical>,
    ) -> Self {
        ohl_line::lookups::indexed(line, None, || Self::made(line, shapes, jumpers, electrical))
    }

    fn made(
        line: &'a Line,
        shapes: impl IntoIterator<Item = &'a SectionShape>,
        jumpers: &'a [JumperShape],
        electrical: Arc<Electrical>,
    ) -> Self {
        let mut out = Self {
            line,
            electrical,
            span: Vec::new(),
            jumper: Vec::new(),
            spans_at: HashMap::new(),
            jumpers_at: HashMap::new(),
            structures: Cells::default(),
            spans: Cells::default(),
            jumpers: Cells::default(),
        };
        for (k, s) in line.structures.iter().enumerate() {
            out.structures.add(k, std::iter::once(&s.position));
        }
        for shape in shapes {
            let Some(section) = line.section_by_id(&shape.section) else {
                continue;
            };
            for (k, s) in shape.spans.iter().enumerate() {
                let ends = [k, k + 1].map(|k| section.points[k].structure.as_str());
                let n = out.span.len();
                out.spans.add(n, s.points.iter());
                for (i, e) in ends.into_iter().enumerate() {
                    if i == 0 || ends[0] != e {
                        out.spans_at.entry(e).or_default().push(n);
                    }
                }
                out.span.push(Span {
                    shape,
                    k,
                    section,
                    ends,
                });
            }
        }
        for shape in jumpers {
            let Some(def) = line.jumper_by_id(&shape.jumper) else {
                continue;
            };
            let ends: Vec<String> = [&def.from, &def.to]
                .into_iter()
                .flat_map(|e| line.end_structures(e))
                .collect();
            let n = out.jumper.len();
            out.jumpers.add(n, shape.points.iter());
            for e in &ends {
                let at = out.jumpers_at.entry(e.clone()).or_default();
                if at.last() != Some(&n) {
                    at.push(n);
                }
            }
            out.jumper.push(Jumped { shape, def, ends });
        }
        out
    }

    /// Collects the drawing data of `route`, as [`crate::build`].
    pub fn build(
        &self,
        route: &AlignmentView,
        terrain: Option<&Terrain>,
        markers: &[(Point, String)],
        options: &Options,
    ) -> Result<RouteDrawing, String> {
        let line = self.line;
        let centre = route.centreline(line);
        let on_centre = crate::along::Centre::of(&centre);
        let stations = route.stations(line).map_err(|e| e.to_string())?;
        let to_route = |p: &Point| {
            let (s, o) = on_centre.project(*p);
            [s, o, p[2]]
        };
        // Within the line width beside the centreline (not beyond its ends).
        let width = options.plan_half_width;
        let within = |p: &Point| {
            let (s, o) = on_centre.project(*p);
            o.abs() <= width && {
                let back = ohl_line::route::point_at(&centre, s, o);
                (back[0] - p[0]).hypot(back[1] - p[1]) < 0.01 * width.max(1.0)
            }
        };
        // Where something within the line width can be: around each piece of
        // the centreline (a little wider than `within` takes).
        let reach = 1.02 * width.max(0.0) + 1.0;
        // (Looked up on this thread, projected side by side.)
        let own_structures: Vec<(&ohl_line::Structure, bool)> = route
            .structures
            .iter()
            .filter_map(|id| line.structure(id))
            .map(|s| (s, route.is_away(&s.id)))
            .collect();
        let mut structures: Vec<Mark> =
            crate::par_map(&own_structures, |(s, away)| mark_of(s, &on_centre, *away));
        // The line's other structures within the line width: drawn too.
        let own: HashSet<&str> = route.structures.iter().map(String::as_str).collect();
        structures.extend(
            self.structures
                .near(&centre, reach)
                .into_iter()
                .map(|k| &line.structures[k])
                .filter(|s| !own.contains(s.id.as_str()) && within(&s.position))
                .map(|s| Mark {
                    beside: true,
                    ..mark_of(s, &on_centre, true)
                }),
        );
        // Spans of the route: along its run on the alignment (consecutive,
        // or over another line's structure standing under the span), and
        // those to a structure of the route away from it (a connection beside
        // the line: projected), which do not break the run.
        let on = |s: &str| own.contains(s);
        let consecutive = |a: &str, b: &str| {
            route.along(line, a, b) || (on(a) && on(b) && (route.is_away(a) || route.is_away(b)))
        };
        // Only the spans at a structure of the route, and those that pass near
        // it, are looked at (2026-12-17): the others are neither.
        let mut wires = Vec::new();
        let mut looked: BTreeSet<usize> = self.spans.near(&centre, reach).into_iter().collect();
        looked.extend(own.iter().filter_map(|s| self.spans_at.get(s)).flatten());
        for n in looked {
            let Span {
                shape,
                k,
                section,
                ends: [a, b],
            } = self.span[n];
            let span = &shape.spans[k];
            // Along the route, or another span passing within the line
            // width (a crossing or a connection: cut there when shown).
            if consecutive(a, b) || span.points.iter().any(within) {
                wires.push(trace_of(
                    Some(section),
                    &self.electrical.potentials,
                    format!(
                        "{} span {k} ({} {})",
                        section.id, section.circuit_name, section.phase_label
                    ),
                    line.section_color(section),
                    &span.points,
                    &on_centre,
                ));
            }
        }
        let mut looked: BTreeSet<usize> = self.jumpers.near(&centre, reach).into_iter().collect();
        looked.extend(own.iter().filter_map(|s| self.jumpers_at.get(*s)).flatten());
        for n in looked {
            let Jumped {
                shape: j,
                def,
                ends,
            } = &self.jumper[n];
            if ends.iter().any(|s| own.contains(s.as_str())) || j.points.iter().any(within) {
                let section = line.jumper_section(def);
                let color = def.color.clone().unwrap_or_else(|| {
                    section.map_or(ohl_line::NEUTRAL_COLOR.to_owned(), |s| {
                        line.section_color(s)
                    })
                });
                wires.push(trace_of(
                    section,
                    &self.electrical.potentials,
                    format!("jumper {}", j.jumper),
                    color,
                    &j.points,
                    &on_centre,
                ));
            }
        }
        let ground = terrain.map_or_else(Vec::new, |t| crate::ground_profile(&centre, 0.0, t));
        let sides = terrain.map_or_else(Vec::new, |t| {
            options
                .side_offsets
                .iter()
                .map(|&o| (o, crate::ground_profile(&centre, o, t)))
                .collect()
        });
        // The ground along the corridor's edges: near side first.
        let mode = options.profile_line_mode();
        let corridor_ground = match (terrain, options.corridor.filter(|w| *w > 0.0)) {
            (Some(t), Some(w))
                if options.template.corridor.profile && mode == ProfileLines::Corridor =>
            {
                let near = options.template.corridor.near_offset(w);
                [near, -near]
                    .into_iter()
                    .map(|o| (o, crate::ground_profile(&centre, o, t)))
                    .collect()
            }
            _ => Vec::new(),
        };
        // The side lines at a distance from the axis (those under the lowest
        // arm need the wires in still air: `set_lowest_arm_lines`).
        let profile_lines = match mode {
            ProfileLines::Distance(w) if options.template.corridor.profile => {
                crate::side_lines::at_distance(options, w, crate::polyline_length(&centre), |o| {
                    terrain.map_or_else(Vec::new, |t| crate::ground_profile(&centre, o, t))
                })
            }
            _ => Vec::new(),
        };
        let markers = markers
            .iter()
            .map(|(p, label)| (to_route(p), label.clone()))
            .filter(|(q, _)| q[1].abs() <= options.plan_half_width.max(100.0))
            .collect();
        let mut alignment: Vec<AlignmentMark> = route
            .alignment
            .iter()
            .map(|p| AlignmentMark {
                id: p.id.clone(),
                station: on_centre.project(p.position).0,
                structure: p.structure.clone(),
            })
            .collect();
        alignment.sort_by(|a, b| a.station.total_cmp(&b.station));
        Ok(RouteDrawing {
            route: route.id.clone(),
            name: route.name.clone(),
            length: crate::polyline_length(&centre),
            alignment,
            centreline: centre,
            stations,
            stationings: vec![(0.0, route.stationing.clone())],
            structures,
            ground,
            sides,
            wires,
            circuits: self.electrical.circuits.clone(),
            isoclearance: Vec::new(),
            markers,
            versions: Vec::new(),
            clearances: Vec::new(),
            corridor_ground,
            profile_lines,
            profile_line_notes: Vec::new(),
            not_drawn: Vec::new(),
            height_notes: Vec::new(),
            lidar: Vec::new(),
            stringing: Vec::new(),
            sags: Vec::new(),
            background: Arc::default(),
            key_background: Arc::default(),
            map_background: Arc::default(),
            photo: None,
        })
    }
}

/// The line's circuits, each once, as its first section gives them.
fn circuits(line: &Line) -> Vec<CircuitInfo> {
    let mut phases: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for s in &line.sections {
        phases
            .entry(s.circuit_name.as_str())
            .or_default()
            .insert(s.phase_label.as_str());
    }
    let mut seen = HashSet::new();
    // C3's question 24: each section's wire as its route's library set
    // reads it.
    let route_wires = line.route_wires();
    let mut out = Vec::new();
    for (s, wire) in line.sections.iter().zip(&route_wires.sections) {
        if s.circuit_name.is_empty() || !seen.insert(s.circuit_name.as_str()) {
            continue;
        }
        let system = s
            .system
            .as_deref()
            .and_then(|id| line.systems.iter().find(|x| x.id == id));
        out.push(CircuitInfo {
            conductor: format!(
                "{}×{}×{}",
                phases[s.circuit_name.as_str()].len(),
                s.bundle.max(1),
                wire
            ),
            name: s.circuit_name.clone(),
            owner: system.map_or_else(String::new, |x| x.owner.clone()),
            number: system.map_or_else(String::new, |x| x.number.clone()),
            voltage_kv: system.map(|x| x.voltage_kv),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is drawn of an alignment is the same, in the same order, as
    /// when every structure, span and jumper of the line is looked at: on
    /// the line's own alignments and on others beside, across and away
    /// from it, at several widths.
    #[test]
    fn looking_near_an_alignment_finds_what_looking_everywhere_does() {
        let (line, shapes, jumpers, terrain) = crate::tests::solved();
        let near = Whole::of(&line, &shapes, &jumpers);
        let mut everywhere = Whole::of(&line, &shapes, &jumpers);
        everywhere.structures.always = (0..line.structures.len()).collect();
        everywhere.spans.always = (0..everywhere.span.len()).collect();
        everywhere.jumpers.always = (0..everywhere.jumper.len()).collect();
        let mut routes = line.alignment_views();
        let first = routes[0].clone();
        // Moved, turned and stretched, without structures of their own.
        for (by, turn, long) in [
            ([0.0, 45.0], 0.0, 1.0),
            ([300.0, -200.0], 1.2, 1.0),
            ([0.0, 900.0], 0.3, 20.0),
            ([40_000.0, 0.0], 0.0, 1.0),
        ] {
            let mut r = first.clone();
            r.structures.clear();
            r.away.clear();
            let o = r.alignment[0].position;
            let (s, c) = f64::sin_cos(turn);
            for p in &mut r.alignment {
                let d = [p.position[0] - o[0], p.position[1] - o[1]].map(|v| v * long);
                p.position[0] = o[0] + by[0] + c * d[0] - s * d[1];
                p.position[1] = o[1] + by[1] + s * d[0] + c * d[1];
            }
            routes.push(r);
        }
        let mut drawn = Vec::new();
        for r in &routes {
            for width in [0.0, 30.0, 250.0, 5_000.0, 1e9] {
                let options = Options {
                    plan_half_width: width,
                    ..Options::default()
                };
                let a = near.build(r, Some(&terrain), &[], &options).unwrap();
                let b = everywhere.build(r, Some(&terrain), &[], &options).unwrap();
                assert_eq!(a, b, "{} at {width} m", r.id);
                drawn.push(a.wires.len());
            }
        }
        // (The cases differ: none drawn, some, every wire.)
        assert!(drawn.contains(&0) && drawn.iter().max() > drawn.iter().min());
    }

    /// The line's systems and circuits kept and given give the drawing
    /// worked out with them anew (2026-12-19).
    #[test]
    fn the_systems_and_circuits_kept_draw_the_same() {
        let (line, shapes, jumpers, terrain) = crate::tests::solved();
        let kept = Arc::new(Electrical::of(&line));
        let anew = Whole::of(&line, &shapes, &jumpers);
        let with = Whole::with(&line, &shapes, &jumpers, kept);
        assert!(!with.electrical.circuits.is_empty());
        for r in &line.alignment_views() {
            let options = Options::default();
            let a = anew.build(r, Some(&terrain), &[], &options).unwrap();
            let b = with.build(r, Some(&terrain), &[], &options).unwrap();
            assert_eq!(a, b, "{}", r.id);
        }
    }
}
