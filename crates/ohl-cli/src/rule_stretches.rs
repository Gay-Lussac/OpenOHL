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
//!
//! The temperatures tried by `ohl thermal` follow from what was found before,
//! so no position is known ahead: its points are read again along each section
//! as it is searched ([`EachSection`]).
//!
//! The ground of a stored cloud likewise (2027-01-01: every ground point of a
//! long line took more memory than there is): made piece by piece along the
//! line for every position ([`ohl_io::ground_walk`]).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;

use ohl_clearance::calculation::{Calc, line_for, of_rules};
use ohl_clearance::grounded::GroundRules;
use ohl_clearance::parameter_sets::EachUnder;
use ohl_clearance::stretches::PointRules;
use ohl_clearance::{CaseTargets, Rule, Wire};
use ohl_core::budget::CancelToken;
use ohl_io::ground_walk::{self, Walk};
use ohl_io::rule_points::{self, Beside, ReadLimit, RunPoints, Unfinished};
use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_thermal::limit::AtHand;
use ohl_weather::WeatherCase;

use crate::clearance_run::{
    self, LineWires, Prepared, checked_again, checked_wires, other_lines_in,
};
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

/// The wires in a position and what the points and the ground gave.
pub struct Position {
    pub wires: LineWires,
    pub others: Others,
    /// None: the points are held.
    pub pointed: Option<PointRules>,
    /// None: the ground is made at once.
    pub grounded: Option<GroundRules>,
    /// Its place in the order the checks go through the positions.
    place: [usize; 4],
    /// How far beside the chords its rules look, m.
    width: f64,
}

