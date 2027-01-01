// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Clearance checks of `ohl line`, for one or several weather cases.
//!
//! [`prepare`] runs once: rules (from a file, and `--clearance` as a
//! vertical ground rule), the class scheme, the terrain surface (survey,
//! LiDAR tiles or a project's point cloud), the points of the classes the
//! rules need inside a corridor around the line's spans (as whole
//! millimetres, exact for LiDAR), and the other lines. [`check`] then
//! runs per weather case: wires of this case against all of that. Points
//! more than are held at once are counted there, and checked a stretch at a
//! time against the wires of every case solved beforehand
//! ([`crate::rule_stretches`], 2026-12-30). Where
//! they look farther from the spans' chords than the corridor was read
//! (their swing and the distance required), it is read again as far
//! ([`Prepared::read_for`], 2026-12-26).

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ohl_clearance::calculation::Calc;
use ohl_clearance::parameter_sets::{Again, EachUnder, Under, again};
use ohl_clearance::written;
use ohl_clearance::{
    CaseTargets, NotChecked, Outcome, PairMode, PairResult, Rule, RuleSet, Skipped, Target, Wire,
    WireResult, WireSet, wires_both_shapes,
};
use ohl_core::text::csv_field;
use ohl_io::ground_count::{Counts, PerPiece};
use ohl_io::ground_pieces::{MAKING, Maker};
use ohl_io::packed_points::{Lattice, PackedPoints};
use ohl_io::vegetation_batches::{metres, millimetres};
use ohl_line::Line;
use ohl_line::electrical::{Potential, SystemKind};
use ohl_line::export::ViewerExtras;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_pointcloud::Gaps;
use ohl_scope::near::{Beside, outside_words};
use ohl_terrain::Terrain;
use ohl_weather::WeatherCase;

use crate::chosen::Chosen;
use crate::project::{GivenLibraries, Libraries};
use crate::rule_stretches::{Ahead, Others, Place};

/// Options of the clearance check.
pub struct Options<'a> {
    pub terrain: Option<&'a Path>,
    pub lidar: Option<&'a Path>,
    /// Project file with a point cloud, optionally `FILE#cloud-name`.
    pub pointcloud: Option<&'a str>,
    pub lidar_classes: Option<&'a Path>,
    pub ground_role: &'a str,
    /// How far beside the spans' chords the cloud is read at least, m, and
    /// the option that says so (none: not to be chosen).
    pub corridor: f64,
    pub corridor_option: Option<&'static str>,
    pub max_edge: f64,
    pub thin: Option<f64>,
    pub rules: Option<&'a Path>,
    pub clearance: Option<f64>,
    /// The weather cases checked: a coded survey point that no rule
    /// applying in one of them checks is said.
    pub cases: &'a [WeatherCase],
    /// The wires checked: a rule that takes none of them does not apply.
    pub wires: &'a ohl_clearance::WiresChecked<'a>,
    pub other_lines: &'a [PathBuf],
    /// The structure types and insulator assemblies another line's file is
    /// read with: this line's.
    pub structures: &'a Path,
    pub insulators: &'a Path,
    /// The libraries given by options: what another line's project does not
    /// hold itself is read from them ([`OtherLine::of_project`]).
    pub given: GivenLibraries<'a>,
    /// The project file the line is read from (its terrain surfaces, for
    /// the ground rules naming one); none: a line file.
    pub project: Option<&'a Path>,
    /// The sections and jumpers checked; none: every wire. The point cloud
    /// is read along them alone.
    pub scope: Option<WiresOn>,
    /// The ground is drawn too: read along the whole line.
    pub whole_ground: bool,
    /// The ground of a stored cloud may be made piece by piece as the checks
    /// go along the line, its pieces kept up to so many bytes
    /// ([`ohl_io::ground_walk`]); none: made at once.
    pub held_ground: Option<usize>,
    /// The most points of the rules held at once: more are read a stretch of
    /// as many at a time ([`crate::rule_stretches::check_ahead`]).
    pub held: usize,
    /// How long that reading and checking may take (none: by the count of
    /// the points).
    pub time_limit: Option<std::time::Duration>,
}

/// [`Options::held_ground`] of the option `--held-ground`: the largest number
/// asks for the ground made at once.
pub fn in_pieces(bytes: usize) -> Option<usize> {
    Some(bytes).filter(|b| *b != usize::MAX)
}

/// The sections and jumpers on the routes and alignments chosen
/// ([`ohl_line::Line::wires_on`]).
pub type WiresOn = (BTreeSet<String>, BTreeSet<String>);

/// The sections the cloud is read along for `scope`: its own, and those at
/// the ends of its jumpers, which hang from them (how far a jumper is looked
/// at is measured from those ends, [`ohl_clearance::reach::Chords`]). None:
/// every section, also where the scope has none.
fn read_along(line: &Line, (sections, jumpers): &WiresOn) -> Option<BTreeSet<String>> {
    let mut at: BTreeSet<String> = BTreeSet::new();
    for j in line.jumpers.iter().filter(|j| jumpers.contains(&j.id)) {
        at.extend(line.end_structures(&j.from));
        at.extend(line.end_structures(&j.to));
    }
    let ids: BTreeSet<String> = (line.sections.iter())
        .filter(|s| sections.contains(&s.id) || s.points.iter().any(|p| at.contains(&p.structure)))
        .map(|s| s.id.clone())
        .collect();
    (!ids.is_empty() && ids.len() < line.sections.len()).then_some(ids)
}

/// Another line the rules measure to.
pub(crate) struct OtherLine {
    /// The file it was read from.
    path: PathBuf,
    pub(crate) line: Line,
    /// The wires it is solved with: its project's; none (a line file): this
    /// line's.
    library: Option<ohl_cables::Library>,
}

impl OtherLine {
    /// The wires it is solved with, `own` this line's.
    pub(crate) fn wires<'a>(&'a self, own: &'a ohl_cables::Library) -> &'a ohl_cables::Library {
        self.library.as_ref().unwrap_or(own)
    }

    /// `line` of the project `path` with the project's own libraries, its
    /// routes' versions among them (as `ohl line` on that project reads them,
    /// 2026-12-31; before, this line's). Of a kind the project does not hold,
    /// the one `given`. `Err`: why they cannot be read; none is taken instead.
    fn of_project(path: &Path, line: Line, given: GivenLibraries) -> Result<Self, String> {
        let libs = Libraries::resolve(path, GivenLibraries::default())?;
        let from = |kind: &str, own: &Path, given: Option<&Path>| match given {
            Some(g) if libs.kind_folder(kind).is_none() => (g.to_path_buf(), true),
            _ => (own.to_path_buf(), false),
        };
        let kinds = [
            from("cables", &libs.cables, given.cables),
            from("structures", &libs.structures, given.structures),
            from("insulators", &libs.insulators, given.insulators),
        ];
        println!("other line {}:", path.display());
        for ((p, option), source) in kinds.iter().zip(&libs.sources) {
            match option {
                true => println!("  {}: {} (as given)", kind_of(source), p.display()),
                false => println!("  {source}"),
            }
        }
        let [(cables, _), (structures, _), (insulators, _)] = &kinds;
        let line = ohl_session::libraries::resolved(line, structures, insulators)?.0;
        let library = crate::wires::load(cables)?;
        let read = line.reading_wires();
        let named: BTreeSet<&str> = (read.sections.iter().map(|s| s.cable.as_str()))
            .chain(read.jumpers.iter().map(|j| j.cable.as_str()))
            .filter(|c| library.get(c).is_none())
            .collect();
        if !named.is_empty() {
            let named: Vec<&str> = named.into_iter().collect();
            return Err(format!("no wire type {}", named.join(", ")));
        }
        drop(read);
        Ok(Self {
            path: path.to_path_buf(),
            line,
            library: Some(library),
        })
    }
}

/// Why a rule to other lines finds no wire of one.
fn no_other_line(p: &Prepared) -> &'static str {
    match p.other_unread.is_empty() {
        true => "no other line: give --other-line FILE",
        false => "the other line's libraries cannot be read (below)",
    }
}

/// The kind of library a source of [`Libraries`] is of: "cables".
fn kind_of(source: &str) -> &str {
    source.split(':').next().unwrap_or(source)
}

/// That the line of the project `path` is not checked against, since its
/// libraries cannot be read.
fn other_line_unread(path: &Path, why: &str) -> String {
    format!(
        "the line of {}: its project's own libraries cannot be read ({why}). Left out: every \
         wire of that line, no other library being taken for it. Unsafe: this line's wires can \
         be nearer to them than required. Safe: put the libraries right in that project (`ohl \
         line` on it reads the same ones), then check again",
        path.display()
    )
}

/// The ground of one reading of the cloud.
pub(crate) struct Ground {
    pub terrain: Terrain,
    /// The points of each of its pieces, made when they are asked about
    /// ([`ohl_io::ground_walk`]); none: it is made already.
    pub counts: Option<Counts>,
}

/// A reading of the cloud as far beside the chords as `read`, m, and what was
/// said of it.
pub(crate) struct Reading {
    pub read: f64,
    pub ground: Ground,
    found: Found,
    said: Vec<String>,
}

/// Above so many ground points the memory for a ground made at once is said
/// before it is made.
const MANY: u64 = 30_000_000;

/// What a ground made at once takes while it is made, bytes a point (measured
/// 2026-12-31: 7.96 GB for 24.4 million).
const WHOLE_BYTES: f64 = 330.0;

/// The points of the rules' classes one reading found.
struct Found {
    /// In whole millimetres from the line's origin; none: more than are
    /// held.
    points: Option<PackedPoints>,
    count: u64,
    /// Where there are none, for point rules.
    gaps: Option<Gaps>,
}

/// The point cloud the ground and the points are read from.
pub(crate) struct Cloud {
    source: Box<dyn ohl_pointcloud::PointSource>,
    /// Where it is, to be opened again, and its points as they were when
    /// it was opened first.
    pub place: Place,
    pub as_it_was: ohl_pointcloud::of_spec::Held,
    /// The classes of the ground, and of the point rules that apply.
    ground: Vec<u8>,
    pub needed: Vec<u8>,
    /// The classes of noise: no sign that a place was scanned.
    pub noise: Vec<u8>,
    /// The most points of the rules held.
    pub held: usize,
    /// Half width of the corridor asked for, m, and in words.
    corridor: f64,
    asked: String,
    /// How far beside the spans' chords it is read, m.
    pub read: f64,
    max_edge: f64,
    thin: Option<f64>,
    /// The sections it is read along ([`read_along`]); none: every one.
    along: Option<BTreeSet<String>>,
    /// The ground along the whole line all the same.
    whole_ground: bool,
    /// The bytes the pieces of the ground may take ([`Options::held_ground`]).
    pub held_ground: Option<usize>,
}

