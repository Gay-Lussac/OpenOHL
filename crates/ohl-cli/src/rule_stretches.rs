// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The points of the rules of `ohl line` checked a stretch at a time where
//! they are more than are held at once (2026-12-30: every one was held, 16
//! bytes each and twice that while the list grew). They are read once more,
//! as OHL-Design reads them ([`ohl_io::rule_points`]), against the wires of
//! every weather case, calculation and set of parameters, all solved before
//! ([`check_ahead`]). The checks that follow ([`crate::clearance_run`]) take
//! the solutions and what the points gave from here ([`Ahead`]): the results,
//! what is printed and its order are those of every point held.

use std::path::PathBuf;

use ohl_clearance::calculation::{Calc, line_for, of_rules};
use ohl_clearance::parameter_sets::EachUnder;
use ohl_clearance::stretches::PointRules;
use ohl_clearance::{CaseTargets, Rule, Wire};
use ohl_core::budget::CancelToken;
use ohl_io::rule_points::{self, ReadLimit, RunPoints, Unfinished};
use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_weather::WeatherCase;

use crate::clearance_run::{LineWires, Prepared, checked_again, checked_wires, other_lines_in};
use crate::solved::{Failed, Raw};

/// Where a point cloud is.
pub enum Place {
    /// A project's point cloud or a COPC file.
    Spec(String),
    /// A folder of LAS/LAZ tiles.
    Tiles(PathBuf),
}

impl Place {
    /// As it is opened: a project to read it only (2026-12-30).
    pub fn cloud(&self) -> rule_points::Cloud<'_> {
        match self {
            Self::Spec(spec) => rule_points::Cloud::ReadOnly(spec),
            Self::Tiles(dir) => rule_points::Cloud::Tiles(dir),
        }
    }
}

/// The other lines in a weather case: their wires, and what the notes say of
/// them.
#[derive(Default)]
pub struct Others {
    pub wires: Vec<Wire>,
    pub lifted: ohl_line::solve::LiftedStrings,
    pub still: ohl_clearance::positions::StillShapes,
}

/// A position of the wires: the calculation, the set of parameters (none: as
/// drawn), the weather case.
pub type Key = (Calc, Option<String>, String);

/// The wires in a position and what the points gave.
pub struct Position {
    pub wires: LineWires,
    pub others: Others,
    pub pointed: PointRules,
}

/// What [`check_ahead`] solved and checked, each until it is asked for (of
/// two weather cases of one name the first one first).
#[derive(Default)]
pub struct Ahead {
    solved: Vec<(Key, Raw)>,
    positions: Vec<(Key, Position)>,
    /// The points not all checked: said.
    pub unfinished: Option<String>,
}

fn taken<T>(of: &mut Vec<(Key, T)>, key: &Key) -> Option<T> {
    let k = of.iter().position(|(at, _)| at == key)?;
    Some(of.remove(k).1)
}

impl Ahead {
    /// The position `key`, if it was checked ahead.
    pub fn position(&mut self, key: &Key) -> Option<Position> {
        taken(&mut self.positions, key)
    }
}

impl Prepared {
    /// The position its rules are checked in now, in `case`.
    pub fn key(&self, case: &WeatherCase) -> Key {
        let set = self.again.as_ref().map(|a| a.words.clone());
        (self.calc, set, case.name.clone())
    }

    /// The solution of the line of its rules now in `case`, if it was solved
    /// ahead.
    pub fn solved_ahead(&mut self, case: &WeatherCase) -> Option<Raw> {
        let key = self.key(case);
        taken(&mut self.ahead.solved, &key)
    }

    /// The solutions of `line` in `case`, not looked for ahead: of the
    /// sections and jumpers chosen alone, if so ([`Prepared::solve_chosen`]).
    pub fn raw(&self, line: &Line, library: &ohl_cables::Library, case: &WeatherCase) -> Raw {
        Raw::of(line, self.chosen.as_ref(), library, case)
    }

    /// The sections and jumpers of `line`, that of its rules now, in `case`.
    #[allow(clippy::type_complexity)]
    pub fn solved(
        &mut self,
        line: &Line,
        library: &ohl_cables::Library,
        case: &WeatherCase,
    ) -> ((Vec<SectionShape>, Failed), (Vec<JumperShape>, Failed)) {
        (self.solved_ahead(case))
            .unwrap_or_else(|| self.raw(line, library, case))
            .apart(line, library, case)
    }
}

/// What is read for the positions: how far beside the spans' chords, m, and
/// the rules of each calculation.
struct Reading {
    width: f64,
    rules: Vec<(Calc, Vec<Rule>)>,
}