/// What [`check_ahead`] solved and checked, each until it is asked for (of
/// two weather cases of one name the first one first).
#[derive(Default)]
pub struct Ahead {
    solved: Vec<(Key, Raw)>,
    positions: Vec<(Key, Position)>,
    /// The cloud as it is read again farther out, in the order of the checks
    /// ([`Prepared::read_for`]).
    pub readings: VecDeque<clearance_run::Reading>,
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

impl Reading {
    /// The rules of calculation `calc`.
    fn of(&self, calc: Calc) -> &[Rule] {
        let of = self.rules.iter().find(|(c, _)| *c == calc);
        of.map_or(&[][..], |(_, rules)| rules)
    }
}

/// Solves `line`, that of the rules, in the `cases` by every calculation and
/// under every set of parameters, and checks the points of the rules against
/// all of it, a stretch at a time, and the ground, piece by piece; nothing
/// where both are held.
///
/// Expected cost: the solves are those of the checks after it; the points
/// read a second time, some seconds per 10⁷, and the checks beside it. Exit
/// clause: [`ReadLimit`]; ended there, what was not compared is said
/// ([`Ahead::unfinished`]). Memory: three stretches, and the wires of every
/// position; then the pieces of the ground kept
/// ([`ohl_io::ground_walk::check`]).
pub fn check_ahead(
    p: &mut Prepared,
    line: &Line,
    library: &ohl_cables::Library,
    cases: &[WeatherCase],
) -> Result<(), String> {
    if !p.goes_ahead() {
        return Ok(());
    }
    let all = p.rules.clone();
    let mut reading = Reading {
        width: 0.0,
        rules: Vec::new(),
    };
    for (g, calc) in of_rules(&all).into_iter().enumerate() {
        p.turn_to(&all, calc);
        reading.rules.push((calc, p.rules.clone()));
        let l = line_for(line, calc);
        for (c, case) in cases.iter().enumerate() {
            // (`ohl line` checks each case by every calculation, then each
            // calculation under its sets.)
            solve_ahead(p, &l, library, case, [0, c, g, 0], &mut reading)?;
        }
        if EachUnder::of(line).is_none() {
            continue;
        }
        // (Under a set that only the wires those chosen are compared with
        // take, no point is checked.)
        let sets = checked_again(p, line);
        for (s, set) in sets
            .into_iter()
            .filter(|set| p.takes_some(set))
            .collect::<Vec<_>>()
            .into_iter()
            .enumerate()
        {
            let under = line.with_parameters(&set.parameters);
            let l = line_for(&under, calc);
            p.again = Some(set);
            for (c, case) in cases.iter().enumerate() {
                solve_ahead(p, &l, library, case, [1, g, s, c], &mut reading)?;
            }
            p.again = None;
        }
    }
    p.set_rules(all);
    if p.in_stretches() {
        p.ahead.unfinished = read(p, line, &reading)?;
    }
    if p.counts.is_some() {
        on_the_ground(p, line, &reading)?;
    }
    Ok(())
}

/// Checks every position against the ground, piece by piece along the line:
/// each against the ground read as far beside the chords as it is where the
/// checks come to it ([`Prepared::read_for`]; it is seldom read again).
fn on_the_ground(p: &mut Prepared, line: &Line, reading: &Reading) -> Result<(), String> {
    let (all, scheme) = (!p.in_stretches(), p.scheme().name.clone());
    let (Some(cloud), Some(terrain), Some(counts)) = (&mut p.cloud, &p.ground, &p.counts) else {
        return Err("a ground in pieces, and no point cloud".into());
    };
    let most = cloud.held_ground.unwrap_or(ground_walk::HELD);
    let read_line = line.reading_wires();
    let mut left: Vec<&mut (Key, Position)> = p.ahead.positions.iter_mut().collect();
    left.sort_by_key(|(_, at)| at.place);
    let (mut read, mut walk) = (cloud.read, Walk::new(terrain, counts.clone(), most));
    let mut left = left.into_iter().peekable();
    while left.peek().is_some() {
        let mut now: Vec<&mut (Key, Position)> = Vec::new();
        let mut farther = None;
        while let Some((_, at)) = left.peek() {
            farther = ohl_clearance::reach::read_again(at.width, read);
            if farther.is_some() {
                break;
            }
            now.extend(left.next());
        }
        let mut positions: Vec<ground_walk::Position> = (now.iter_mut())
            .filter_map(|(key, at)| {
                Some(ground_walk::Position {
                    rules: reading.of(key.0),
                    wires: at.wires.own(),
                    found: at.grounded.as_mut()?,
                })
            })
            .collect();
        let as_it_was = &cloud.as_it_was;
        ground_walk::check(&mut walk, &mut positions, &|| as_it_was.still())?;
        drop(positions);
        if let Some(farther) = farther {
            let again = cloud.reading(&read_line, p.origin, &scheme, (farther, all))?;
            read = farther;
            let counts = again.ground.counts.clone().unwrap_or_default();
            walk = Walk::new(&again.ground.terrain, counts, most);
            p.ahead.readings.push_back(again);
        }
    }
    Ok(())
}

/// The position of the rules of `p` now in `case`: solved, its point rules
/// ready for the points.
fn solve_ahead(
    p: &mut Prepared,
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    place: [usize; 4],
    reading: &mut Reading,
) -> Result<(), String> {
    let raw = p.raw(line, library, case);
    let ((shapes, _), (jumpers, _)) = raw.clone().apart(line, library, case);
    // (As the check takes them, [`crate::clearance_run::check`].)
    let line = line.reading_wires();
    let wires = checked_wires(p, &line, &shapes, &jumpers);
    let others = other_lines_in(p, library, case)?;
    let mut width = 0.0;
    if let Some(cloud) = &p.cloud {
        let rules = (p.rules.iter()).filter(|r| ohl_clearance::applies(r, &case.name));
        width = ohl_clearance::reach::read_width(&cloud.part(&line), rules, wires.own());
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
    let pointed =
        (p.in_stretches()).then(|| PointRules::of(&p.rules, &case.name, wires.own(), &targets));
    // (Only what is taken of them: the others' results are left out.)
    let again = |w: &Wire| p.again.as_ref().is_none_or(|a| a.takes(&w.section));
    let takes = |w: &Wire| p.takes(&w.section) && again(w);
    let grounded =
        (p.counts.is_some()).then(|| GroundRules::of(&p.rules, &case.name, wires.own(), &takes));
    let key = p.key(case);
    p.ahead.solved.push((key.clone(), raw));
    let position = Position {
        wires,
        others,
        pointed,
        grounded,
        place,
        width,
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
    let rules: Vec<&[Rule]> = (positions.iter())
        .map(|((calc, _, _), _)| reading.of(*calc))
        .collect();
    let part = cloud.part(line);
    cloud.as_it_was.still()?;
    let ended = RunPoints::new(
        Some(cloud.place.cloud()),
        Vec::new(),
        &cloud.needed,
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
                if let Some(pointed) = &mut at.pointed {
                    pointed.check(rules, at.wires.own(), stretch)?;
                }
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

/// The points of the rules and the ground for a search that goes from section
/// to section (`ohl thermal`): the points held, or, where they are more, those
/// along the section searched, read as it comes up; as OHL-Design's
/// temperature window takes them. A ground in pieces likewise, the sections
/// in the order of a walk along them ([`EachSection::place`]). The results are
/// those of every point held and the ground made at once.
///
/// Expected cost: a reading of the points along each pair of ends, about a
/// second per 10⁷; the phases between the same two structures share one.
/// Memory: the points along a section, and of those before it no more than
/// half as many as are held. Exit clause: [`ReadLimit`] for each; ended there
/// the search ends with it.
pub struct EachSection<'p> {
    prepared: &'p Prepared,
    beside: Beside,
    /// None: they are held.
    read: Option<RefCell<RunPoints<'p>>>,
    /// None: the ground is made at once.
    ground: Option<OnGround>,
}

/// The ground along the section searched.
struct OnGround {
    walk: RefCell<Walk>,
    /// The place of each group of sections ([`Beside`]) in the walk, and the
    /// piece under its middle.
    places: Vec<(usize, ohl_terrain::pieces::Key)>,
    /// How often a piece was asked for and could not be made before.
    failures: usize,
}

impl OnGround {
    /// That of `prepared` (none: made at once) along `beside`.
    fn of(prepared: &Prepared, beside: &Beside) -> Option<Self> {
        let (terrain, counts) = (prepared.ground.as_ref()?, prepared.counts.clone()?);
        let most = (prepared.cloud.as_ref())
            .and_then(|c| c.held_ground)
            .unwrap_or(ground_walk::HELD);
        let middles: Vec<_> = (beside.groups().iter())
            .map(|chords| {
                let chord = chords.iter().find(|c| !c.is_empty());
                let middle = chord.map_or([0.0; 2], |c| {
                    let (a, b) = (c[(c.len() - 1) / 2], c[c.len() / 2]);
                    [0, 1].map(|i| (a[i] + b[i]) / 2.0)
                });
                ohl_terrain::pieces::key_of(middle[0], middle[1])
            })
            .collect();
        let order = ground_walk::order(&middles.iter().copied().collect());
        let places = (middles.into_iter())
            .map(|key| (order.iter().position(|k| *k == key).unwrap_or(0), key))
            .collect();
        Some(Self {
            walk: RefCell::new(Walk::new(terrain, counts, most)),
            places,
            failures: ohl_terrain::pieces::failures().0,
        })
    }
}

impl<'p> EachSection<'p> {
    /// Those of `prepared` for the sections of `line`.
    pub fn of(prepared: &'p Prepared, line: &Line) -> Result<Self, String> {
        let beside = Beside::of(line);
        let ground = OnGround::of(prepared, &beside);
        if !prepared.in_stretches() {
            return Ok(Self {
                prepared,
                beside,
                read: None,
                ground,
            });
        }
        let cloud = (prepared.cloud.as_ref()).ok_or("more points than are held, and no cloud")?;
        cloud.as_it_was.still()?;
        let points = RunPoints::new(
            Some(cloud.place.cloud()),
            Vec::new(),
            &cloud.needed,
            cloud.read,
            cloud.noise.clone(),
            (cloud.held.max(1), cloud.held),
        )
        .in_millimetres(prepared.origin)
        .along_each(cloud.read);
        Ok(Self {
            prepared,
            beside,
            read: Some(RefCell::new(points)),
            ground,
        })
    }

    /// The place of section `id` in the order they are searched in.
    pub fn place(&self, id: &str) -> usize {
        match (&self.ground, self.beside.along(id)) {
            (Some(ground), Ok((k, _))) => ground.places[k].0,
            _ => 0,
        }
    }

    /// Section `id` is searched next: what is at hand for it.
    pub fn next(&self, id: &str) -> Result<AtHand, String> {
        self.points_along(id)?;
        let Some(on) = &self.ground else {
            return Ok(AtHand::default());
        };
        let Some(cloud) = &self.prepared.cloud else {
            return Err("a ground in pieces, and no point cloud".into());
        };
        let (k, chords) = self.beside.along(id)?;
        // (The ground is read no farther than so beside the chords; and the
        // look for where it ends goes by squares.)
        let boxes = ground_walk::beside(chords, cloud.read + 100.0);
        let mut walk = on.walk.borrow_mut();
        if walk.at(on.places[k].1, &boxes, &[]) {
            cloud.as_it_was.still()?;
        }
        Ok(AtHand {
            ground: Some(walk.ground().clone()),
            not_had: walk.why_not(&boxes).map(str::to_owned),
        })
    }

    fn points_along(&self, id: &str) -> Result<(), String> {
        let Some(points) = &self.read else {
            return Ok(());
        };
        let (key, chords) = self.beside.along(id)?;
        points.borrow_mut().beside(
            key,
            chords,
            &ReadLimit {
                count: self.prepared.count,
                most: None,
                positions: 1,
                cancel: &CancelToken::new(),
                progress: None,
            },
        )
    }

    /// Feeds the points of `classes` to `visit`.
    pub fn feed(
        &self,
        classes: &[u8],
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(), String> {
        match &self.read {
            Some(points) => points.borrow().feed(classes, visit),
            None => self.prepared.feed_points(classes, visit),
        }
    }

    /// Refused where points were imported or changed since the first reading,
    /// or where a piece of the ground beyond those at hand could not be made.
    pub fn whole(&self) -> Result<(), String> {
        if let Some(on) = &self.ground {
            let (failed, why) = ohl_terrain::pieces::failures();
            if failed > on.failures {
                return Err(format!("a part of the ground could not be made: {why}"));
            }
        }
        match &self.prepared.cloud {
            Some(cloud) if self.read.is_some() || self.ground.is_some() => cloud.as_it_was.still(),
            _ => Ok(()),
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