impl Cloud {
    /// `line` with the sections the points are read along.
    pub fn part<'l>(&self, line: &'l Line) -> Cow<'l, Line> {
        let Some(ids) = &self.along else {
            return Cow::Borrowed(line);
        };
        let mut part = line.clone();
        part.sections.retain(|s| ids.contains(&s.id));
        Cow::Owned(part)
    }

    /// The ground and the points of the classes needed, as far beside the
    /// spans of `line` ([`Cloud::part`]) as [`Cloud::read`] says; the points in millimetres
    /// from `origin`, no more than [`Cloud::held`]; for point rules the places
    /// without points there. What was read is said (`scheme`: the class
    /// scheme's name).
    fn take(
        &self,
        line: &Line,
        origin: [f64; 3],
        scheme: &str,
        say: &mut dyn FnMut(String),
    ) -> Result<(Ground, Found), String> {
        let started = std::time::Instant::now();
        let (mut is_ground, mut is_needed) = ([false; 256], [false; 256]);
        for &c in &self.ground {
            is_ground[c as usize] = true;
        }
        for &c in &self.needed {
            is_needed[c as usize] = true;
        }
        let wanted: Vec<u8> = (0..=255u8)
            .filter(|&c| is_ground[c as usize] || is_needed[c as usize])
            .collect();
        // Corridor around the spans' chords (attachment to attachment):
        // the same for every weather case.
        let near = ohl_lidar::Corridor::along_spans(&self.part(line), self.read);
        // (The points of the rules never farther than along what is checked.)
        let wider = (self.whole_ground && self.along.is_some())
            .then(|| ohl_lidar::Corridor::along_spans(line, self.read));
        let corridor = wider.as_ref().unwrap_or(&near);
        let kept = |x: f64, y: f64| wider.is_none() || near.contains(x, y);
        // Exit clause: ~1 min per 10⁸ points from LAZ; 30 min is far beyond.
        let budget =
            ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(1800));
        // (In pieces: only counted here, read again where the wires are.)
        let maker = match self.held_ground.filter(|_| !self.whole_ground) {
            Some(_) => Maker::new(
                &*self.source,
                corridor,
                &self.ground,
                (self.thin, self.max_edge),
                None,
            )?,
            None => None,
        };
        let mut counted = (maker.is_some()).then(|| PerPiece::new(self.thin, self.max_edge));
        let mut ground_points = ohl_lidar::LowestPerCell::new(self.thin);
        let mut points = Some(PackedPoints::new(Some(Lattice::Millimetres(origin))));
        let mut count = 0u64;
        let mut take = |x: f64, y: f64, z: f64, c: u8| {
            if is_ground[c as usize] {
                match &mut counted {
                    Some(counted) => counted.add(x, y, z),
                    None => ground_points.add(x, y, z),
                }
            }
            if is_needed[c as usize] && kept(x, y) {
                count += 1;
                match &mut points {
                    Some(held) if held.len() < self.held => {
                        held.push((metres(millimetres([x, y, z], origin), origin), c));
                    }
                    more => *more = None,
                }
            }
        };
        let (stats, gaps) = if self.needed.is_empty() {
            let stats = (self.source).visit(Some(corridor), Some(&wanted), &budget, &mut take)?;
            (stats, None)
        } else {
            let (stats, gaps) = self.source.visit_and_gaps(
                corridor,
                &wanted,
                &self.noise,
                &budget,
                None,
                &mut take,
            )?;
            (stats, Some(gaps))
        };
        let ground_classes = &self.ground;
        let counts = counted.map(PerPiece::counts);
        let on_ground = match &counts {
            Some(c) => c.points,
            None => ground_points.points().len() as u64,
        };
        say(format!(
            "points: {} — {} read, {} skipped (other classes or outside the ±{} m corridor); {} decoded, {} used; classes: {}; ground {ground_classes:?}: {} points; for point rules: {} points",
            self.source.describe(),
            stats.read,
            stats.skipped,
            self.read,
            stats.points_read,
            stats.points_visited,
            scheme,
            on_ground,
            count
        ));
        if let Some(n) = ohl_clearance::reach::read_within(self.read, self.corridor, &self.asked) {
            say(format!("  {n}"));
        }
        if let Some(ids) = &self.along {
            say(format!(
                "  read along {} of {} sections, those checked and those their jumpers hang \
                 from{}",
                ids.len(),
                line.sections.len(),
                if self.whole_ground {
                    "; the ground, which is drawn, along all of them"
                } else {
                    ""
                }
            ));
        }
        let words = match self.thin {
            Some(c) => {
                format!("LiDAR ground: lowest point per {c} m cell (classes {ground_classes:?})")
            }
            None => format!("LiDAR ground: every point of classes {ground_classes:?}"),
        };
        let ground = match (maker, counts) {
            (Some(maker), Some(counts)) => {
                let pieces = counts.pieces;
                // (As a ground made at once says it.)
                let none = || {
                    format!(
                        "{on_ground} distinct points do not span a surface (need three not on a line)"
                    )
                };
                let maker = maker.within(counts.clone(), MAKING);
                let terrain = (maker.asked().filter(|_| on_ground > 2)).ok_or_else(none)?;
                say(format!(
                    "ground: {words}: {on_ground} points, {pieces} pieces of 1 km, each made \
                     where the wires are checked ({:.1?})",
                    started.elapsed()
                ));
                Ground {
                    terrain,
                    counts: Some(counts),
                }
            }
            _ => {
                if on_ground > MANY {
                    say(format!(
                        "  the ground is made at once: about {:.0} GB of memory for its {:.0} \
                         million points while it is made ({}); --thin 1, the lowest point per \
                         cell of 1 m, or fewer routes take less",
                        on_ground as f64 * WHOLE_BYTES / 1e9,
                        on_ground as f64 / 1e6,
                        self.why_at_once()
                    ));
                }
                let terrain = ground_points
                    .terrain(Some(self.max_edge))
                    .map_err(|e| e.to_string())?;
                say(ground_words(&words, &terrain, started));
                Ground {
                    terrain,
                    counts: None,
                }
            }
        };
        if let Some(c) = self.thin {
            say(format!("  note: {}", ohl_lidar::lowest_per_cell_note(c)));
        }
        let found = Found {
            points,
            count,
            gaps,
        };
        Ok((ground, found))
    }

    /// Why its ground is not made in pieces.
    fn why_at_once(&self) -> &'static str {
        if self.whole_ground {
            "it is drawn"
        } else if self.held_ground.is_none() {
            "the report shows it, or it is asked for so"
        } else if self.max_edge > ohl_terrain::pieces::SIDE / 4.0 {
            "--max-edge is above 256 m"
        } else {
            "only the points stored in a project are read piece by piece"
        }
    }

    /// Reads it `read` m beside the chords ([`Cloud::take`]), the points of
    /// the rules held whatever their number where `all`; what is said is kept.
    pub(crate) fn reading(
        &mut self,
        line: &Line,
        origin: [f64; 3],
        scheme: &str,
        (read, all): (f64, bool),
    ) -> Result<Reading, String> {
        let before = (self.read, self.held);
        self.read = read;
        if all {
            self.held = usize::MAX;
        }
        let mut said = Vec::new();
        let taken = self.take(line, origin, scheme, &mut |words| said.push(words));
        (self.read, self.held) = before;
        let (ground, found) = taken?;
        Ok(Reading {
            read,
            ground,
            found,
            said,
        })
    }
}

/// What every weather case is checked against.
pub struct Prepared {
    pub(crate) rules: Vec<Rule>,
    /// The calculation whose rules they are now ([`Prepared::turn_to`]).
    pub(crate) calc: Calc,
    scheme: ohl_lidar::ClassScheme,
    /// Terrain surface, if any.
    pub ground: Option<Terrain>,
    /// The ground is in pieces made when they are asked about, of so many
    /// points each ([`crate::rule_stretches::check_ahead`]).
    pub(crate) counts: Option<Counts>,
    /// The terrain surfaces the ground rules name, read from the project.
    pub surfaces: Vec<(String, Terrain)>,
    /// Points of the point rules' classes, held; none: more than that
    /// ([`Prepared::ahead`]).
    points: Option<PackedPoints>,
    /// How many there are.
    pub(crate) count: u64,
    /// What was solved and checked ahead, a stretch of the points at a time.
    pub(crate) ahead: Ahead,
    pub(crate) time_limit: Option<std::time::Duration>,
    /// There is a point cloud, or a survey with coded points of the rules'
    /// classes: none of it near is "nothing there", without it a point
    /// rule is not checked.
    pub has_points: bool,
    /// Where the cloud has no points along the line, for the point rules.
    pub gaps: Option<Gaps>,
    /// The cloud `ground` and `points` are read from, if any.
    pub(crate) cloud: Option<Cloud>,
    pub(crate) origin: [f64; 3],
    /// Classes of each rule (empty but for point rules).
    pub(crate) point_classes: Vec<Vec<u8>>,
    pub(crate) other_lines: Vec<OtherLine>,
    /// The other lines not checked against ([`other_line_unread`]).
    other_unread: Vec<String>,
    /// The rule file's `[check]`: its method, and whether it asks for the
    /// structures' local conditions, are taken.
    asked: ohl_clearance::CheckScope,
    /// Section potentials of this line and of the other lines.
    pub(crate) voltages: Vec<Option<Potential>>,
    pub(crate) other_voltages: Vec<Option<Potential>>,
    /// Survey points of the rules' classes without a height, not checked.
    without_height: Option<String>,
    /// What the LiDAR points and the surfaces built from them leave out:
    /// files of an import gone on without.
    missing: Vec<String>,
    /// The notes printed while it was read ([`Prepared::said`]).
    said: Vec<String>,
    /// The weather cases the rules name that the weather case file does not
    /// have ([`Prepared::see_cases`]).
    gone: NotChecked,
    /// The sections and jumpers on the routes and alignments chosen
    /// (`--route`, `--alignment`; [`ohl_line::Line::wires_on`]); none:
    /// every wire.
    pub scope: Option<WiresOn>,
    /// With some chosen: the line's others the rules between its wires
    /// compare them with ([`Prepared::look_beside`]).
    pub(crate) beside: Beside,
    /// Those alone are solved ([`Prepared::solve_chosen`]); none: every
    /// section.
    pub(crate) chosen: Option<Chosen>,
    /// The parameter set some sections are checked again under now
    /// ([`check_again`]): only their results are taken.
    pub(crate) again: Option<Again>,
}

impl Prepared {
    /// Looks for the weather cases the rules name in `project`: all the
    /// cases of the weather case file, whichever are run.
    pub fn see_cases(&mut self, project: &[ohl_weather::WeatherCase]) {
        self.gone = ohl_clearance::case_names::not_in_project(
            &self.rules,
            project.iter().map(|c| c.name.as_str()),
        );
    }

    /// What the LiDAR points and the surfaces built from them leave out:
    /// files of an import gone on without.
    pub fn missing(&self) -> &[String] {
        &self.missing
    }

    /// The notes printed while the ground, the points and the rules were
    /// read: they count in the verdict
    /// ([`crate::verdict::Verdict::with_notes`]).
    pub fn said(&self) -> &[String] {
        &self.said
    }

    /// Whether the ground and the points are read from a point cloud.
    pub fn reads_cloud(&self) -> bool {
        self.cloud.is_some()
    }