/// Solves `line`, that of the rules, in the `cases` by every calculation and
/// under every set of parameters, and checks the points of the rules against
/// all of it, a stretch at a time; nothing where they are held.
///
/// Expected cost: the solves are those of the checks after it; the points
/// read a second time, some seconds per 10⁷, and the checks beside it. Exit
/// clause: [`ReadLimit`]; ended there, what was not compared is said
/// ([`Ahead::unfinished`]). Memory: three stretches, and the wires of every
/// position.
pub fn check_ahead(
    p: &mut Prepared,
    line: &Line,
    library: &ohl_cables::Library,
    cases: &[WeatherCase],
) -> Result<(), String> {
    if !p.in_stretches() {
        return Ok(());
    }
    let all = p.rules.clone();
    let mut reading = Reading {
        width: 0.0,
        rules: Vec::new(),
    };
    for calc in of_rules(&all) {
        p.turn_to(&all, calc);
        reading.rules.push((calc, p.rules.clone()));
        let l = line_for(line, calc);
        for case in cases {
            solve_ahead(p, &l, library, case, &mut reading)?;
        }
        if EachUnder::of(line).is_none() {
            continue;
        }
        // (Under a set that only the wires those chosen are compared with
        // take, no point is checked.)
        let sets = checked_again(p, line);
        for set in sets
            .into_iter()
            .filter(|set| p.takes_some(set))
            .collect::<Vec<_>>()
        {
            let under = line.with_parameters(&set.parameters);
            let l = line_for(&under, calc);
            p.again = Some(set);
            for case in cases {
                solve_ahead(p, &l, library, case, &mut reading)?;
            }
            p.again = None;
        }
    }
    p.set_rules(all);
    p.ahead.unfinished = read(p, line, &reading)?;
    Ok(())
}

/// The position of the rules of `p` now in `case`: solved, its point rules
/// ready for the points.
fn solve_ahead(
    p: &mut Prepared,
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    reading: &mut Reading,
) -> Result<(), String> {
    let raw = p.raw(line, library, case);
    let ((shapes, _), (jumpers, _)) = raw.clone().apart(line, library, case);
    // (As the check takes them, [`crate::clearance_run::check`].)
    let line = line.reading_wires();
    let wires = checked_wires(p, &line, &shapes, &jumpers);
    let others = other_lines_in(p, library, case)?;
    if let Some(cloud) = &p.cloud {
        let rules = (p.rules.iter()).filter(|r| ohl_clearance::applies(r, &case.name));
        let width = ohl_clearance::reach::read_width(&cloud.part(&line), rules, wires.own());
        reading.width = reading.width.max(width);
    }
    let targets = CaseTargets {
        voltages: &p.voltages,
        other_voltages: &p.other_voltages,
        ground: None,
        surfaces: &[],
        point_classes: &p.point_classes,
        points: None,
        other_wires: &others.wires,
        min_reach: 0.0,
    };
    let pointed = PointRules::of(&p.rules, &case.name, wires.own(), &targets);
    let key = p.key(case);
    p.ahead.solved.push((key.clone(), raw));
    let position = Position {
        wires,
        others,
        pointed,
    };
    p.ahead.positions.push((key, position));
    Ok(())
}

/// Reads the points of the rules and checks every position against them;
/// what to say where not all of them were.
fn read(p: &mut Prepared, line: &Line, reading: &Reading) -> Result<Option<String>, String> {
    let (Some(cloud), positions) = (&p.cloud, &mut p.ahead.positions) else {
        return Err("more points than are held, and no point cloud".into());
    };
    let mut wanted = cloud.needed.clone();
    wanted.sort_unstable();
    wanted.dedup();
    let rules: Vec<&[Rule]> = (positions.iter())
        .map(|((calc, _, _), _)| {
            let of = reading.rules.iter().find(|(c, _)| c == calc);
            of.map_or(&[][..], |(_, rules)| rules)
        })
        .collect();
    let part = cloud.part(line);
    cloud.as_it_was.still()?;
    let ended = RunPoints::new(
        Some(cloud.place.cloud()),
        Vec::new(),
        &wanted,
        cloud.read,
        cloud.noise.clone(),
        (cloud.held.max(1), 0),
    )
    .in_millimetres(p.origin)
    .by_stretches(
        reading.width,
        |width| ohl_lidar::Corridor::along_spans(&part, width),
        &ReadLimit {
            count: p.count,
            most: p.time_limit,
            positions: u32::try_from(rules.len()).unwrap_or(u32::MAX),
            cancel: &CancelToken::new(),
            progress: None,
        },
        &mut |stretch| {
            for ((_, at), rules) in positions.iter_mut().zip(&rules) {
                at.pointed.check(rules, at.wires.own(), stretch)?;
            }
            Ok(())
        },
    );
    // (The ground and the places without points are of the first reading.)
    cloud.as_it_was.still()?;
    match ended {
        Ok(()) => Ok(None),
        Err(Unfinished::Failed(e)) => Err(e),
        Err(Unfinished::Limit { checked, limit, .. }) => {
            Ok(Some(not_compared(checked, p.count, limit)))
        }
    }
}

/// What a check ended at its time limit says.
fn not_compared(checked: u64, count: u64, limit: std::time::Duration) -> String {
    format!(
        "only {checked} of about {count} points of the rules were compared with the wires in the \
         {:.0} s they had: a point not compared can be nearer to any of the wires than the \
         clearances to points given here; what is below a requirement stays so. Safe: a longer \
         --time-limit, or fewer routes or rules",
        limit.as_secs_f64()
    )
}
