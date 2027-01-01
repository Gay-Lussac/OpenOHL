// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A check result's weather case drawn on its spans (decided 2026-10-27):
//! a finding of a clearance window or of the Clearances window, a result of
//! the Distance between conductors, a row of Wire tensions or Galloping,
//! once clicked, has the sections it
//! involves drawn in the weather case that gave it — first, the cases
//! otherwise drawn for them after it — and the case (and the wind) said
//! beside the finding in the views, in the wire's highlight colour without
//! a box. When the finding was at a wind the case as drawn does not show
//! (a step of the wind, still air in a windy case, a swing angle, the
//! other side), the span's wire is drawn on top at that wind: the section
//! solved again in that state on a background thread (the solve of the
//! check reused when it is in the memo), a swing angle as the still-air
//! wire turned about its clamps (a drawing, not a measurement: the check
//! turns it about the string tops).
//!
//! It is temporary: it goes when the selection changes from the result's
//! object, or when the window (page) that set it closes. Display only;
//! nothing is computed from it.

use std::sync::mpsc::{Receiver, channel};

use crate::selection::Selection;

/// Who drew a [`ResultCase`]: it goes when that window closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// A Vertical or Radial clearances window.
    Zone(ohl_clearance::Measure),
    /// The Clearances window.
    Clearances,
    /// A Distance between conductors window.
    PhaseDistance(crate::phase_distance::Kind),
    /// Another check window with a weather case per result (Wire
    /// tensions, Galloping; 2026-10-27).
    Check(crate::dockable::Panel),
}

/// A wire as drawn on top: its points.
pub type Wire = Vec<[f64; 3]>;

/// The weather case of a result, drawn on its sections.
#[derive(Debug)]
pub struct ResultCase {
    /// Who drew it.
    pub from: From,
    /// The object the result selected: another selection takes it off.
    pub selection: Selection,
    /// The sections drawn in its case.
    pub sections: Vec<String>,
    /// The weather case (index in the model's cases; `None`: not in the
    /// model's cases, only said).
    pub case: Option<usize>,
    /// What is said beside it: the case, and the wind.
    pub says: String,
    /// Where it is said: the finding's point on the wire.
    pub at: [f64; 3],
    /// The colour it is said and its dashed wire drawn in: the object's —
    /// its wire's display colour (decided 2026-10-27: view notes in the
    /// object's colour, no box); set by [`ResultCase::colour_from`].
    pub colour: [u8; 3],
    /// The span's wire at the finding's wind, when the case as drawn does
    /// not show it (empty until solved, or when not needed).
    pub wires: Vec<Wire>,
    /// Why there is no wire at the finding's wind: it did not solve again.
    failed: Option<String>,
    /// That wire being solved: it, or why not.
    pending: Option<Receiver<Result<Wire, String>>>,
}

impl ResultCase {
    /// The same, nothing being solved ([`crate::model::Model::shared_copy`]).
    pub fn shared_copy(&self) -> Self {
        Self {
            from: self.from,
            selection: self.selection.clone(),
            sections: self.sections.clone(),
            case: self.case,
            says: self.says.clone(),
            at: self.at,
            colour: self.colour,
            wires: self.wires.clone(),
            failed: self.failed.clone(),
            pending: None,
        }
    }

    /// A result of `from` that selected `selection`, found in sections
    /// `sections` in the case called `case` (`None` when not in the
    /// model's `cases`), said `says` at `at`.
    pub fn new(
        from: From,
        selection: Selection,
        sections: Vec<String>,
        case: Option<usize>,
        says: String,
        at: [f64; 3],
    ) -> Self {
        Self {
            from,
            selection,
            sections,
            case,
            says,
            at,
            colour: [255, 255, 255],
            wires: Vec::new(),
            failed: None,
            pending: None,
        }
    }

    /// Takes its colour from its object as `line` draws it (Project ›
    /// Sections › Display options, `coloring`): the jumper's, else the
    /// first section's.
    pub fn colour_from(&mut self, line: &ohl_line::Line, coloring: crate::wire_style::Coloring) {
        let styles = crate::wire_style::Styles::new(line, coloring);
        let style = match &self.selection {
            Selection::Jumper(id) => Some(styles.jumper(id)),
            _ => self.sections.first().map(|s| styles.section(s)),
        };
        if let Some(s) = style {
            self.colour = s.color;
        }
    }