    /// Reads the cloud again where the rules applying to `case` look
    /// farther beside the spans of `line` than it was read, from `wires`
    /// ([`ohl_clearance::reach::read_width`]).
    ///
    /// Expected cost: a look at every wire point; seldom the reading again
    /// (some seconds per 10⁷ points).
    pub fn read_for(&mut self, line: &Line, case: &str, wires: &[Wire]) -> Result<(), String> {
        let Some(cloud) = &mut self.cloud else {
            return Ok(());
        };
        let rules = (self.rules.iter()).filter(|r| ohl_clearance::applies(r, case));
        let width = ohl_clearance::reach::read_width(&cloud.part(line), rules, wires);
        let Some(farther) = ohl_clearance::reach::read_again(width, cloud.read) else {
            return Ok(());
        };
        // (Read ahead for the wires of this case, or now. The points checked in
        // stretches, or held: as decided when it was read first.)
        let all = self.points.is_some();
        let ahead = self.ahead.readings.pop_front();
        let Reading {
            ground,
            found,
            said,
            ..
        } = match ahead.filter(|r| r.read == farther) {
            Some(reading) => reading,
            None => cloud.reading(line, self.origin, &self.scheme.name, (farther, all))?,
        };
        for words in said {
            println!("{words}");
        }
        cloud.read = farther;
        if all {
            cloud.held = usize::MAX;
        }
        (self.ground, self.counts) = (Some(ground.terrain), ground.counts);
        (self.points, self.count, self.gaps) = (found.points, found.count, found.gaps);
        Ok(())
    }

    /// In plan: a screen's band, not its 1000 m (2026-10-27); at height
    /// `top` (the highest wire point: a rule's altitude term).
    fn reach(&self, rule: &Rule, top: f64) -> f64 {
        rule.reach_in_plan(&self.voltages, &self.other_voltages, top)
    }

    /// `line` as its wires are checked in `cases`: with the structures'
    /// local conditions when asked (`flag`, or the rule file's `[check]
    /// local`), the other lines with theirs; whether asked, and what to
    /// say: of the other lines also what the solve of their wires leaves
    /// out ([`ohl_clearance::solve_notes::of`], as of this line).
    pub fn take_local(
        &mut self,
        line: &Line,
        library: &ohl_cables::Library,
        cases: &[WeatherCase],
        flag: bool,
    ) -> (Line, bool, Vec<String>) {
        let asked = flag || self.asked.local;
        let take = |l: Line| {
            crate::local::conditions(
                l,
                ohl_line::local::Purpose::Clearance,
                cases,
                asked,
                crate::local::TO_TAKE,
            )
        };
        let (line, mut notes) = take(line.clone());
        notes.extend(self.method_notes(&line));
        let line = self.by_method(line);
        for o in &mut self.other_lines {
            let gives = ohl_line::local::has_local(&o.line);
            let (other, mut said) = take(o.line.clone());
            // (They are solved by their own calculations. That structures
            // are taken as rigid is said once, with this line's notes.)
            ohl_clearance::solve_notes::add(
                &mut said,
                ohl_clearance::solve_notes::of(
                    &other,
                    Some(o.wires(library)),
                    [],
                    ohl_clearance::solve_notes::Check {
                        rigid: false,
                        ..ohl_clearance::solve_notes::Check::below(&[None])
                    },
                ),
            );
            if gives || !said.is_empty() {
                notes.extend(said.into_iter().map(|n| format!("{}: {n}", other.name)));
            }
            o.line = other;
        }
        (line, asked, notes)
    }

    /// `line` with every section solved by the method the rule file's
    /// `[check]` gives (2026-12-28; before, dropped without a word).
    pub fn by_method(&self, line: Line) -> Line {
        match ohl_clearance::check_scope::line_by(&line, self.asked.method) {
            std::borrow::Cow::Owned(l) => l,
            std::borrow::Cow::Borrowed(_) => line,
        }
    }

    /// What to say of the rule file's `[check]`: its method taken, the rest
    /// not.
    pub fn method_notes(&self, line: &Line) -> Vec<String> {
        use ohl_clearance::check_scope::Key;
        if self.rules.is_empty() {
            return Vec::new();
        }
        let method = ohl_clearance::CheckScope {
            method: self.asked.method,
            ..Default::default()
        };
        let mut out = method.taken_notes(line, []);
        out.extend(self.asked.not_taken(Some(line), &[Key::Method]));
        out
    }

    /// From here on only the sections and jumpers chosen of `line`
    /// ([`Prepared::scope`]) are listed and checked, and the rest solved only
    /// where they need it; what to say of it.
    pub fn solve_chosen(&mut self, line: &Line) -> Option<String> {
        let beside = &self.beside;
        self.chosen = (self.scope.as_ref()).and_then(|on| Chosen::of(line, on, beside));
        self.chosen.as_ref().map(|c| c.words(line))
    }

    /// With routes or alignments chosen: which other sections and jumpers of
    /// `line` have a wire that the rules between the wires of one line can
    /// ask a distance to from one of those chosen, in the weather cases
    /// `cases`. They are solved and compared with those chosen, not with each
    /// other (2026-12-30; before, those chosen with each other only).
    ///
    /// Expected cost: a pass over the line.
    pub fn look_beside(&mut self, line: &Line, cases: &[WeatherCase]) {
        let Some((sections, jumpers)) = &self.scope else {
            return;
        };
        let cases: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
        let found = Beside::of(
            line,
            (&|s| sections.contains(s), &|j| jumpers.contains(j)),
            &|s| !sections.contains(s),
            &self.rules,
            &cases,
            &self.voltages,
        );
        // (Without such a rule none is compared: what a jumper chosen hangs
        // from is solved with it.)
        self.beside = match found.reach {
            Some(_) => found,
            None => Beside::default(),
        };
    }

    /// Whether wire `section` (`jumper:ID` for a jumper) is on the routes and
    /// alignments chosen.
    pub(crate) fn takes(&self, section: &str) -> bool {
        let Some((sections, jumpers)) = &self.scope else {
            return true;
        };
        match section.strip_prefix("jumper:") {
            Some(j) => jumpers.contains(j),
            None => sections.contains(section),
        }
    }

    /// Whether it is one of those, or compared with them.
    pub(crate) fn reads(&self, section: &str) -> bool {
        self.takes(section)
            || match section.strip_prefix("jumper:") {
                Some(j) => self.beside.jumpers.contains(j),
                None => self.beside.sections.contains(section),
            }
    }

    /// Whether the pair of the wires `a` and `b` of the line is one of the
    /// check now: with one of those chosen, and one checked again under the
    /// parameter set the line is solved under, if it is under another
    /// ([`check_again`]).
    fn takes_pair(&self, a: &Wire, b: &Wire) -> bool {
        let again = |w: &Wire| self.again.as_ref().is_none_or(|x| x.takes(&w.section));
        (self.takes(&a.section) || self.takes(&b.section)) && (again(a) || again(b))
    }

    /// Whether some section or jumper chosen is checked again under `set`:
    /// else it is only the other wire of a pair there.
    pub(crate) fn takes_some(&self, set: &Again) -> bool {
        set.sections.iter().any(|s| self.takes(s))
            || (set.jumpers.iter()).any(|j| self.takes(&format!("jumper:{j}")))
    }

    /// The rules.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// The LiDAR class scheme.
    pub fn scheme(&self) -> &ohl_lidar::ClassScheme {
        &self.scheme
    }

    /// Checks with those of the rules `all` of calculation `calc` from now on
    /// (decided 2026-11-01: the rules of one calculation at a time,
    /// [`ohl_clearance::calculation::only`]; the same rules in the same
    /// places).
    pub fn turn_to(&mut self, all: &[Rule], calc: Calc) {
        self.rules = ohl_clearance::calculation::only(all, calc);
        self.calc = calc;
    }

    /// Checks with all of the `rules` again.
    pub fn set_rules(&mut self, rules: Vec<Rule>) {
        (self.rules, self.calc) = (rules, None);
    }

    /// Whether there are more points of the rules than are held: they are
    /// checked in stretches ([`crate::rule_stretches::check_ahead`]).
    pub fn in_stretches(&self) -> bool {
        self.points.is_none()
    }

    /// Whether anything is solved and checked ahead
    /// ([`crate::rule_stretches::check_ahead`]).
    pub fn goes_ahead(&self) -> bool {
        self.in_stretches() || self.counts.is_some()
    }

    /// The ground, where it is made at once: to be drawn.
    pub fn whole_ground(&self) -> Option<&Terrain> {
        self.ground.as_ref().filter(|_| self.counts.is_none())
    }

    /// Classes of each rule (empty but for point rules).
    pub fn point_classes(&self) -> &[Vec<u8>] {
        &self.point_classes
    }

