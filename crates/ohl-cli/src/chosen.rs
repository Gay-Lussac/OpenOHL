// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What `ohl line` solves with routes or alignments chosen**
//! (`--clearance-route`, `--clearance-alignment`; 2026-12-30: before, every
//! section of the line was solved and those chosen were checked). The
//! sections and jumpers chosen, and those of the others that the rules between
//! the wires of one line compare them with ([`ohl_scope::near::Beside`]), on
//! the part of the line their solution reads ([`ohl_scope::part`], as
//! OHL-Design solves the routes worked on): the whole line's results, bit for
//! bit. The part's further sections are solved along for them, not exactly,
//! and never leave here.
//!
//! All that is made of the solutions (the wires, their names, voltages and
//! places in the results) is made with the whole line, as before.

use std::collections::BTreeSet;

use ohl_line::Line;
use ohl_line::index::LineIndex;
use ohl_scope::near::Beside;
use ohl_scope::part::{Joined, WorkedPart};

use crate::clearance_run::WiresOn;

/// The sections and jumpers chosen of a line, and what solving them alone
/// takes.
pub struct Chosen {
    on: WiresOn,
    /// Those chosen and those compared with them.
    read: WiresOn,
    /// How far the rules between the wires of one line look, m; none: there
    /// is none.
    reach: Option<f64>,
    index: LineIndex,
    joined: Joined,
}

/// The part of a line solved, and what of it is taken.
#[derive(Clone)]
pub struct Part {
    /// The line solved.
    pub line: Line,
    on: WiresOn,
    read: WiresOn,
}

impl Part {
    /// How many sections are chosen.
    pub fn sections(&self) -> usize {
        self.on.0.len()
    }

    /// Whether section `id` is one of those chosen.
    pub fn section(&self, id: &str) -> bool {
        self.on.0.contains(id)
    }

    /// Whether jumper `id` is one of those chosen.
    pub fn jumper(&self, id: &str) -> bool {
        self.on.1.contains(id)
    }

    /// Whether section `id` is one of those chosen or compared with them.
    pub fn reads_section(&self, id: &str) -> bool {
        self.read.0.contains(id)
    }

    /// Whether jumper `id` is one of those chosen or compared with them.
    pub fn reads_jumper(&self, id: &str) -> bool {
        self.read.1.contains(id)
    }
}

impl Chosen {
    /// Those `on` of `line`, compared with those `beside` them; none where
    /// they are all of the line's.
    ///
    /// Expected cost: a pass over the line, and a copy of the part.
    pub fn of(line: &Line, on: &WiresOn, beside: &Beside) -> Option<Self> {
        if on.0.len() == line.sections.len() && on.1.len() == line.jumpers.len() {
            return None;
        }
        let index = LineIndex::of(line);
        let joined = Joined::of(line, &index);
        Some(Self {
            on: on.clone(),
            read: (
                on.0.union(&beside.sections).cloned().collect(),
                on.1.union(&beside.jumpers).cloned().collect(),
            ),
            reach: beside.reach,
            index,
            joined,
        })
    }

    /// The sections chosen.
    pub fn sections(&self) -> &BTreeSet<String> {
        &self.on.0
    }

    /// The sections chosen and those compared with them.
    pub fn sections_read(&self) -> &BTreeSet<String> {
        &self.read.0
    }

    /// The part of `line` solved for them: of the line they were chosen of,
    /// or of that line with other values (a calculation, a set of
    /// parameters, its local conditions), the same objects in the same
    /// order. What solves sections together is known for every set of the
    /// line's routes ([`Joined`]). The whole line where every section is
    /// needed, or it cannot be told what they read.
    pub fn part(&self, line: &Line) -> Part {
        let (sections, jumpers) = &self.read;
        let part = WorkedPart::of_joined(line, &self.index, sections, jumpers, &self.joined)
            .filter(|p| sections.is_subset(&p.sections) && jumpers.is_subset(&p.jumpers));
        Part {
            line: part.map_or_else(|| line.clone(), |p| p.line),
            on: self.on.clone(),
            read: self.read.clone(),
        }
    }

    /// What the tables and the checks below it hold, said once.
    pub fn words(&self, line: &Line) -> String {
        let (sections, jumpers) = &self.on;
        let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let (others, hanging) = (&self.read.0, &self.read.1);
        let (others, hanging) = (others.len() - sections.len(), hanging.len() - jumpers.len());
        let solved = self.part(line).line.sections.len();
        let whole = solved == line.sections.len();
        let along = match solved - self.read.0.len() {
            0 => String::new(),
            _ if whole => String::new(),
            n => format!(", with {} their solution reads", count(n, "more section")),
        };
        let beside = match self.reach {
            None => String::new(),
            Some(reach) if others + hanging == 0 => {
                format!("; no other wire of the line can come within {reach:.1} m of them")
            }
            Some(reach) => format!(
                "; compared with {} and {} of the line's others, all those with a wire that can \
                 come within {reach:.1} m of them (the rules between the wires of one line)",
                count(others, "section"),
                count(hanging, "jumper")
            ),
        };
        format!(
            "only the routes and alignments chosen are {}: {} and {}{along}{beside}. {}",
            if whole {
                "listed and checked, on the whole line solved, which they need"
            } else {
                "solved"
            },
            count(sections.len(), "section"),
            count(jumpers.len(), "jumper"),
            left_words(
                line,
                sections.len(),
                "tensions",
                ["--clearance-route", "--clearance-alignment"],
            ),
        )
    }