    /// The span's wire at the finding's wind to be solved on a background
    /// thread: span `span` of `section` of `line` in `case` (its wind
    /// pressure and side set), turned by `arc` degrees about its clamps
    /// (to the right looking along it) when on a swing arc.
    pub fn solve_wire(
        &mut self,
        line: &ohl_line::Line,
        library: &ohl_cables::Library,
        section: &str,
        span: usize,
        case: ohl_weather::WeatherCase,
        arc: Option<f64>,
    ) {
        let (tx, rx) = channel();
        let part = coupled_part(line, section);
        let library = library.clone();
        let section = section.to_owned();
        std::thread::spawn(move || {
            let solved = crate::model::Solved::new_memo(&part, &library, case);
            let wire = wire_of(&solved, &section, span).map(|w| match arc {
                Some(a) => turned(&w, a),
                None => w,
            });
            let _ = tx.send(wire);
        });
        self.failed = None;
        self.pending = Some(rx);
    }

    /// What is said beside the finding: its case, and what its dashed wire
    /// is or why there is none.
    pub fn words(&self) -> String {
        if self.solving() {
            format!("{} (its wind: solving…)", self.says)
        } else if let Some(why) = &self.failed {
            format!(
                "{} (the wire at that wind is not drawn: it did not solve again: {why})",
                self.says
            )
        } else if self.wires.is_empty() {
            self.says.clone()
        } else {
            format!("{} (dashed: the wire at that wind)", self.says)
        }
    }

    /// Takes the wire solved, or why it is not, if it came: true when it did.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        match rx.try_recv() {
            Ok(wire) => {
                self.pending = None;
                match wire {
                    Ok(w) => self.wires = vec![w],
                    Err(why) => self.failed = Some(why),
                }
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                self.failed = Some("its solve stopped".into());
                true
            }
        }
    }

    /// Its wire still being solved.
    pub fn solving(&self) -> bool {
        self.pending.is_some()
    }
}

/// Span `span`'s wire of `section` as `solved`, or why there is none.
fn wire_of(solved: &crate::model::Solved, section: &str, span: usize) -> Result<Wire, String> {
    if let Some((_, why)) = solved.unsolved.iter().find(|u| u.0 == section) {
        return Err(why.clone());
    }
    let shape = solved.shapes.iter().find(|s| s.section == section);
    shape
        .and_then(|s| s.spans.get(span))
        .map(|s| s.points.clone())
        .filter(|p| p.len() >= 2)
        .ok_or_else(|| format!("section {section} has no span {}", span + 1))
}

/// `line` as a finding of `section` was solved: under the parameters `under` of
/// one of its routes where those are not the ones it is drawn with.
pub fn line_under<'a>(
    line: &'a ohl_line::Line,
    section: &str,
    under: Option<&ohl_clearance::internal_sets::Under>,
) -> std::borrow::Cow<'a, ohl_line::Line> {
    match under.and_then(|u| u.set_of(section)) {
        None => std::borrow::Cow::Borrowed(line),
        Some(set) => {
            let sets = line.parameter_sets();
            std::borrow::Cow::Owned(line.with_parameters(&sets.sets[set].0))
        }
    }
}

/// `line` with only section `section` and those solved with it (a
/// common assembly), no jumpers: what its solve needs.
fn coupled_part(line: &ohl_line::Line, section: &str) -> ohl_line::Line {
    let mut keep: Vec<bool> = line.sections.iter().map(|s| s.id == section).collect();
    for group in ohl_line::solve::coupled_groups(line) {
        if group.iter().any(|&k| keep[k]) {
            for k in group {
                keep[k] = true;
            }
        }
    }
    let mut part = line.clone();
    let mut k = 0;
    part.sections.retain(|_| {
        k += 1;
        keep[k - 1]
    });
    part.jumpers.clear();
    part
}