    /// Feeds the points held of `classes` to `visit`. An error: there are
    /// more than were held (never checked against none).
    pub fn feed_points(
        &self,
        classes: &[u8],
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(), String> {
        let points = (self.points.as_ref()).ok_or("the points of the rules are not held")?;
        points.feed(classes, visit);
        Ok(())
    }
}

/// "380-1 (AC 380 kV, 50 Hz): 126 sections, …, earthed: 47 sections".
fn voltage_summary(line: &Line) -> Result<String, String> {
    let phases = line.section_phases().map_err(|e| e.to_string())?;
    let mut counts: Vec<(Option<usize>, usize)> = Vec::new();
    for a in phases.values() {
        let k = a.map(|(k, _)| k);
        match counts.iter_mut().find(|c| c.0 == k) {
            Some(c) => c.1 += 1,
            None => counts.push((k, 1)),
        }
    }
    counts.sort_by_key(|c| c.0.unwrap_or(usize::MAX));
    Ok(counts
        .iter()
        .map(|(k, n)| match k {
            Some(k) => {
                let s = &line.systems[*k];
                format!(
                    "{} ({} {} kV{}): {n}",
                    s.id,
                    match s.kind {
                        SystemKind::Ac => "AC",
                        SystemKind::Dc => "DC",
                    },
                    s.voltage_kv,
                    s.frequency_hz
                        .map_or(String::new(), |f| format!(", {f} Hz"))
                )
            }
            None => format!("earthed (0 kV): {n}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
        + " sections")
}

/// Lines of the report for one result.
fn describe(r: &WireResult) -> String {
    let mut parts = Vec::new();
    if let Some(h) = r.vertical {
        parts.push(format!(
            "vertical {:.2} m{}",
            h.distance,
            match (r.required.vertical, r.vertical_violations) {
                (Some(_), n) if n > 0 => format!(" ({n} below)"),
                _ => String::new(),
            }
        ));
    }
    if let Some(h) = r.radial {
        parts.push(format!(
            "radial {:.2} m{}",
            h.distance,
            match (r.required.radial, r.radial_violations) {
                (Some(_), n) if n > 0 => format!(" ({n} below)"),
                _ => String::new(),
            }
        ));
    }
    parts.join(", ")
}

/// `S1 span 0`, `jumper:J1`; a jumper in its second stable shape in still
/// air: `jumper:J1, other shape`.
fn wire_name(w: &Wire) -> String {
    if w.section.starts_with("jumper:") || w.other_shape {
        w.named_section()
    } else {
        format!("{} span {}", w.section, w.span)
    }
}

/// A span's structures as two CSV fields (2026-12-02): of `line`'s own
/// wire `w` (none — a jumper, another line's wire, no wire: two empty
/// fields).
fn structure_fields(line: Option<&Line>, w: Option<&Wire>) -> String {
    match (line, w) {
        (Some(line), Some(w)) => line
            .span_structures(&w.section, w.span)
            .map(|s| csv_field(&s))
            .join(","),
        _ => ",".to_owned(),
    }
}

/// One row per result and measure for the CSV: `a` is a wire of
/// `line`, `b` of `b_line` (none: another line's, its structures not
/// known).
pub(crate) fn csv_rows(
    out: &mut String,
    rule: &Rule,
    (a, line): (&Wire, &Line),
    (b, b_line): (Option<&Wire>, Option<&Line>),
    r: &WireResult,
) {
    for (kind, hit, required, count) in r.measures() {
        let Some(h) = hit else { continue };
        let [distance, required, _] = written::cells(h.distance, required);
        let _ = writeln!(
            out,
            "{},{kind},{},{},{},{},{},{},{distance},{required},{count},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{}",
            csv_field(&rule.name),
            csv_field(&a.named_section()),
            a.span,
            structure_fields(Some(line), Some(a)),
            b.map_or(String::new(), |w| csv_field(&w.named_section())),
            b.map_or(String::new(), |w| w.span.to_string()),
            structure_fields(b_line, b),
            h.wire[0],
            h.wire[1],
            h.wire[2],
            h.target[0],
            h.target[1],
            h.target[2],
            h.class.map_or(String::new(), |c| c.to_string()),
        );
    }
}

/// Lowest vertical and radial over results, with where.
fn lowest<'a>(results: impl Iterator<Item = &'a WireResult> + Clone) -> String {
    ohl_clearance::lowest(results, true)
}

fn marker(extras: &mut ViewerExtras, rule: &Rule, label: String, r: &WireResult) {
    // A vertical clearance's mark straight above (below) its target, at
    // the wire's height (decided 2026-10-22).
    let worst = [(r.vertical, true), (r.radial, false)]
        .into_iter()
        .filter_map(|(h, v)| h.map(|h| (h.drawn(v).0, h.distance)))
        .min_by(|x, y| x.1.total_cmp(&y.1));
    if let Some((at, _)) = worst {
        extras.markers.push((at, format!("{}: {label}", rule.name)));
    }
}

/// Prints the note `n` and keeps it in `said`.
fn say(said: &mut Vec<String>, n: String) {
    println!("  note: {n}");
    said.push(n);
}

/// Loads everything the checks need, once.
pub fn prepare(line: &Line, o: &Options) -> Result<Prepared, String> {
    let mut said = Vec::new();
    let (mut rules, asked) = match o.rules {
        Some(path) => {
            let set = RuleSet::load_with(path, &(&line.defaults).into())?;
            (set.rules, set.check.unwrap_or_default())
        }
        None => Default::default(),
    };
    if let Some(v) = o.clearance {
        rules.extend(RuleSet::ground(v).rules);
    }
    if rules.is_empty() && (o.terrain.is_some() || o.lidar.is_some() || o.pointcloud.is_some()) {
        // Ground only: still report the lowest ground clearance.
        let mut r = RuleSet::ground(0.0).rules;
        r[0].vertical = None;
        rules = r;
    }
    // Points: a project's point cloud or LAS/LAZ tiles, one interface.
    let place = match (o.pointcloud, o.lidar) {
        // A project's cloud or a COPC file.
        (Some(spec), _) => Some(Place::Spec(spec.to_owned())),
        (None, Some(dir)) => Some(Place::Tiles(dir.to_owned())),
        (None, None) => None,
    };
    let as_it_was = ohl_pointcloud::of_spec::Held::of(o.pointcloud)?;
    let source = (place.as_ref()).map(|p| p.cloud().open()).transpose()?;
    // Class scheme: given, else the one stored with the points, else ASPRS.
    let scheme = match (
        o.lidar_classes,
        source.as_ref().and_then(|s| s.class_scheme()),
    ) {
        (Some(p), _) => ohl_lidar::ClassScheme::load(p)?,
        (None, Some(text)) => ohl_lidar::ClassScheme::parse(&text)?,
        (None, None) => ohl_lidar::ClassScheme::asprs(),
    };
    // Classes of each rule (empty but for point rules).
    let mut point_classes = Vec::new();
    for rule in &rules {
        let classes = rule.point_classes(|role| scheme.codes_with_role(role));
        if classes.is_empty() && matches!(rule.target, Target::Points { .. }) {
            return Err(format!(
                "rule \"{}\": no class of \"{}\" matches",
                rule.name, scheme.name
            ));
        }
        point_classes.push(classes);
    }
    let point_rules = rules
        .iter()
        .any(|r| matches!(r.target, Target::Points { .. }));
    if point_rules && source.is_none() && o.terrain.is_none() {
        return Err(
            "point rules need --pointcloud, --lidar or a survey file with coded points \
             (--terrain)"
                .into(),
        );
    }

    // The rules that apply: in a weather case checked, to a wire checked.
    // The classes of the others are not read.
    let applies =
        |r: &Rule| o.wires.takes(r) && o.cases.iter().any(|c| ohl_clearance::applies(r, &c.name));
    let needed: BTreeSet<u8> = rules
        .iter()
        .zip(&point_classes)
        .filter(|(r, _)| applies(r))
        .flat_map(|(_, classes)| classes.iter().copied())
        .collect();
    let needed = Vec::from_iter(needed);

    // The withheld points of the classes read (O41): the point rules' and
    // the ground's.
    if let Some(spec) = o.pointcloud.filter(|_| o.terrain.is_none()) {
        let mut read = scheme.codes_with_role(o.ground_role);
        read.extend(&needed);
        if let Some(n) = ohl_pointcloud::of_spec::withheld_note(
            &ohl_pointcloud::of_spec::withheld_of(spec)?,
            |c| read.contains(&c),
        ) {
            say(&mut said, n);
        }
    }

    // The files gone on without, of the points read and of the stored
    // surfaces the rules name.
    let mut missing = Vec::new();
    if let Some(spec) = o.pointcloud.filter(|_| o.terrain.is_none()) {
        let files = ohl_pointcloud::of_spec::missing_of(spec)?;
        missing.extend(ohl_pointcloud::importing::without_words(&files));
    }
    let named: Vec<&str> = rules.iter().filter_map(|r| r.surface.as_deref()).collect();
    if let Some(file) = o.project.filter(|_| !named.is_empty()) {
        let session = crate::project::open_read_only(file)?;
        for words in crate::zones_run::missing_points(file, &session, &named)? {
            if !missing.contains(&words) {
                missing.push(words);
            }
        }
    }

    let origin = line.structures.first().map_or([0.0; 3], |s| s.position);
    let mut found = Found {
        points: Some(PackedPoints::new(Some(Lattice::Millimetres(origin)))),
        count: 0,
        gaps: None,
    };
    let started = std::time::Instant::now();
    // What a LiDAR ground of the lowest point per cell leaves out.
    let mut without_height = None;
    // Coded survey points of the point rules' classes.
    let mut coded = 0;
    let has_cloud = source.is_some();
    let mut cloud = None;
    let mut counts = None;
    let ground = match (o.terrain, source) {
        (Some(path), _) => {
            // Its points sorted by the scheme's survey codes (O28): those
            // of a class without the ground role leave the terrain, the
            // coded ones are targets of the point rules of their class.
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let read = ohl_terrain::read_points(&text).map_err(|e| e.to_string())?;
            drop(text);
            let split = ohl_lidar::survey::split_owned(read, &scheme, o.ground_role);
            for n in split.notes() {
                println!("  note: {n}");
            }
            without_height = crate::zones_run::coded_without_height(&split);
            for t in split.targets.iter().filter(|t| needed.contains(&t.class)) {
                if let Some(held) = &mut found.points {
                    held.push((metres(millimetres(t.xyz, origin), origin), t.class));
                }
                coded += 1;
            }
            if coded > 0 {
                println!("survey: {coded} coded point(s) of the point rules' classes");
            }
            let on_ground = rules
                .iter()
                .any(|r| matches!(r.target, Target::Ground) && applies(r));
            for n in ohl_lidar::survey::unchecked_notes(&split.targets, &needed, on_ground) {
                say(&mut said, n);
            }
            let ground = Terrain::from_points(&split.ground, None).map_err(|e| e.to_string())?;
            // Said with every result (help review 2026-12-06, Q12).
            let words = format!(
                "survey file {}",
                path.file_name()
                    .map_or(String::new(), |n| n.to_string_lossy().into_owned())
            );
            println!("{}", ground_words(&words, &ground, started));
            Some(ground)
        }
        (None, Some(source)) => {
            let ground = scheme.codes_with_role(o.ground_role);
            if ground.is_empty() {
                return Err(format!(
                    "no class of \"{}\" has the role \"{}\"",
                    scheme.name, o.ground_role
                ));
            }
            let from = Cloud {
                source,
                place: place.ok_or("no place of the points")?,
                as_it_was,
                held: o.held,
                ground,
                needed,
                noise: scheme.codes_with_role("noise"),
                corridor: o.corridor,
                asked: match o.corridor_option {
                    Some(option) => format!("{option} {} m", o.corridor),
                    None => format!("{} m otherwise", o.corridor),
                },
                read: o.corridor,
                max_edge: o.max_edge,
                thin: o.thin,
                along: o.scope.as_ref().and_then(|s| read_along(line, s)),
                whole_ground: o.whole_ground,
                held_ground: o.held_ground,
            };
            let mut say = |words| println!("{words}");
            let (ground, near) = from.take(line, origin, &scheme.name, &mut say)?;
            (found, counts) = (near, ground.counts);
            cloud = Some(from);
            Some(ground.terrain)
        }
        (None, None) => None,
    };
    let mut other_lines: Vec<OtherLine> = Vec::new();
    let mut other_unread = Vec::new();
    for path in o.other_lines {
        let line = crate::project::load_line(path)?;
        if !crate::project::is_project(path) {
            other_lines.push(OtherLine {
                path: path.clone(),
                line: ohl_session::libraries::resolved(line, o.structures, o.insulators)?.0,
                library: None,
            });
            continue;
        }
        match OtherLine::of_project(path, line, o.given) {
            Ok(other) => other_lines.push(other),
            Err(why) => other_unread.push(other_line_unread(path, &why)),
        }
    }
    // (Without a rule to other lines none is looked at.)
    if !rules.iter().any(|r| r.target == Target::OtherLines) {
        other_unread.clear();
    }
    // Voltages: every rule must have a requirement for each one it meets.
    let voltages = ohl_clearance::voltages_of(line)?;
    let mut other_voltages: Vec<Option<Potential>> = Vec::new();
    for other in &other_lines {
        for p in ohl_clearance::voltages_of(&other.line)? {
            if !other_voltages.contains(&p) {
                other_voltages.push(p);
            }
        }
    }
    if rules.iter().any(Rule::by_voltage) {
        println!("systems: {}", voltage_summary(line)?);
        for other in &other_lines {
            println!(
                "  other line {}: {}",
                other.path.display(),
                voltage_summary(&other.line)?
            );
        }
    }
    for rule in &rules {
        rule.check_voltages(&voltages, &other_voltages)?;
    }
    // The surfaces the ground rules name, from the project.
    let mut surfaces: Vec<(String, Terrain)> = Vec::new();
    for r in &rules {
        let Some(n) = &r.surface else { continue };
        if surfaces.iter().any(|(m, _)| m == n) {
            continue;
        }
        let read = o
            .project
            .ok_or_else(|| "the surfaces are in a project file (.ohl)".to_owned())
            .and_then(crate::project::open_read_only)
            .and_then(|s| s.surface(n).map_err(|e| e.to_string()))
            .and_then(|(points, triangles)| {
                Terrain::from_mesh(points, triangles).map_err(|e| e.to_string())
            });
        match read {
            Ok(t) => {
                println!(
                    "surface {n} (rule \"{}\"): {} triangles",
                    r.name,
                    t.num_triangles()
                );
                if t.no_heights() > 0 {
                    println!(
                        "  note: {}: there is no ground there",
                        ohl_terrain::no_height_words(t.no_heights())
                    );
                }
                surfaces.push((n.clone(), t));
            }
            Err(e) => println!("  note: rule \"{}\": surface {n} not read: {e}", r.name),
        }
    }
    // "Down to the ground" by the terrain's classes (decided 2026-11-11):
    // the rules that do not give it take it when all their classes are
    // classes the terrain surface is built from (--ground-role); said.
    for n in ohl_clearance::rules::default_to_ground(
        &mut rules,
        &point_classes,
        &scheme.codes_with_role(o.ground_role),
    ) {
        say(&mut said, n);
    }
    // Vertical point rules that cannot see a wire beside a tall object
    // (2026-11-11), once per rule.
    let point_rules: Vec<(&ohl_clearance::Rule, Vec<u8>)> =
        rules.iter().zip(point_classes.iter().cloned()).collect();
    for n in ohl_clearance::rules::beside_notes(&point_rules) {
        say(&mut said, n);
    }
    drop(point_rules);
    Ok(Prepared {
        rules,
        scheme,
        ground,
        counts,
        surfaces,
        has_points: has_cloud || coded > 0,
        points: found.points,
        count: found.count,
        gaps: found.gaps,
        ahead: Ahead::default(),
        time_limit: o.time_limit,
        calc: None,
        cloud,
        origin,
        point_classes,
        other_lines,
        other_unread,
        asked,
        voltages,
        other_voltages,
        without_height,
        missing,
        said,
        gone: NotChecked::default(),
        scope: o.scope.clone(),
        beside: Beside::default(),
        chosen: None,
        again: None,
    })
}

/// "ground: survey file g.csv: 1200 points, 2300 triangles (3.1 ms)".
fn ground_words(words: &str, g: &Terrain, started: std::time::Instant) -> String {
    format!(
        "ground: {words}: {} points, {} triangles ({:.1?})",
        g.num_points(),
        g.num_triangles(),
        started.elapsed()
    )
}

/// The CSV header of the clearance rows ([`check`], [`cross_cases`],
/// [`envelope_report`]): per-case rows, then envelope rows with
/// `case = envelope` and the case that governs each value.
pub const CSV_HEADER: &str = "case,rule,measure,section,span,from_structure,to_structure,other_section,other_span,other_from_structure,other_to_structure,clearance_m,required_m,violations,wire_x,wire_y,wire_z,target_x,target_y,target_z,class,governing_case\n";

fn rule_header(rule: &Rule, p: &Prepared) -> String {
    let required = |r: &Option<ohl_clearance::Requirement>| {
        r.as_ref().map_or("-".to_owned(), |v| v.to_string())
    };
    format!(
        "rule \"{}\"{} ({}): required vertical {}, radial {} (to the conductor's surface)",
        rule.name,
        rule.calculation
            .map_or(String::new(), |c| format!(", wires by {}", c.label())),
        match &rule.target {
            Target::Ground => "ground".to_owned(),
            Target::Points { .. } => format!(
                "points of classes {:?}",
                rule.point_classes(|role| p.scheme.codes_with_role(role))
            ),
            Target::SameLine { .. } => "other wires of this line".to_owned(),
            Target::OtherLines => "wires of other lines".to_owned(),
        },
        required(&rule.vertical),
        required(&rule.radial)
    )
}

/// The wires of one weather case, kept for checks across cases.
pub struct CaseWires {
    /// Case name.
    pub case: String,
    /// The case in the results: its name, and the parameter set it is
    /// checked again under.
    label: String,
    /// This line's wires.
    pub wires: LineWires,
    /// Other lines' wires.
    pub other: Vec<Wire>,
    /// The jumpers with two shapes without wind that a rule checked here
    /// takes.
    still: ohl_clearance::positions::StillShapes,
    /// The suspension strings the wire lifts.
    lifted: ohl_line::solve::LiftedStrings,
    /// What the rules did not check in the case.
    not_checked: NotChecked,
}

/// What makes it safe where a wire of a route not chosen may be left out.
const WHOLE_LINE: &str = "no route or alignment chosen, the whole line checked.";

/// What the rules of `p` did not check in the cases `all`: those found in
/// each, and the rules none of whose cases is one of them.
pub fn not_checked<'a>(p: &Prepared, all: impl Iterator<Item = &'a CaseWires>) -> NotChecked {
    let all: Vec<&CaseWires> = all.collect();
    let mut out = ohl_clearance::cases_not_run(&p.rules, all.iter().map(|c| c.case.as_str()));
    for c in &all {
        out.merge(c.not_checked.clone());
    }
    if let Some(n) = &p.without_height {
        out.other(n.clone());
    }
    if let Some(n) = &p.ahead.unfinished {
        out.other(n.clone());
    }
    let wires = (all.iter()).flat_map(|c| &c.wires.all);
    if let Some(n) = outside_words(wires, &p.beside.bounds, WHOLE_LINE) {
        out.other(n);
    }
    for words in p.missing.iter().chain(&p.other_unread) {
        out.other(words.clone());
    }
    out.merge(p.gone.clone());
    out
}

/// Prints what was not checked — a note per rule, the spans (the first of
/// them) — and adds a row for each to the CSV `csv` (`case` "not checked",
/// `measure` why, the wire's point: the middle of the part without ground).
pub fn report_not_checked(line: &Line, not: &NotChecked, csv: &mut String) {
    let Some(summary) = not.summary() else {
        return;
    };
    println!("NOT ALL CHECKED: {summary}");
    for n in not.notes() {
        println!("  {n}");
    }
    print_spans(not);
    for r in not.rows() {
        let (section, span, from_to, at) = match r.span {
            Some(s) => (
                csv_field(&s.section),
                s.span.to_string(),
                line.span_structures(&s.section, s.span)
                    .map(|s| csv_field(&s))
                    .join(","),
                s.at.map(|v| format!("{v:.3}")).join(","),
            ),
            None => (String::new(), String::new(), ",".into(), ",,".into()),
        };
        let _ = writeln!(
            csv,
            "not checked,{},{},{section},{span},{from_to},,,,,,,,{at},,,,,",
            csv_field(&r.entry.rule),
            csv_field(&r.why()),
        );
    }
}

/// How many of the spans without (enough) ground are listed.
const LISTED: usize = 20;

/// Prints the spans of `not` without ground under them, the most of a span
/// first, then those beside which it ends too near (at most [`LISTED`]).
pub(crate) fn print_spans(not: &NotChecked) {
    let rows = not.rows();
    let spans: Vec<_> = rows.iter().filter_map(|r| Some((r, r.span?))).collect();
    for (r, s) in spans.iter().take(LISTED) {
        println!(
            "    {:<24} {}: {} ({}at {:.1}, {:.1})",
            s.name(),
            r.entry.rule,
            r.why(),
            if s.beside.is_none() {
                format!("{:.0} m ", s.length)
            } else {
                String::new()
            },
            s.at[0],
            s.at[1]
        );
    }
    if spans.len() > LISTED {
        println!("    … and {} more", spans.len() - LISTED);
    }
}

/// The notes of the cases checked `all`: their jumpers that can rest in two
/// shapes without wind and the suspension strings the wire lifts
/// (2026-12-17).
pub fn still_shape_notes<'a>(all: impl IntoIterator<Item = &'a CaseWires>) -> Vec<String> {
    let mut still = ohl_clearance::positions::StillShapes::default();
    let mut lifted = ohl_line::solve::LiftedStrings::default();
    for c in all {
        still.merge(&c.still);
        lifted.merge(&c.lifted);
    }
    let mut notes = lifted.notes();
    notes.extend(still.notes());
    notes
}

/// Prints and records wire-pair results: the first wires of `line`, the
/// second of `b_line` (none: other lines').
#[allow(clippy::too_many_arguments)]
fn report_pairs(
    rule_index: usize,
    rule: &Rule,
    label: &str,
    (a_wires, line): (&[Wire], &Line),
    (b_wires, b_line): (&[Wire], Option<&Line>),
    pairs: &[PairResult],
    rows: &mut String,
    extras: &mut ViewerExtras,
    env: &mut ohl_clearance::Envelope,
) {
    println!(
        "  {} wire pairs within reach; {}",
        pairs.len(),
        lowest(pairs.iter().map(|p| &p.result))
    );
    let bad: Vec<&PairResult> = pairs.iter().filter(|p| p.result.violates()).collect();
    println!("  pairs below the required clearance: {}", bad.len());
    for pr in bad.iter().take(20) {
        println!(
            "    {:<24} – {:<24} {}",
            wire_name(&a_wires[pr.a]),
            wire_name(&b_wires[pr.b]),
            describe(&pr.result)
        );
    }
    for pr in &bad {
        marker(
            extras,
            rule,
            format!(
                "{} – {} ({label})",
                wire_name(&a_wires[pr.a]),
                wire_name(&b_wires[pr.b])
            ),
            &pr.result,
        );
    }
    for pr in pairs {
        csv_rows(
            rows,
            rule,
            (&a_wires[pr.a], line),
            (Some(&b_wires[pr.b]), b_line),
            &pr.result,
        );
        env.add(
            rule_index,
            label,
            &wire_name(&a_wires[pr.a]),
            Some(&wire_name(&b_wires[pr.b])),
            &pr.result,
        );
    }
}

/// Appends rows prefixed with the case (and an empty governing case).
fn push_rows(csv: &mut String, case: &str, rows: &str) {
    let name = csv_field(case);
    for row in rows.lines() {
        let _ = writeln!(csv, "{name},{row},");
    }
}

/// The wires of a line in a weather case, in its order.
#[derive(Default)]
pub struct LineWires {
    /// Those checked, and with routes or alignments chosen the others they
    /// are compared with.
    pub all: Vec<Wire>,
    /// Those checked, where they are not all of them.
    own: Option<Vec<Wire>>,
}

impl LineWires {
    /// Those checked.
    pub fn own(&self) -> &[Wire] {
        self.own.as_deref().unwrap_or(&self.all)
    }
}

/// The wires of `line` checked: every one in both shapes, on the routes and
/// alignments chosen only (decided 2026-10-27), and the others they are
/// compared with.
pub(crate) fn checked_wires(
    p: &Prepared,
    line: &Line,
    shapes: &[SectionShape],
    jumpers: &[JumperShape],
) -> LineWires {
    let mut all = wires_both_shapes(line, shapes, jumpers);
    if p.scope.is_none() {
        return LineWires { all, own: None };
    }
    all.retain(|w| p.reads(&w.section));
    let takes = |w: &&Wire| p.takes(&w.section);
    let own = (!all.iter().all(|w| takes(&w))).then(|| all.iter().filter(takes).cloned().collect());
    LineWires { all, own }
}

/// The other lines in weather case `case`, as the rules of `p` now meet them
/// (none without rules).
pub(crate) fn other_lines_in(
    p: &Prepared,
    library: &ohl_cables::Library,
    case: &WeatherCase,
) -> Result<Others, String> {
    let mut out = Others::default();
    if p.rules.is_empty() {
        return Ok(out);
    }
    let to_others = (p.rules.iter())
        .filter(|r| ohl_clearance::applies(r, &case.name))
        .any(|r| r.target == Target::OtherLines);
    for of in &p.other_lines {
        let (other, library) = (&of.line, of.wires(library));
        let solved = ohl_line::solve::solve_line(other, library, case);
        let shapes: Vec<SectionShape> =
            ohl_clearance::implausible::real_sections(other, library, case, solved)
                .into_iter()
                .collect::<Result<_, _>>()
                .map_err(|e| format!("{}: {e}", other.name))?;
        let jumpers: Vec<JumperShape> =
            ohl_loads::jumper_sets::solve_jumpers(other, library, case, &shapes)
                .into_iter()
                .map(ohl_clearance::implausible::real_jumper)
                .collect::<Result<_, _>>()
                .map_err(|e| format!("{}: {e}", other.name))?;
        if to_others {
            for s in &shapes {
                (out.lifted).add_called(&case.name, s, &|id| format!("{}:{id}", other.name));
            }
            for j in &jumpers {
                out.still.add(&format!("{}:{}", other.name, j.jumper), j);
            }
        }
        let mut w = wires_both_shapes(other, &shapes, &jumpers);
        for wire in &mut w {
            wire.section = format!("{}:{}", other.name, wire.section);
        }
        out.wires.extend(w);
    }
    Ok(out)
}

/// Checks one weather case: prints the report, appends CSV rows, marks
/// violations for the viewer, adds the results to the envelope. Rules not
/// applying to the case are skipped; wire rules with `case_pairs` run
/// later in [`cross_cases`]. Returns the case's wires. A jumper that can
/// rest in two shapes without wind is checked in both (2026-12-17,
/// [`ohl_clearance::wires_both_shapes`]), this line's and the other lines'.
#[allow(clippy::too_many_arguments)]
pub fn check(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    jumpers: &[JumperShape],
    p: &mut Prepared,
    csv: &mut String,
    extras: &mut ViewerExtras,
    env: &mut ohl_clearance::Envelope,
) -> Result<CaseWires, String> {
    // C3's question 24: each section's and jumper's wire as its route's
    // library set reads it ([`ohl_line::Line::reading_wires`]).
    let read = line.reading_wires();
    let line = &*read;
    let label = (p.again.as_ref()).map_or_else(|| case.name.clone(), |a| a.case(&case.name));
    // (As its points and its ground were checked ahead, if they were.)
    let (wires, others, pointed, mut grounded) = match p.ahead.position(&p.key(case)) {
        Some(at) => (at.wires, at.others, at.pointed, at.grounded),
        None => (
            checked_wires(p, line, shapes, jumpers),
            other_lines_in(p, library, case)?,
            None,
            None,
        ),
    };
    // The points and the ground as far as the rules look from these wires.
    p.read_for(line, &case.name, wires.own())?;
    let p = &*p;
    let rules = &p.rules;
    let again = |w: &Wire| p.again.as_ref().is_none_or(|a| a.takes(&w.section));
    let takes = |w: &Wire| p.takes(&w.section) && again(w);
    if rules.is_empty() {
        return Ok(CaseWires {
            case: case.name.clone(),
            label: case.name.clone(),
            wires,
            other: Vec::new(),
            still: Default::default(),
            lifted: Default::default(),
            not_checked: Default::default(),
        });
    }
    let mut lifted = ohl_line::solve::LiftedStrings::default();
    for s in shapes {
        if p.reads(&s.section) {
            lifted.add(&case.name, s);
        }
    }
    // The jumpers of two shapes that a rule applying here takes: said.
    let mut still = ohl_clearance::positions::StillShapes::default();
    let applying = || {
        rules
            .iter()
            .filter(|r| ohl_clearance::applies(r, &case.name))
    };
    if applying().any(|r| r.wires.takes("jumper:")) {
        for j in jumpers {
            if p.reads(&format!("jumper:{}", j.jumper)) {
                still.add(&j.jumper, j);
            }
        }
    }
    lifted.merge(&others.lifted);
    still.merge(&others.still);
    let other_wires = others.wires;
    // Point rules from the points in memory.
    let mut points =
        |classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)| p.feed_points(classes, visit);
    let surfaces: Vec<(String, &Terrain)> =
        p.surfaces.iter().map(|(n, t)| (n.clone(), t)).collect();
    let mut checks = ohl_clearance::case::check_case_ahead(
        rules,
        &case.name,
        wires.own(),
        CaseTargets {
            voltages: &p.voltages,
            other_voltages: &p.other_voltages,
            ground: p.ground.as_ref(),
            surfaces: &surfaces,
            point_classes: &p.point_classes,
            points: p.has_points.then_some(&mut points as _),
            other_wires: &other_wires,
            min_reach: 0.0,
        },
        pointed,
        grounded.as_mut(),
    )?;
    // Beside the wires not chosen, the rules between the wires of one line
    // alone.
    if wires.own.is_some()
        && let Some(between) = ohl_clearance::parameter_sets::between(rules)
    {
        let with_others = ohl_clearance::check_case(
            &between,
            &case.name,
            &wires.all,
            CaseTargets {
                voltages: &p.voltages,
                other_voltages: &p.other_voltages,
                ground: None,
                surfaces: &[],
                point_classes: &[],
                points: None,
                other_wires: &[],
                min_reach: 0.0,
            },
        )?;
        for c in with_others {
            if let Some(of) = checks.iter_mut().find(|x| x.rule == c.rule) {
                *of = c;
            }
        }
    }
    for c in &mut checks {
        let same = matches!(rules[c.rule].target, Target::SameLine { .. });
        if let Outcome::Pairs(pairs) = &mut c.outcome {
            pairs.retain(|r| match same {
                true => p.takes_pair(&c.wires[r.a], &c.wires[r.b]),
                false => takes(&c.wires[r.a]),
            });
        }
    }
    // Exit clause: the wires' ground once, seconds for a country.
    let not_checked = ohl_clearance::case::not_checked_with(
        rules,
        &checks,
        &takes,
        p.ground.as_ref(),
        &surfaces,
        p.gaps.as_ref(),
        grounded.as_ref(),
        &ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(1800)),
    )?;

    let mut rows = String::new();
    for c in &checks {
        let (ri, rule, wires) = (c.rule, &rules[c.rule], &c.wires);
        if c.outcome == Outcome::Skipped(Skipped::AcrossCases) {
            continue; // across cases, after all cases are solved
        }
        println!("{}", rule_header(rule, p));
        if c.no_wire() {
            // (Any wire's voltage: every span is one it excludes.)
            let any = rule.voltages.is_empty() && rule.wires == ohl_clearance::Wires::Both;
            let why = if any {
                format!("\"{}\": every span excluded", rule.name)
            } else {
                ohl_clearance::no_wire(&rule.name, rule.wires, &rule.voltages)
            };
            println!("  does not apply: {why}");
            continue;
        }
        match &c.outcome {
            Outcome::Skipped(why) => println!(
                "  {}",
                match (why, &rule.surface) {
                    (Skipped::NoGround, Some(n)) => format!(
                        "NOT CHECKED: no terrain surface \"{n}\": give a project (.ohl) that \
                         holds it"
                    ),
                    (Skipped::NoGround, None) =>
                        "NOT CHECKED: no ground: give --terrain, --lidar or --pointcloud".into(),
                    (Skipped::NoOtherLines, _) => format!("NOT CHECKED: {}", no_other_line(p)),
                    _ => "NOT CHECKED: no points of its classes".to_owned(),
                }
            ),
            Outcome::Wires(results) => {
                let results: Vec<(usize, &WireResult)> = results
                    .iter()
                    .enumerate()
                    .filter(|(w, _)| takes(&wires[*w]))
                    .collect();
                println!("  {}", lowest(results.iter().map(|r| r.1)));
                let mut bad: Vec<(usize, &WireResult)> = results
                    .iter()
                    .copied()
                    .filter(|(_, r)| r.violates())
                    .collect();
                bad.sort_by(|x, y| {
                    let key = |r: &WireResult| {
                        [r.vertical, r.radial]
                            .into_iter()
                            .flatten()
                            .map(|h| h.distance)
                            .fold(f64::INFINITY, f64::min)
                    };
                    key(x.1).total_cmp(&key(y.1))
                });
                println!("  wires below the required clearance: {}", bad.len());
                for (w, r) in bad.iter().take(20) {
                    println!("    {:<24} {}", wire_name(&wires[*w]), describe(r));
                }
                for (w, r) in &bad {
                    marker(
                        extras,
                        rule,
                        format!("{} ({label})", wire_name(&wires[*w])),
                        r,
                    );
                }
                for (w, r) in results {
                    csv_rows(&mut rows, rule, (&wires[w], line), (None, None), r);
                    env.add(ri, &label, &wire_name(&wires[w]), None, r);
                }
            }
            Outcome::Pairs(pairs) => {
                let (others, b_line) = match rule.target {
                    Target::OtherLines => (&other_wires, None),
                    _ => (wires, Some(line)),
                };
                report_pairs(
                    ri,
                    rule,
                    &label,
                    (wires, line),
                    (others, b_line),
                    pairs,
                    &mut rows,
                    extras,
                    env,
                );
            }
        }
    }
    push_rows(csv, &label, &rows);
    Ok(CaseWires {
        case: case.name.clone(),
        label,
        wires,
        other: other_wires,
        still,
        lifted,
        not_checked,
    })
}