    /// As [`Chosen::words`], of a check that solves each section on its own
    /// and compares it with no other wire (`ohl thermal`).
    pub fn words_alone(&self, line: &Line, options: [&str; 2]) -> String {
        let n = self.on.0.len();
        format!(
            "only the routes and alignments chosen are solved: {n} section{}. {}",
            if n == 1 { "" } else { "s" },
            left_words(line, n, "limits and clearances", options)
        )
    }
}

/// Of the sections of `line` that are not among the `chosen`, and how the
/// whole line's results (`what`) are had.
fn left_words(line: &Line, chosen: usize, what: &str, [route, alignment]: [&str; 2]) -> String {
    let others = line.sections.len() - chosen;
    format!(
        "The line's other {others} section{} neither listed nor checked. The whole line's {what}: \
         without {route} and {alignment}",
        if others == 1 { " is" } else { "s are" },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solved::Raw;
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    use std::path::Path;

    /// The example line, its branch from the second tower on and on a wire
    /// type of its route's own library set; and a span 5 km away.
    fn line(own_set: bool) -> Line {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
        let mut line = Line::load(&root.join("synthetic-line.ohl.json")).unwrap();
        line.jumpers.clear();
        let s3 = line.sections.iter_mut().find(|s| s.id == "S3").unwrap();
        s3.points.remove(0);
        let wire = s3.cable.clone();
        let mut far = line.sections[0].clone();
        far.id = "Far".into();
        far.points.truncate(2);
        far.span_points.clear();
        for p in &mut far.points {
            let mut t = line
                .structures
                .iter()
                .find(|t| t.id == p.structure)
                .unwrap()
                .clone();
            p.structure = format!("F-{}", t.id);
            t.id.clone_from(&p.structure);
            t.position[1] += 5000.0;
            for q in &mut t.points {
                q.position[1] += 5000.0;
            }
            for q in &mut t.wires {
                q.position[1] += 5000.0;
            }
            line.structures.push(t);
        }
        line.sections.push(far);
        if own_set {
            line.route_libraries = std::sync::Arc::new(RouteLibraries {
                sets: vec![RouteLibrary {
                    routes: vec!["branch".into()],
                    entries: [(
                        "cables".to_owned(),
                        [(wire, "us-acsr-cardinal".to_owned())].into(),
                    )]
                    .into(),
                    words: String::new(),
                }],
                ..RouteLibraries::default()
            });
        }
        let at = |of: &str| root.join(of);
        ohl_session::libraries::resolved(line, &at("Structures"), &at("Insulators"))
            .unwrap()
            .0
    }

    /// A section compared with those chosen hangs in its own route's wire, as
    /// on the whole line; one far off is not solved.
    #[test]
    fn a_wire_beside_is_solved_with_its_routes_own_library() {
        let library =
            ohl_cables::Library::load(&ohl_core::files::shipped_library("cables")).unwrap();
        let case = ohl_weather::WeatherCase::still(
            "hot",
            ohl_core::units::Temperature::from_celsius(80.0),
        );
        let rules = ohl_clearance::RuleSet::parse(
            "[[rule]]\nname = \"Wires\"\ntarget = \"same_line\"\nradial = \"9 m\"",
        )
        .unwrap()
        .rules;
        let on: WiresOn = (["S1", "S2"].map(str::to_owned).into(), BTreeSet::new());
        let solved = |own_set: bool| {
            let line = line(own_set);
            let voltages = ohl_clearance::voltages_of(&line).unwrap();
            let beside = Beside::of(
                &line,
                (&|s| on.0.contains(s), &|_| false),
                &|s| !on.0.contains(s),
                &rules,
                &["hot"],
                &voltages,
            );
            assert_eq!(beside.sections, ["S3".to_owned()].into());
            let chosen = Chosen::of(&line, &on, &beside).unwrap();
            assert_eq!(chosen.part(&line).line.sections.len(), 3);
            let ((own, failed), _) =
                Raw::of(&line, Some(&chosen), &library, &case).apart(&line, &library, &case);
            assert!(failed.is_empty(), "{failed:?}");
            let ((mut whole, _), _) =
                Raw::of(&line, None, &library, &case).apart(&line, &library, &case);
            assert_eq!(whole.pop().unwrap().section, "Far");
            assert_eq!(format!("{own:?}"), format!("{whole:?}"));
            format!("{own:?}")
                .split("\"S3\"")
                .nth(1)
                .unwrap()
                .to_owned()
        };
        assert_ne!(solved(true), solved(false));
    }
}