/// The wire `w` turned about the line through its ends so that its point
/// farthest from that line lies `arc` degrees from the downward vertical
/// (positive to the right, looking from its first end to its last).
pub fn turned(w: &[[f64; 3]], arc: f64) -> Wire {
    let (Some(&a), Some(&b)) = (w.first(), w.last()) else {
        return w.to_vec();
    };
    let Some(axis) = ohl_clearance::positions::Axis::new(a, b) else {
        return w.to_vec();
    };
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    // Each point: along the axis, and (down, right) across it.
    let parts: Vec<(f64, f64, f64)> = w
        .iter()
        .map(|p| {
            let v = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
            (axis.along(*p), dot(v, axis.down), dot(v, axis.right))
        })
        .collect();
    let deepest = parts
        .iter()
        .max_by(|p, q| p.1.hypot(p.2).total_cmp(&q.1.hypot(q.2)))
        .map_or(0.0, |p| p.2.atan2(p.1));
    let turn = arc.to_radians() - deepest;
    let (s, c) = turn.sin_cos();
    parts
        .iter()
        .map(|&(along, x, y)| {
            let (x, y) = (x * c - y * s, x * s + y * c);
            [0, 1, 2].map(|i| a[i] + along * axis.u[i] + x * axis.down[i] + y * axis.right[i])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A finding's wire that does not solve again says so beside the
    /// finding, with why; one that does is drawn.
    #[test]
    fn a_wire_not_solved_again_is_said() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let file = root.join("examples/synthetic-line/synthetic-line.ohl.json");
        let mut line = ohl_line::Line::load(&file).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let section = line.sections[0].id.clone();
        let solve = |line: &ohl_line::Line| {
            let selection = Selection::Span {
                section: section.clone(),
                span: 0,
            };
            let sections = vec![section.clone()];
            let says = "found in still".to_owned();
            let mut rc =
                ResultCase::new(From::Clearances, selection, sections, None, says, [0.0; 3]);
            let ten = ohl_core::units::Temperature::from_celsius(10.0);
            let case = ohl_weather::WeatherCase::still("still", ten);
            rc.solve_wire(line, &library, &section, 0, case, None);
            assert!(rc.words().contains("solving"));
            let started = std::time::Instant::now();
            while !rc.poll() {
                assert!(started.elapsed().as_secs() < 60, "not solved in 60 s");
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            rc
        };
        let rc = solve(&line);
        assert_eq!(rc.wires.len(), 1);
        assert!(rc.words().contains("dashed"), "{}", rc.words());
        line.sections[0].cable = "no-such-wire".into();
        let rc = solve(&line);
        assert!(rc.wires.is_empty());
        let words = rc.words();
        assert!(
            words.starts_with("found in still (the wire at that wind is not drawn")
                && words.contains("no-such-wire"),
            "{words}"
        );
    }

    /// A wire hanging below its ends, turned 30° to the right: its lowest
    /// point 30° from the vertical, on the right looking along it; the
    /// ends kept.
    /// A finding under another route's parameters than the section is drawn with:
    /// its wire drawn is the one it was found at.
    #[test]
    fn a_wire_found_under_a_routes_parameters_is_drawn_so() {
        use ohl_clearance::geometry::{closest_on_segment, distance};
        use ohl_clearance::zone::{Measure, Zone, run_zone_check, wind_states};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ex = root.join("examples/synthetic-line");
        let mut line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let ground = ohl_terrain::Terrain::load(&ex.join("synthetic-survey.csv")).unwrap();
        let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
        for s in &mut line.structures {
            s.routes.clone_from(&both);
        }
        let mut p = line.parameters();
        p.defaults.insulator_stiffness *= 1e-4;
        line.routes[1].parameters = Some(p);
        let case = ohl_weather::WeatherCase::still(
            "still",
            ohl_core::units::Temperature::from_celsius(40.0),
        );
        let rule = ohl_clearance::zone::ZoneRule {
            name: "ground".into(),
            distance: ohl_clearance::Requirement::Fixed(60.0),
            classes: Vec::new(),
            ground: true,
            ..crate::clearance_zones::first_rule()
        };
        let r = run_zone_check(
            &line,
            &library,
            Zone::new(Measure::Vertical),
            &Default::default(),
            vec![rule],
            wind_states(std::slice::from_ref(&case), |_| true, &Default::default()),
            None,
            None,
            Some(&ground),
            &[],
            None,
            &ohl_core::budget::Budget::new(),
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        let found = (r.zone.findings.iter())
            .filter(|f| f.under.is_some() && !f.section.starts_with("jumper:"));
        let mut compared = 0;
        for f in found {
            let off = |line: &ohl_line::Line| {
                let part = coupled_part(line, &f.section);
                let solved = crate::model::Solved::new_memo(&part, &library, case.clone());
                let w = wire_of(&solved, &f.section, f.span).unwrap();
                (w.windows(2))
                    .map(|p| closest_on_segment(f.wire, p[0], p[1]).0)
                    .map(|p| distance(p, f.wire))
                    .fold(f64::INFINITY, f64::min)
            };
            let drawn = line_under(&line, &f.section, f.under.as_ref());
            let (found, as_drawn) = (off(&drawn), off(&line));
            // (Drawn without the weight of its jumpers to other sections.)
            assert!(
                found < 0.1 && as_drawn > 10.0 * found,
                "{found} {as_drawn} {f:?}"
            );
            compared += 1;
        }
        assert!(compared > 0);
    }

    #[test]
    fn a_wire_turns_about_its_ends() {
        // Along +x: right is −y.
        let w = vec![[0.0, 0.0, 10.0], [50.0, 0.0, 5.0], [100.0, 0.0, 10.0]];
        let t = turned(&w, 30.0);
        assert!((t[0][2] - 10.0).abs() < 1e-9 && (t[2][0] - 100.0).abs() < 1e-9);
        let (dy, dz) = (t[1][1], t[1][2] - 10.0);
        assert!(dy < 0.0, "to the right: {dy}");
        let angle = (-dy).atan2(-dz).to_degrees();
        assert!((angle - 30.0).abs() < 1e-6, "{angle}");
        assert!(((dy * dy + dz * dz).sqrt() - 5.0).abs() < 1e-9);
    }
}