/// Wire rules with `case_pairs`: the first wire in one case, the second in
/// another (e.g. an iced upper wire over a cold lower one); `line` the
/// line checked (its spans' structures in the CSV).
pub fn cross_cases(
    line: &Line,
    p: &Prepared,
    all: &[CaseWires],
    csv: &mut String,
    extras: &mut ViewerExtras,
    env: &mut ohl_clearance::Envelope,
) {
    let top =
        ohl_clearance::checks::top_of(all.iter().flat_map(|c| c.wires.all.iter().chain(&c.other)));
    let reach = p.rules.iter().map(|r| p.reach(r, top)).fold(0.0, f64::max);
    let again = |w: &Wire| p.again.as_ref().is_none_or(|a| a.takes(&w.section));
    for (ri, rule) in p.rules.iter().enumerate() {
        for [ca, cb] in &rule.case_pairs {
            let firsts: Vec<&CaseWires> = all
                .iter()
                .filter(|c| ohl_weather::name_matches(ca, &c.case))
                .collect();
            let seconds: Vec<&CaseWires> = all
                .iter()
                .filter(|c| ohl_weather::name_matches(cb, &c.case))
                .collect();
            if firsts.is_empty() || seconds.is_empty() {
                println!(
                    "rule \"{}\": case pair [{ca}, {cb}] skipped: not among the cases run",
                    rule.name
                );
                continue;
            }
            for a in &firsts {
                for b in &seconds {
                    let label = format!("{} × {}", a.label, b.label);
                    println!("{} — {label}", rule_header(rule, p));
                    let mut rows = String::new();
                    // This rule's parts of the wires (exclusion zones).
                    let a_wires = match &rule.target {
                        Target::SameLine { .. } => &a.wires.all,
                        _ => a.wires.own(),
                    };
                    let a_parts = ohl_clearance::checks::checked_parts(rule, a_wires);
                    match &rule.target {
                        Target::SameLine { include_same_phase } => {
                            let set = WireSet::new(
                                ohl_clearance::checks::checked_parts(rule, &b.wires.all),
                                reach,
                            );
                            let mut pairs = ohl_clearance::checks::wire_pairs(
                                rule,
                                &a_parts,
                                &set,
                                PairMode::SameLineOtherCase {
                                    include_same_phase: *include_same_phase,
                                },
                            );
                            pairs.retain(|r| p.takes_pair(&a_parts[r.a], &set.wires[r.b]));
                            report_pairs(
                                ri,
                                rule,
                                &label,
                                (&a_parts, line),
                                (&set.wires, Some(line)),
                                &pairs,
                                &mut rows,
                                extras,
                                env,
                            );
                        }
                        _ if b.other.is_empty() => {
                            println!("  {}", no_other_line(p))
                        }
                        _ => {
                            let set = WireSet::new(b.other.clone(), reach);
                            let mut pairs = ohl_clearance::checks::wire_pairs(
                                rule,
                                &a_parts,
                                &set,
                                PairMode::OtherLines,
                            );
                            pairs.retain(|r| again(&a_parts[r.a]));
                            report_pairs(
                                ri,
                                rule,
                                &label,
                                (&a_parts, line),
                                (&set.wires, None),
                                &pairs,
                                &mut rows,
                                extras,
                                env,
                            );
                        }
                    }
                    push_rows(csv, &label, &rows);
                }
            }
        }
    }
}

/// The rules of `p` now (those of calculation `calc`) in `cases` again under
/// each other set of the sections on routes of different parameters
/// ([`ohl_clearance::parameter_sets`]): the line solved under it, the results
/// of those sections taken beside the others', the case named with the set.
/// Then the rules between the wires with each wire under a set of its own
/// ([`check_each_under`]), those of the cases as drawn being `drawn`. None on
/// a line of one set. What did not solve goes to `not_solved`.
///
/// Expected cost: per such set one solve and one check of the line per case;
/// and one more check between the wires per case.
#[allow(clippy::too_many_arguments)]
pub fn check_again(
    line: &Line,
    library: &ohl_cables::Library,
    cases: &[WeatherCase],
    calc: ohl_clearance::calculation::Calc,
    p: &mut Prepared,
    drawn: &[CaseWires],
    csv: &mut String,
    extras: &mut ViewerExtras,
    env: &mut ohl_clearance::Envelope,
    not_solved: &mut Vec<String>,
) -> Result<Vec<CaseWires>, String> {
    let mut out = Vec::new();
    if p.rules.is_empty() {
        return Ok(out);
    }
    let Some(each) = EachUnder::of(line) else {
        return Ok(out);
    };
    // Per case its wires under every set.
    let mut lists: Vec<Vec<Vec<Wire>>> = (drawn.iter())
        .map(|c| vec![each.drawn(&c.wires.all)])
        .collect();
    for set in checked_again(p, line) {
        // Of the wires chosen none is checked again under it: the others,
        // beside them.
        let all_rules = p.rules.clone();
        if !p.takes_some(&set) {
            let Some(between) = ohl_clearance::parameter_sets::between(&all_rules) else {
                continue;
            };
            p.rules = between;
        }
        println!("note: {}", set.note());
        let under = line.with_parameters(&set.parameters);
        let l = ohl_clearance::calculation::line_for(&under, calc);
        let words = set.words.clone();
        p.again = Some(set.clone());
        let mut wires: Vec<CaseWires> = Vec::new();
        for case in cases {
            let (shapes, jumpers) = solve(p, &l, library, case, |e| {
                not_solved.push(format!("\"{}\" under {words}: {e}", case.name));
            });
            wires.push(check(
                &l, library, case, &shapes, &jumpers, p, csv, extras, env,
            )?);
        }
        cross_cases(&l, p, &wires, csv, extras, env);
        p.again = None;
        p.rules = all_rules;
        for (of, c) in lists.iter_mut().zip(&wires) {
            of.push(EachUnder::under(&set, &c.wires.all));
        }
        out.extend(wires);
    }
    if !out.is_empty() {
        let lists: Vec<(&str, Vec<Wire>)> = (drawn.iter().zip(lists))
            .map(|(c, of)| (c.case.as_str(), each.together(of)))
            .collect();
        check_each_under(line, p, &each, &lists, csv, extras, env)?;
    }
    Ok(out)
}

/// The other sets of the sections of `line` on routes of different
/// parameters with the wires checked under each, and with routes or
/// alignments chosen those they are compared with; the sets without one left
/// out.
pub(crate) fn checked_again(p: &Prepared, line: &Line) -> Vec<Again> {
    let mut sets = again(line);
    for set in &mut sets {
        set.sections.retain(|s| p.reads(s));
        set.jumpers.retain(|j| p.reads(&format!("jumper:{j}")));
    }
    sets.retain(|set| !(set.sections.is_empty() && set.jumpers.is_empty()));
    sets
}

/// The rules of `p` between the wires of `line`, each wire under a set of its
/// own ([`EachUnder`]): `cases` holds each case's name and its wires under
/// every set. The results are named as a case pair's: the first wire's case
/// with its set, the second's with its own; without one, as drawn.
fn check_each_under(
    line: &Line,
    p: &Prepared,
    each: &EachUnder,
    cases: &[(&str, Vec<Wire>)],
    csv: &mut String,
    extras: &mut ViewerExtras,
    env: &mut ohl_clearance::Envelope,
) -> Result<(), String> {
    let Some(rules) = ohl_clearance::parameter_sets::between(&p.rules) else {
        return Ok(());
    };
    println!(
        "note: {} Named as a case pair: the first wire in the first, the second in the second; \
         without a set, as drawn.",
        each.note()
    );
    if let Some(n) = each.left_out() {
        println!("note: {n}");
    }
    let label = |case: &str, under: Option<Under>| match under {
        Some(u) if !u.drawn => format!("{case}, {}", each.named(under)),
        _ => case.to_owned(),
    };
    let mut report =
        |ri: usize, cases: [&str; 2], a: &[Wire], b: &[Wire], mut pairs: Vec<PairResult>| {
            pairs.retain(|r| p.takes_pair(&a[r.a], &b[r.b]));
            for ((x, y), pairs) in ohl_clearance::parameter_sets::by_sets(a, b, pairs) {
                let label = format!("{} × {}", label(cases[0], x), label(cases[1], y));
                println!("{} — {label}", rule_header(&rules[ri], p));
                let mut rows = String::new();
                report_pairs(
                    ri,
                    &rules[ri],
                    &label,
                    (a, line),
                    (b, Some(line)),
                    &pairs,
                    &mut rows,
                    extras,
                    env,
                );
                push_rows(csv, &label, &rows);
            }
        };
    for (case, wires) in cases {
        let checks = ohl_clearance::check_case(
            &rules,
            case,
            wires,
            CaseTargets {
                voltages: &p.voltages,
                other_voltages: &p.other_voltages,
                ground: None,
                surfaces: &[],
                point_classes: &[],
                points: None,
                other_wires: &[],
                min_reach: 0.0,
            },
        )?;
        for c in checks {
            if let Outcome::Pairs(pairs) = c.outcome {
                report(c.rule, [case, case], &c.wires, &c.wires, pairs);
            }
        }
    }
    let of: Vec<(&str, &[Wire])> = cases.iter().map(|(n, w)| (*n, w.as_slice())).collect();
    for c in ohl_clearance::check_case_pairs(&rules, &of, &p.voltages) {
        let names = [cases[c.first].0, cases[c.second].0];
        report(c.rule, names, &c.wires, &c.others, c.pairs);
    }
    Ok(())
}

/// The sections and jumpers of `line` in `case`, each that does not solve
/// said to `failed`; as solved ahead for the rules of `p` now, if it was.
fn solve(
    p: &mut Prepared,
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    mut failed: impl FnMut(String),
) -> (Vec<SectionShape>, Vec<JumperShape>) {
    let ((shapes, sections), (jumpers, not)) = p.solved(line, library, case);
    for (id, e) in sections {
        failed(format!("section {id} not solved: {e}"));
    }
    for (id, e) in not {
        failed(format!("jumper {id} not solved: {e}"));
    }
    (shapes, jumpers)
}

/// The envelope over all cases: per rule the lowest clearances with the
/// governing case, and every wire (pair) below a required clearance in any case.
/// `own`: the wires of `line` checked (any case), whose spans'
/// structures the CSV gives by the envelope's wire names; another
/// line's wire: none.
pub fn envelope_report<'a>(
    p: &Prepared,
    env: &ohl_clearance::Envelope,
    csv: &mut String,
    line: &Line,
    own: impl IntoIterator<Item = &'a Wire>,
) {
    let named: std::collections::HashMap<String, String> = own
        .into_iter()
        .map(|w| (wire_name(w), structure_fields(Some(line), Some(w))))
        .collect();
    let structures = |name: Option<&str>| {
        name.and_then(|n| named.get(n))
            .map_or_else(|| ",".to_owned(), Clone::clone)
    };
    let (pairs, cases): (Vec<&String>, Vec<&String>) =
        env.cases().iter().partition(|c| c.contains(" × "));
    if cases.len() + pairs.len() < 2 {
        return;
    }
    let join = |v: &[&String]| v.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ");
    println!(
        "envelope over {} weather cases ({}){}:",
        cases.len(),
        join(&cases),
        if pairs.is_empty() {
            String::new()
        } else {
            format!(" and {} case pairs ({})", pairs.len(), join(&pairs))
        }
    );
    for (ri, rule) in p.rules.iter().enumerate() {
        let entries = env.entries(ri);
        if entries.is_empty() {
            continue;
        }
        let best =
            |f: fn(&ohl_clearance::EnvelopeEntry) -> Option<&(ohl_clearance::Hit, String)>| {
                entries
                    .iter()
                    .filter_map(|e| f(e).map(|x| (*e, x)))
                    .min_by(|x, y| x.1.0.distance.total_cmp(&y.1.0.distance))
            };
        let mut parts = Vec::new();
        if let Some((e, (h, c))) = best(|e| e.vertical.as_ref()) {
            parts.push(format!(
                "lowest vertical {:.2} m ({}, {c})",
                h.distance, e.a
            ));
        }
        if let Some((e, (h, c))) = best(|e| e.radial.as_ref()) {
            parts.push(format!("lowest radial {:.2} m ({}, {c})", h.distance, e.a));
        }
        println!("  rule \"{}\": {}", rule.name, parts.join("; "));
        let bad = env.violations(ri);
        println!(
            "    below the required clearance in some case: {}",
            bad.len()
        );
        for e in bad.iter().take(20) {
            let measure = |m: &Option<(ohl_clearance::Hit, String)>, what: &str| {
                m.as_ref()
                    .map(|(h, c)| format!("{what} {:.2} m ({c})", h.distance))
            };
            println!(
                "      {}{}: {} — in: {}",
                e.a,
                e.b.as_ref().map_or(String::new(), |b| format!(" – {b}")),
                [
                    measure(&e.vertical, "vertical"),
                    measure(&e.radial, "radial")
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", "),
                e.violated_in.iter().cloned().collect::<Vec<_>>().join(", ")
            );
        }
        for e in entries {
            let on = [structures(Some(&e.a)), structures(e.b.as_deref())];
            envelope_rows(csv, &rule.name, e, &on);
        }
    }
}

/// The CSV rows of an envelope's entry `e` under rule `rule`; `on`: the
/// structures of its two wires' spans, as cells.
pub(crate) fn envelope_rows(
    csv: &mut String,
    rule: &str,
    e: &ohl_clearance::EnvelopeEntry,
    on: &[String; 2],
) {
    for (measure, value, required) in [
        ("vertical", &e.vertical, e.required.vertical),
        ("radial", &e.radial, e.required.radial),
    ] {
        let Some((h, c)) = value else { continue };
        let [distance, required, _] = written::cells(h.distance, required);
        let _ = writeln!(
            csv,
            "envelope,{},{measure},{},,{},{},,{},{distance},{required},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{}",
            csv_field(rule),
            csv_field(&e.a),
            on[0],
            csv_field(e.b.as_deref().unwrap_or("")),
            on[1],
            e.violated_in.len(),
            h.wire[0],
            h.wire[1],
            h.wire[2],
            h.target[0],
            h.target[1],
            h.target[2],
            h.class.map_or(String::new(), |c| c.to_string()),
            csv_field(c)
        );
    }
}

/// What `ohl report wires` takes from the check: the findings with their
/// cross-sections, the rules' lowest in words, the cases.
pub struct ForReport {
    /// Below a rule, per rule, measure and wire (pair), worst first.
    pub findings: Vec<ohl_reports::wire_clearances::Finding>,
    /// Per rule its lowest clearances in words.
    pub rules: Vec<(String, String)>,
    /// The cases (and case pairs) checked, in words.
    pub cases: String,
    /// What the report says of the check (jumpers of two shapes without
    /// wind).
    pub notes: Vec<String>,
    /// What was not checked.
    pub not_checked: NotChecked,
    /// How long making the cross-sections took.
    pub cutting: std::time::Duration,
}

/// (section, span) of a wire named by [`wire_name`] (`jumper:<id>`, or
/// `<section> span <k>` with `k` from 0; a jumper's other shape said).
fn named_wire(name: &str) -> (String, usize) {
    match name.rsplit_once(" span ") {
        Some((s, k)) if !name.starts_with("jumper:") => {
            (s.to_owned(), k.parse().unwrap_or_default())
        }
        _ => (name.to_owned(), 0),
    }
}

/// The check's envelope `env` (the rules of `p` now, over the cases `all`)
/// as the wire clearance report's findings (O34 part 3): each entry below
/// its rule, per measure, worst first — its values as they are — and a
/// cross-section at the worst [`ohl_clearance::zone_cut::MAX_CUTS`] from
/// the cases' wires kept ([`ohl_clearance::wire_cut`]), with the ground.
///
/// Expected cost: the entries once; per cross-section its two wires and
/// the wires meeting its plane (each case's wires indexed once).
pub fn for_report(
    line: &Line,
    p: &Prepared,
    env: &ohl_clearance::Envelope,
    all: &[CaseWires],
) -> ForReport {
    use ohl_clearance::wire_cut::{WireIndex, add_ground, cut};
    // With the rule's index: names need not be unique.
    let mut findings: Vec<(
        ohl_reports::wire_clearances::Finding,
        Option<ohl_clearance::Hit>,
        usize,
    )> = Vec::new();
    let mut rules = Vec::new();
    for (ri, rule) in p.rules.iter().enumerate() {
        let entries = env.entries(ri);
        if !entries.is_empty() {
            let low = |f: fn(&ohl_clearance::EnvelopeEntry) -> Option<f64>| {
                entries
                    .iter()
                    .filter_map(|e| f(e))
                    .fold(f64::INFINITY, f64::min)
            };
            let words: Vec<String> = [
                (
                    "vertical",
                    low(|e| e.vertical.as_ref().map(|x| x.0.distance)),
                ),
                ("radial", low(|e| e.radial.as_ref().map(|x| x.0.distance))),
            ]
            .into_iter()
            .filter(|(_, d)| d.is_finite())
            .map(|(m, d)| format!("{m} {d:.2} m"))
            .collect();
            rules.push((rule.name.clone(), format!("lowest: {}", words.join(", "))));
        }
        for e in env.violations(ri) {
            for (measure, slot, required) in [
                ("vertical", &e.vertical, e.required.vertical),
                ("radial", &e.radial, e.required.radial),
            ] {
                let (Some((h, case)), Some(req)) = (slot, required) else {
                    continue;
                };
                if h.distance >= req {
                    continue;
                }
                findings.push((
                    ohl_reports::wire_clearances::Finding {
                        rule: rule.name.clone(),
                        measure: measure.to_owned(),
                        wire: named_wire(&e.a),
                        other: e.b.as_deref().map(named_wire),
                        case: case.clone(),
                        distance: h.distance,
                        required: req,
                        at: h.drawn(measure == "vertical").0,
                        target: h.target,
                        class: h.class,
                        count: None,
                        band: (measure == "vertical").then_some(e.required.band).flatten(),
                        positions: e.violated_in.len(),
                        cut: None,
                    },
                    Some(*h),
                    ri,
                ));
            }
        }
    }
    findings
        .sort_by(|a, b| (a.0.distance - a.0.required).total_cmp(&(b.0.distance - b.0.required)));
    let started = std::time::Instant::now();
    let mut index: std::collections::HashMap<usize, WireIndex<'_>> = Default::default();
    for (f, hit, ri) in findings.iter_mut().take(ohl_clearance::zone_cut::MAX_CUTS) {
        let Some(h) = hit else { continue };
        // The case of each wire (a case pair: the first's, the second's).
        let (ca, cb) = f
            .case
            .split_once(" × ")
            .unwrap_or((f.case.as_str(), f.case.as_str()));
        let (Some(ka), Some(kb)) = (
            all.iter().position(|c| c.label == ca),
            all.iter().position(|c| c.label == cb),
        ) else {
            continue;
        };
        let name = |w: &Wire| named_wire(&wire_name(w));
        let Some(a) = all[ka].wires.all.iter().find(|w| name(w) == f.wire) else {
            continue;
        };
        let b = f.other.as_ref().and_then(|o| {
            (all[kb].wires.all)
                .iter()
                .chain(&all[kb].other)
                .find(|w| &name(w) == o)
        });
        let rule = p.rules.get(*ri);
        let zone_width = (f.measure == "vertical")
            .then(|| f.band.unwrap_or(rule.map_or(0.0, |r| r.vertical_band)));
        let mut c = cut(a, b, h.wire, h.target, f.required, zone_width);
        index
            .entry(ka)
            .or_insert_with(|| WireIndex::new(&all[ka].wires.all).of_line(line))
            .add_wires(&mut c);
        if let Some(g) = p.whole_ground() {
            add_ground(&mut c, g);
        }
        f.cut = Some(c);
    }
    let cases: Vec<&String> = env.cases().iter().collect();
    ForReport {
        findings: findings.into_iter().map(|(f, _, _)| f).collect(),
        rules,
        notes: still_shape_notes(all),
        not_checked: not_checked(p, all.iter()),
        cases: format!(
            "{} weather case{} and case pair{} ({})",
            cases.len(),
            if cases.len() == 1 { "" } else { "s" },
            if cases.len() == 1 { "" } else { "s" },
            cases
                .iter()
                .map(|c| c.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        cutting: started.elapsed(),
    }
}

/// `ohl line`'s wire clearance check of `cases` for the report: each case
/// solved (its jumpers too), checked by the rules of `p` grouped by their
/// calculation, then the case pairs — as `ohl line` runs it (its lines
/// printed) — and the envelope as [`for_report`] takes it.
pub fn check_cases(
    line: &Line,
    library: &ohl_cables::Library,
    cases: &[WeatherCase],
    p: &mut Prepared,
) -> Result<ForReport, String> {
    let all_rules = p.rules().to_vec();
    let mut out = ForReport {
        findings: Vec::new(),
        rules: Vec::new(),
        cases: String::new(),
        notes: Vec::new(),
        not_checked: NotChecked::default(),
        cutting: std::time::Duration::ZERO,
    };
    // Each calculation's rules on its own wires, with its own envelope
    // (its rules' indices).
    p.look_beside(line, cases);
    crate::rule_stretches::check_ahead(p, line, library, cases)?;
    for calc in ohl_clearance::calculation::of_rules(&all_rules) {
        p.turn_to(&all_rules, calc);
        let l = ohl_clearance::calculation::line_for(line, calc);
        let mut case_wires: Vec<CaseWires> = Vec::new();
        let mut env = ohl_clearance::Envelope::default();
        let mut extras = ViewerExtras::default();
        let mut csv = String::new();
        for case in cases {
            let (shapes, jumpers) = solve(p, &l, library, case, |e| {
                out.not_checked.other(format!("\"{}\": {e}", case.name));
            });
            case_wires.push(check(
                &l,
                library,
                case,
                &shapes,
                &jumpers,
                p,
                &mut csv,
                &mut extras,
                &mut env,
            )?);
        }
        cross_cases(&l, p, &case_wires, &mut csv, &mut extras, &mut env);
        let mut not_solved = Vec::new();
        let again = check_again(
            line,
            library,
            cases,
            calc,
            p,
            &case_wires,
            &mut csv,
            &mut extras,
            &mut env,
            &mut not_solved,
        )?;
        case_wires.extend(again);
        for text in not_solved {
            out.not_checked.other(text);
        }
        let part = for_report(line, p, &env, &case_wires);
        out.findings.extend(part.findings);
        out.rules.extend(part.rules);
        out.cases = part.cases;
        for n in part.notes {
            if !out.notes.contains(&n) {
                out.notes.push(n);
            }
        }
        out.not_checked.merge(part.not_checked);
        out.cutting += part.cutting;
    }
    p.set_rules(all_rules);
    out.notes.extend(again(line).iter().map(Again::note));
    if let Some(each) = EachUnder::of(line)
        && ohl_clearance::parameter_sets::between(p.rules()).is_some()
    {
        out.notes.push(each.note());
        out.notes.extend(each.left_out());
    }
    out.findings
        .sort_by(|a, b| (a.distance - a.required).total_cmp(&(b.distance - b.required)));
    for f in out
        .findings
        .iter_mut()
        .skip(ohl_clearance::zone_cut::MAX_CUTS)
    {
        f.cut = None;
    }
    Ok(out)
}
