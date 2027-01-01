// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Loading a model for the views: the line (from a line file or a project),
//! its structure types and libraries, the weather cases solved, the ground
//! surface and LiDAR points. Runs on a background thread
//! ([`load`]), reporting progress.

use std::path::{Path, PathBuf};
use std::time::Instant;

use ohl_core::files::{dir_of, files_with_extension, shipped_library};
use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_terrain::Terrain;
use ohl_weather::{WeatherCase, WeatherCases};

/// Where the model comes from.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    /// Line file (`.ohl.json`) or project (`.ohl`).
    pub file: PathBuf,
    /// Wire library (file or directory); default: `*.ohlw` next to the
    /// file, else `libraries/cables`.
    pub library: Option<PathBuf>,
    /// Pylon files; default: `Structures/` next to the file.
    pub structures: Option<PathBuf>,
    /// Insulator library.
    pub insulators: Option<PathBuf>,
    /// Weather case file (`.ohlwc`); default: one case at 15 °C.
    pub weather: Option<PathBuf>,
    /// Survey points for the ground (CSV/XYZ).
    pub terrain: Option<PathBuf>,
    /// Point cloud: a project file (`FILE.ohl` or `FILE.ohl#name`) or a
    /// COPC file (`FILE.copc.laz`);
    /// default: the project's own, if it has one.
    pub pointcloud: Option<String>,
    /// Which of the project's own point clouds is read, by name, where it
    /// has several (this user's choice, [`crate::cloud_choice`]).
    pub cloud: Option<String>,
    /// Most LiDAR points shown (the ground surface uses all ground points).
    pub point_budget: usize,
    /// Half width of the corridor around the spans for LiDAR, m.
    pub corridor: f64,
    /// User editing the project (default: the login name).
    pub user: Option<String>,
    /// The copy of a project joined from a server: opened and read again
    /// without writing into its libraries alone (nothing beside it
    /// copied in, no older form kept converted) — an entry the server does
    /// not have would put the copy out of step with it.
    pub joined: bool,
    /// Clearance rules (`.ohlr`).
    pub rules: Option<PathBuf>,
    /// Load cases (`.ohllc`) for the structure loads; default: the
    /// project's own, else the first `.ohllc` next to the file.
    pub load_cases: Option<PathBuf>,
    /// What this user showed of the file last time ([`ViewPrefs`]).
    pub view: Option<ViewPrefs>,
    /// The ground is the one of `view`, though a survey file is given:
    /// another was chosen since (its coded points are read all the same).
    pub ground_of_view: bool,
    /// Class scheme (`.ohlc`: names, roles, colours) used instead of the
    /// point cloud's own (this user's choice).
    pub class_scheme: Option<PathBuf>,
    /// Parts library folder (`.ohlparts`, roadmap O31); default: the
    /// project's own (its working copies), else the files next to the
    /// file.
    pub parts: Option<PathBuf>,
    /// Opened in the window: a large project without a choice of routes
    /// yet opens on a few ([`crate::first_routes`]), not on all.
    pub first_routes: bool,
    /// Opened in the window: the ground of a point cloud of more points
    /// than this is made after the opening, in the background
    /// ([`Model::ground_wait`]); none: at the opening.
    pub ground_later: Option<u64>,
    /// Opened in the window: of a project's point cloud of more points
    /// than this none is read at the opening; the 3D view reads its nodes
    /// by the camera's place and distance ([`crate::octree`]), the profile,
    /// the cuts and the checks read theirs by place. None: a sample of
    /// the whole cloud is read into [`Model::points`], as before.
    pub streamed_above: Option<u64>,
}

/// The ground from the LiDAR points that is not there yet
/// ([`Model::ground_wait`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroundWait {
    /// Being made in the background since the opening, since other routes
    /// are worked on, or since the points it is made of changed
    /// ([`crate::lidar_edit::frame`]).
    Making,
    /// It could not be made: why.
    Failed(String),
}

impl GroundWait {
    /// What is said where the ground is needed.
    pub fn words(&self) -> String {
        match self {
            GroundWait::Making => "the ground is still being made from the LiDAR points".into(),
            GroundWait::Failed(e) => {
                format!("the ground could not be made from the LiDAR points: {e}")
            }
        }
    }
}

/// What one user shows of a project — the ground surface used and the
/// others shown, the LiDAR classes hidden and the share of points shown.
/// Remembered on this computer, per project file; never written to the
/// project nor sent to a server: everyone decides for themselves.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ViewPrefs {
    /// Terrain surfaces: the ground, others shown.
    #[serde(default)]
    pub surfaces: crate::surfaces::SurfaceSettings,
    /// Share of the point cloud shown near the camera, %.
    #[serde(default)]
    pub lidar_percent: Option<f64>,
    /// LiDAR classes hidden.
    #[serde(default)]
    pub hidden_classes: std::collections::BTreeSet<u8>,
    /// Class scheme file used instead of the point cloud's own.
    #[serde(default)]
    pub class_scheme: Option<PathBuf>,
    /// Which of the project's point clouds is read, where it has several
    /// ([`crate::cloud_choice`]); none: not chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<String>,
    /// What is written next to the wires in each view.
    #[serde(default)]
    pub section_display: crate::annotations::SectionDisplay,
    // (`wind`, the side the wind of the cases shown came from until
    // 2026-11-16: read and ignored — a case is drawn as it is given.)
    /// How the display weather cases apply to the sections.
    #[serde(default)]
    pub cases_shown: CasesShown,
    /// Backgrounds hidden (`image:<layer>`, `drawing:<name>`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub hidden_backgrounds: std::collections::BTreeSet<String>,
    /// The project line this user works on (Versions › Working on…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// The project lines shown next to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown_lines: Vec<String>,
    /// The profile view's heights against its stations (View › Profile
    /// aspect ratio): drawn this many times larger; none: fitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_ratio: Option<f64>,
    /// The route worked on as an older build kept it (View › Work on
    /// route, one route); read into `work_routes`, no longer written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_route: Option<String>,
    /// The routes worked on (Versions › Working on…, O17 phase W); empty: all
    /// (chosen by hand when `every_route` says so, else no choice yet).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub work_routes: Vec<String>,
    /// Every route worked on chosen by hand (2026-12-16): told apart from
    /// no choice yet, where a large project opens on one route or the
    /// user's working set ([`crate::first_routes`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub every_route: bool,
    /// The routes ticked on each branch (Versions › Working on…), by
    /// branch ([`crate::branch_ticks`]). The branch worked on is in it too;
    /// without it `work_routes` are read, as an older build kept them.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub branch_ticks: std::collections::BTreeMap<String, crate::branch_ticks::Ticks>,
    /// The user's working set in the project when these were kept: another
    /// one at the next opening was set elsewhere and goes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_set_seen: Option<crate::branch_ticks::SeenSet>,
    /// The routes not worked on hidden in the views (else drawn faded).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_other_routes: bool,
    /// The colours of the vegetation layers: grow-in points, danger trees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vegetation_colors: Option<[[u8; 3]; 2]>,
    /// The lines on the ground beside the line (View menu).
    #[serde(
        default,
        skip_serializing_if = "crate::ground_lines::Settings::is_default"
    )]
    pub ground_lines: crate::ground_lines::Settings,
}

/// The [`ViewPrefs`] of every project opened, by file (remembered).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ViewPrefsStore(pub std::collections::BTreeMap<String, ViewPrefs>);

impl ViewPrefsStore {
    fn key(file: &Path) -> String {
        std::fs::canonicalize(file)
            .unwrap_or_else(|_| file.to_path_buf())
            .display()
            .to_string()
    }

    /// Those of `file`.
    pub fn get(&self, file: &Path) -> Option<ViewPrefs> {
        self.0.get(&Self::key(file)).cloned()
    }

    /// Keeps those of `file`.
    pub fn set(&mut self, file: &Path, prefs: ViewPrefs) {
        if !file.as_os_str().is_empty() {
            self.0.insert(Self::key(file), prefs);
        }
    }

    /// Saved as JSON.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        if let Ok(t) = serde_json::to_string(&self.0) {
            storage.set_string("view-prefs", t);
        }
    }

    /// As saved.
    pub fn load(storage: &dyn eframe::Storage) -> Self {
        Self(
            storage
                .get_string("view-prefs")
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default(),
        )
    }
}

/// A section not solved in a weather case, drawn in its place (dashed
/// red): [`Model::unsolved_drawn`].
#[derive(Debug, Clone, PartialEq)]
pub struct UnsolvedDrawn {
    /// Each span's points (a span without both wire points: empty).
    pub spans: Vec<Vec<[f64; 3]>>,
    /// Where the shape comes from, in words.
    pub from: String,
    /// Why it did not solve.
    pub reason: String,
}

/// Weather cases solved in the background at once at most ([`Model::want`]).
const SOLVING_AT_ONCE: usize = 4;

/// How long after the last edit the few weather cases shown just before
/// are worked out in the background ([`Model::catch_up`]).
pub const SETTLE: std::time::Duration = std::time::Duration::from_secs(2);

/// How many of the weather cases shown last (not those shown now) an
/// edit's catch-up solves again in the background ([`Model::catch_up`]):
/// a fixed number, whatever the number of cases (decided 2026-11-29).
pub const RECENT_CATCH_UP: usize = 4;

/// One solved weather case.
///
/// **Whole or on a part** (2026-12-16): with routes ticked in View ›
/// Working on the display solves their sections only
/// ([`crate::worked_part`]). Such a solution is not [`Solved::ready`]
/// ([`Solved::covers`] says what it holds): whoever needs the whole line
/// solves it first ([`Model::ensure_solved`], [`Model::want_whole`]).
#[derive(Debug, Clone)]
pub struct Solved {
    /// The case.
    pub case: WeatherCase,
    /// Solved sections (failed ones left out): of the whole line when
    /// [`Solved::ready`], else those [`Solved::covers`] holds only.
    pub shapes: Vec<SectionShape>,
    /// Solved jumpers (as [`Solved::shapes`]).
    pub jumpers: Vec<JumperShape>,
    /// Sections or jumpers that failed, with why.
    pub failed: Vec<String>,
    /// Sections not solved in this case: (id, why).
    pub unsolved: Vec<(String, String)>,
    /// The shape of each section of [`Solved::unsolved`] from before it
    /// stopped solving (a previous solve of this case), when there was
    /// one: drawn dashed red in its place ([`Model::unsolved_drawn`]).
    pub last_solved: std::collections::BTreeMap<String, SectionShape>,
    /// Subconductors joined up at the clamps (yokes), for drawing.
    pub bundles: ohl_line::bundles::BundleLines,
    /// The solution kept for re-solving only what an edit touches
    /// (shared: a background solve starts from it without a copy).
    pub live: std::sync::Arc<ohl_line::incremental::SolvedLine>,
    /// The **whole line** solved (else not yet, or only on the part
    /// [`Solved::covers`]: solved when a check, a table, a report or an
    /// export needs it, [`Model::ensure_solved`], [`Model::want_whole`]).
    pub ready: bool,
    /// The part of the line it is solved on, for the routes worked on
    /// ([`Model::want`]): only its exact sections and jumpers are in
    /// `shapes`, `jumpers`, `failed` and `unsolved`. None: the whole line
    /// (`ready`), or nothing yet.
    pub covers: Option<std::sync::Arc<crate::worked_part::WorkedPart>>,
    /// On a large line solved for what the views show
    /// ([`crate::view_solves`]): the sections they showed, each solved with
    /// the jumpers at it ([`Solved::covers`] holds more: what is solved
    /// together with them). Empty: not solved so.
    pub asked: std::sync::Arc<std::collections::BTreeSet<String>>,
    /// Counted up ([`next_serial`]) whenever it is made or solved again:
    /// another serial, another solution (the Tables page's rows,
    /// [`crate::tables::TablePage::cached_rows`]).
    pub serial: u64,
}

/// The wind of the weather cases drawn (View › Display weather cases;
/// decided 2026-12-15: "the wind has an angle value and only this case
/// should be displayed. if i want both at once i would select both wind
/// cases with opposit angles at the same time."): every case with wind
/// **as it is given** and only so — a case without a direction from the
/// right (90°), a case with its own direction (`wind_direction` in its
/// file, across the line or at an angle) from that direction. Both sides
/// are drawn by showing two cases with opposite directions, each once.
/// From 2026-11-16 to 2026-12-15 each case was drawn with its mirror
/// about the line too (solved twice); the checks keep taking both sides
/// on their own ([`has_mirror`], [`mirror_case`]: the lines on the
/// ground, the clearance positions). Until 2026-11-16 a display choice
/// chose "as each case", "from the left" or "both" (kept in this user's
/// view; read and ignored since).
///
/// `case` as it is drawn: [`side_shown`] from the right (a case without
/// a direction from the right, 90°; one with its own direction as
/// given).
pub fn as_shown(case: WeatherCase) -> WeatherCase {
    side_shown(case, ohl_weather::WindSide::Right)
}

/// Whether `case` has another side (the checks' envelope): it has wind, and its mirror
/// about the line is another wind (not from ahead, 0°, or from behind,
/// 180°, which mirror to themselves).
pub fn has_mirror(case: &WeatherCase) -> bool {
    case.wind_pressure.si() > 0.0 && case.oblique().is_none_or(|d| !d.along())
}

/// `case` mirrored about the line ([`side_shown`] from its other side): a
/// case without a direction, or with its own across the line, from the
/// other side; one at an angle θ from 360° − θ.
pub fn mirror_case(case: &WeatherCase) -> WeatherCase {
    side_shown(case.clone(), shown_side(case).opposite())
}

/// The side `case` is shown from, in the terms of [`side_shown`]: right
/// as it is (a case without a direction: from the right; with its own
/// direction: that direction), left mirrored.
pub fn shown_side(case: &WeatherCase) -> ohl_weather::WindSide {
    match case.own_side() {
        Some(own) if case.wind_from == own => ohl_weather::WindSide::Right,
        Some(_) => ohl_weather::WindSide::Left,
        None => case.wind_from,
    }
}

/// How the display weather cases apply to the sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CasesShown {
    /// The cases chosen for the line, for every section (the Sections
    /// table's display cases are kept, not used).
    #[default]
    AllSections,
    /// Each section's display cases from the Sections table (the line's
    /// cases for sections without).
    PerSection,
}

/// `case` shown from `side` ([`as_shown`], [`mirror_case`]): right as it
/// is, left mirrored about the line, the side it is in read by
/// [`shown_side`]. A case without a direction: its wind's side that one,
/// as before. A case with a wind at an angle mirrored (θ → 360° − θ) when
/// the side changes — the side marks it: from the right, the case as in
/// its file (whose side the program strips), from the left, mirrored. A
/// case with its own direction across the line (90°, 270°): its direction
/// kept as in its file, the side it is solved from (`wind_from`, the
/// across rule's) its own as it is, the other one mirrored.
pub fn side_shown(mut case: WeatherCase, side: ohl_weather::WindSide) -> WeatherCase {
    if shown_side(&case) != side {
        match case.wind_direction {
            Some(d) if d.across_side().is_some() => case.wind_from = case.wind_from.opposite(),
            Some(d) => {
                case.wind_direction = Some(d.mirrored());
                case.wind_from = side;
            }
            None => case.wind_from = side,
        }
    }
    case
}

/// The wind of `case` in words, named as the old cases (decided
/// 2026-11-15): `from the right (90°)`, `from the left (270°)` across the
/// line, `from 45°` at an angle; empty without wind.
pub fn wind_words(case: &WeatherCase) -> String {
    if case.wind_pressure.si() <= 0.0 {
        return String::new();
    }
    match case.oblique() {
        Some(d) => d.words(),
        None => match case.wind_from {
            ohl_weather::WindSide::Right => "from the right (90°)".into(),
            ohl_weather::WindSide::Left => "from the left (270°)".into(),
        },
    }
}

/// A case's name with its wind as shown: `high wind — from the right
/// (90°)`; the name alone without wind.
pub fn shown_name(case: &WeatherCase) -> String {
    match wind_words(case) {
        w if w.is_empty() => case.name.clone(),
        // A name that already says its wind (e.g. a case imported as
        // "storm — from the left (270°)") is not said twice.
        w if case.name.ends_with(&w) => case.name.clone(),
        w => format!("{} — {w}", case.name),
    }
}

/// A solution on a part of the line, to start another from
/// ([`Solved::start`]): what it solved, and the part.
pub type PartStart = (
    std::sync::Arc<ohl_line::incremental::SolvedLine>,
    std::sync::Arc<crate::worked_part::WorkedPart>,
);

/// A weather case being solved in the background ([`Model::want`]).
#[derive(Debug)]
pub struct Solving {
    /// The case.
    pub case: usize,
    /// The line's version it started from (dropped when the line changed
    /// since).
    pub version: u64,
    /// The whole line, not only the routes worked on.
    pub whole: bool,
    /// The sections the views show ([`crate::view_solves`]), of the routes
    /// worked on.
    pub view: bool,
    /// The answer.
    pub rx: std::sync::mpsc::Receiver<Solved>,
}

impl Solved {
    /// Solves `line` in `case` as it is drawn ([`as_shown`]): what the
    /// views draw and a check of the case shown takes.
    pub fn as_shown(line: &Line, library: &ohl_cables::Library, case: WeatherCase) -> Self {
        Self::new(line, library, as_shown(case))
    }

    /// Whether the **whole line** is solved as it is drawn
    /// ([`as_shown`]): what a check may take instead of solving it itself.
    pub fn solved_as_shown(&self) -> bool {
        self.ready && self.side_as_shown()
    }

    /// Whether its wind is from the side the case is drawn with.
    fn side_as_shown(&self) -> bool {
        self.case.wind_pressure.si() <= 0.0
            || shown_side(&self.case) == ohl_weather::WindSide::Right
    }

    /// Whether the display needs no solve for `part` (the routes worked
    /// on; none: the whole line): solved whole, or on a part holding its
    /// sections and jumpers.
    pub fn drawn_for(&self, part: Option<&crate::worked_part::WorkedPart>) -> bool {
        self.side_as_shown()
            && (self.ready
                || self
                    .covers
                    .as_ref()
                    .zip(part)
                    .is_some_and(|(c, p)| std::ptr::eq(&**c, p) || p.within(c)))
    }

    /// On `part` made again for a line changed in nothing a solve reads:
    /// the same sections and jumpers, this solution theirs.
    pub fn adopt(&mut self, part: &std::sync::Arc<crate::worked_part::WorkedPart>) {
        if let Some(c) = &mut self.covers
            && c.sections == part.sections
            && c.jumpers == part.jumpers
        {
            *c = part.clone();
        }
    }

    /// Whether it is solved at all: the whole line, or a part of it.
    pub fn answered(&self) -> bool {
        self.ready || self.covers.is_some()
    }

    /// Whether section or jumper `id` has an answer in this solution
    /// (solved or failed): the whole line solved, or it on the part.
    pub fn holds(&self, id: &str) -> bool {
        self.ready
            || self
                .covers
                .as_ref()
                .is_some_and(|c| c.sections.contains(id) || c.jumpers.contains(id))
    }

    /// Solves `line` in `case`.
    pub fn new(line: &Line, library: &ohl_cables::Library, case: WeatherCase) -> Self {
        let live = ohl_line::incremental::SolvedLine::solve(line, library, &case);
        Self::from_live(line, library, case, live)
    }

    /// What did not solve in it ([`Solved::failed`]): the section's or
    /// jumper's id, and why.
    pub fn not_solved(&self) -> Vec<(String, String)> {
        let apart = |f: &String| match f.split_once(": ") {
            Some((id, why)) => (id.to_owned(), why.to_owned()),
            None => (f.clone(), String::new()),
        };
        self.failed.iter().map(apart).collect()
    }

    /// [`Solved::new`], the solve taken from the memo of whole solves when
    /// solved so before (the checks running their cases again; the same
    /// solution bit for bit; never the model's cases updated edit by edit).
    pub fn new_memo(line: &Line, library: &ohl_cables::Library, case: WeatherCase) -> Self {
        let live = ohl_line::incremental::SolvedLine::solve_memo(line, library, &case);
        Self::from_live(line, library, case, live)
    }

    /// A new solution of the same case replacing `old`: the sections not
    /// solved in this one that `old` had a shape for (solved, or kept from
    /// before) keep that shape ([`Solved::last_solved`]).
    pub fn inherit(&mut self, old: &Solved) {
        for (id, _) in &self.unsolved {
            if self.last_solved.contains_key(id) {
                continue;
            }
            let shape = old
                .shapes
                .iter()
                .find(|s| &s.section == id)
                .or_else(|| old.last_solved.get(id));
            if let Some(shape) = shape {
                self.last_solved.insert(id.clone(), shape.clone());
            }
        }
    }

    /// `case`, not solved yet (nothing drawn, nothing failed).
    pub fn pending(case: WeatherCase) -> Self {
        Self {
            live: std::sync::Arc::new(ohl_line::incremental::SolvedLine::empty(&case)),
            case,
            shapes: Vec::new(),
            jumpers: Vec::new(),
            failed: Vec::new(),
            unsolved: Vec::new(),
            last_solved: Default::default(),
            bundles: Default::default(),
            ready: false,
            covers: None,
            asked: Default::default(),
            serial: next_serial(),
        }
    }

    /// Solves `line` in `case` as it is drawn, on the part `part` of it
    /// only (none: whole, [`Solved::as_shown`]), from `start` when given:
    /// a solution of the same line in the same case with the part it was
    /// solved on (its sections kept, the others solved).
    ///
    /// Expected cost: one section solve per section of the part (not yet
    /// in `start`).
    pub fn on_part(
        line: &Line,
        library: &ohl_cables::Library,
        case: WeatherCase,
        part: Option<std::sync::Arc<crate::worked_part::WorkedPart>>,
        start: Option<PartStart>,
    ) -> Self {
        let mut s = Self::pending(as_shown(case));
        if let Some((live, covers)) = start
            && *live.case() == s.case
        {
            s.live = live;
            s.covers = Some(covers);
        }
        s.take_up(line, library, &[], part);
        s
    }

    /// What a solve of more of the line starts from ([`Solved::on_part`]):
    /// this solution, when it is one on a part.
    pub fn start(&self) -> Option<PartStart> {
        self.covers.clone().map(|c| (self.live.clone(), c))
    }

    /// The shapes, failures and bundles of a solution of the whole line.
    pub fn from_live(
        line: &Line,
        library: &ohl_cables::Library,
        case: WeatherCase,
        live: ohl_line::incremental::SolvedLine,
    ) -> Self {
        let mut s = Self {
            case,
            shapes: Vec::new(),
            jumpers: Vec::new(),
            failed: Vec::new(),
            unsolved: Vec::new(),
            last_solved: Default::default(),
            bundles: Default::default(),
            live: std::sync::Arc::new(live),
            ready: true,
            covers: None,
            asked: Default::default(),
            serial: 0,
        };
        s.refresh(line, library);
        s
    }

    /// The solutions taken from the case's solved line (the line's lookups
    /// open: the bundles look up each jumper's section, O42).
    ///
    /// A section that lost some of its wire in the solve counts as not solved
    /// ([`ohl_loads::implausible`], 2026-12-29), with the jumpers on it: it is
    /// drawn dashed red, has no values, and every check that takes the views'
    /// solution leaves it out and says so. So does a jumper hanging absurdly
    /// deep (its length typed in millimetres): not drawn, named with why.
    fn refresh(&mut self, line: &Line, library: &ohl_cables::Library) {
        ohl_line::lookups::indexed(line, None, || self.refresh_indexed(line, library));
    }

    fn refresh_indexed(&mut self, line: &Line, library: &ohl_cables::Library) {
        self.serial = next_serial();
        // On a part: its exact sections and jumpers only (the others of
        // the part were solved without all they read).
        let covers = self.covers.clone();
        let section = |id: &str| covers.as_ref().is_none_or(|c| c.sections.contains(id));
        let jumper = |id: &str| covers.as_ref().is_none_or(|c| c.jumpers.contains(id));
        // The shapes as they were: kept for the sections that stop solving.
        let mut before = std::mem::take(&mut self.last_solved);
        for shape in std::mem::take(&mut self.shapes) {
            before.insert(shape.section.clone(), shape);
        }
        self.shapes = self.live.shapes(line);
        self.shapes.retain(|s| section(&s.section));
        let mut lost: std::collections::BTreeMap<String, String> = Default::default();
        self.shapes.retain(|s| {
            let why = line
                .section_by_id(&s.section)
                .and_then(|of| ohl_loads::implausible::section(line, of, library, &self.case, s));
            let real = why.is_none();
            lost.extend(why.map(|why| (s.section.clone(), why)));
            real
        });
        let mut results = self.live.results(line);
        results.retain(|(id, _)| section(id));
        self.unsolved = results
            .iter()
            .filter_map(|(id, r)| {
                let why = r.as_ref().err().map(ToString::to_string);
                Some(((*id).to_owned(), why.or_else(|| lost.get(*id).cloned())?))
            })
            .collect();
        let lost = lost.keys().map(String::as_str).collect();
        // The jumpers on such a section, and those whose own solution is no
        // real wire (2026-12-31; `ohl` names them too).
        let mut hanging = ohl_loads::implausible::jumpers_on(line, &lost);
        self.last_solved = self
            .unsolved
            .iter()
            .filter_map(|(id, _)| before.remove(id).map(|shape| (id.clone(), shape)))
            .collect();
        self.jumpers = self.live.jumper_shapes(line);
        for j in &self.jumpers {
            if !hanging.contains_key(&j.jumper)
                && let Some(why) = ohl_loads::implausible::jumper(j)
            {
                hanging.insert(j.jumper.clone(), why);
            }
        }
        self.jumpers
            .retain(|j| jumper(&j.jumper) && !hanging.contains_key(&j.jumper));
        self.failed = (self.unsolved.iter())
            .map(|(id, why)| format!("{id}: {why}"))
            .collect();
        self.failed.extend(
            self.live
                .jumper_results(line)
                .into_iter()
                .filter(|(id, _)| jumper(id))
                .filter_map(|(id, r)| {
                    let why = r.as_ref().err().map(ToString::to_string);
                    let why = why.or_else(|| hanging.get(id).cloned())?;
                    Some(format!("{id}: {why}"))
                }),
        );
        self.bundles = ohl_line::bundles::BundleLines::new(line, &self.shapes, &self.jumpers);
    }

    /// Re-solves the sections `dirty` of `line` (and every jumper); returns
    /// how many sections were solved. The whole line, whatever it was
    /// solved on. (The tests': an edit takes [`Solved::update_on`].)
    #[cfg(test)]
    pub fn update(
        &mut self,
        line: &Line,
        library: &ohl_cables::Library,
        dirty: &[String],
    ) -> usize {
        self.update_on(line, library, dirty, None)
    }

    /// Re-solves on the part `part` of `line` (made of it as it is now;
    /// none: whole) its sections `dirty` and those it did not answer for
    /// before, the others kept; every jumper; how many sections were
    /// solved.
    pub fn update_on(
        &mut self,
        line: &Line,
        library: &ohl_cables::Library,
        dirty: &[String],
        part: Option<std::sync::Arc<crate::worked_part::WorkedPart>>,
    ) -> usize {
        // Not solved yet: solved from the line as it is when wanted.
        if !self.answered() {
            return 0;
        }
        self.take_up(line, library, dirty, part)
    }

    /// [`Solved::update_on`], a case not solved yet solved too.
    fn take_up(
        &mut self,
        line: &Line,
        library: &ohl_cables::Library,
        dirty: &[String],
        part: Option<std::sync::Arc<crate::worked_part::WorkedPart>>,
    ) -> usize {
        // Newly answered for: solved now. (On the part before, such a
        // section may have been solved without all it reads.)
        let mut dirty = dirty.to_vec();
        if !self.ready {
            let new = |id: &String| {
                !self
                    .covers
                    .as_ref()
                    .is_some_and(|c| c.sections.contains(id))
            };
            match &part {
                Some(p) => dirty.extend(p.sections.iter().filter(|id| new(id)).cloned()),
                None => dirty.extend(
                    line.sections
                        .iter()
                        .map(|s| &s.id)
                        .filter(|id| new(id))
                        .cloned(),
                ),
            }
        }
        // A jumper's pull settles from the last one: on another part (or
        // the whole line after a part, or before one), solved from the
        // start, as a line just opened is.
        let changes = match (&self.covers, &part) {
            (Some(c), Some(p)) => c.sections != p.sections,
            (None, None) => false,
            _ => true,
        };
        if changes
            && (self.covers.as_ref().is_some_and(|c| c.pulled)
                || part
                    .as_ref()
                    .map_or_else(|| crate::worked_part::may_pull(line), |p| p.pulled))
        {
            self.live = std::sync::Arc::new(ohl_line::incremental::SolvedLine::empty(&self.case));
        }
        self.ready = part.is_none();
        self.covers = part.clone();
        let on = part.as_ref().map_or(line, |p| &p.line);
        // The line's lookups made once for the case, its solutions taken
        // (O42).
        ohl_line::lookups::indexed(on, Some(library), || {
            let u = std::sync::Arc::make_mut(&mut self.live).update(on, library, &dirty);
            self.refresh(on, library);
            u.solved
        })
    }
}

/// The project being edited.
pub struct Editing {
    /// The project's session.
    pub session: ohl_session::Session,
    /// The user editing.
    pub user: String,
}

impl std::fmt::Debug for Editing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Editing")
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// What a project line shown for comparison says when it has a reference
/// state of its structures or measured foot movements: they are not
/// checked or used for it — its structures as drawn.
pub const OTHER_LINE_AS_DRAWN: &str = "its structures as drawn (its reference state and foot \
    movements are not used for a line shown beside)";

/// A saved project line shown for comparison: resolved and solved in
/// every weather case of the model.
#[derive(Debug)]
pub struct OtherLine {
    /// Its name.
    pub name: String,
    /// The line (structure types resolved).
    pub line: crate::off_thread::Shared<Line>,
    /// Solved in each weather case of the model (same order): each case
    /// when first wanted, in the background, from the line worked on's
    /// solution with only the sections that differ solved again
    /// ([`Model::want_others`]); pending until then. Each case as it is
    /// given, as the line worked on's.
    pub cases: Vec<crate::off_thread::Shared<Solved>>,
    /// What differs from the line worked on (as it was when last
    /// compared, [`OtherLine::differs_for`]).
    pub differs: Differences,
    /// The worked-on line's version `differs` was made against.
    pub differs_for: u64,
    /// Cases being solved: (case, receiver).
    pub solving: Vec<(usize, std::sync::mpsc::Receiver<OtherSolve>)>,
    /// Its own wire library, where its library files differ from the
    /// line worked on's (none: the same; its structure types and
    /// insulators, when they differ, resolved its structures already).
    pub library: Option<ohl_cables::Library>,
    /// The wire types whose data differ from the line worked on's (its
    /// sections on them differ).
    pub cables_changed: std::collections::BTreeSet<String>,
    /// Its structure types that are not the line worked on's: what its
    /// structures of them are drawn from.
    pub own_types: Option<crate::own_types::OwnTypes>,
    /// Display colour.
    pub color: [u8; 3],
    /// When it was shown (counted up over the session, [`next_serial`]):
    /// another serial, another line or solution (what the lines on the
    /// ground solved for it are kept by).
    pub serial: u64,
    /// On a large line, the solution of the line worked on each case was
    /// solved from ([`Solved::serial`]): solved again from another
    /// ([`crate::view_solves`]).
    pub solved_from: std::collections::BTreeMap<usize, u64>,
    /// The part of it solved for the routes worked on (the same routes as
    /// the line worked on's; none: whole), by those routes; none: not
    /// worked out yet ([`OtherLine::worked_part`]).
    pub part: Option<(
        std::collections::BTreeSet<String>,
        Option<std::sync::Arc<crate::worked_part::WorkedPart>>,
    )>,
}

impl OtherLine {
    /// The part of it the display solves with `routes` worked on (none:
    /// every route — the whole line), worked out once per choice. A route
    /// it does not have holds nothing.
    fn worked_part(
        &mut self,
        routes: Option<&std::collections::BTreeSet<String>>,
    ) -> Option<std::sync::Arc<crate::worked_part::WorkedPart>> {
        let routes = routes?;
        if !self.part.as_ref().is_some_and(|(r, _)| r == routes) {
            let on = RoutesOf::of(&self.line).scope(routes);
            let index = ohl_line::index::LineIndex::of(&self.line);
            let part =
                crate::worked_part::WorkedPart::of(&self.line, &index, &on.sections, &on.jumpers);
            self.part = Some((routes.clone(), part.map(std::sync::Arc::new)));
        }
        self.part.as_ref().and_then(|(_, p)| p.clone())
    }
}

/// The line's index, [`Model::line_index`].
pub(crate) enum IndexOf<'a> {
    /// The one kept between edits.
    Kept(&'a ohl_line::index::LineIndex),
    /// One made for this version.
    Made(std::sync::Arc<ohl_line::index::LineIndex>),
}

impl std::ops::Deref for IndexOf<'_> {
    type Target = ohl_line::index::LineIndex;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Kept(i) => i,
            Self::Made(i) => i,
        }
    }
}

/// What a background solve of a project line shown in one weather case
/// hands back ([`Model::want_others`]): the case as it is drawn.
#[derive(Debug)]
pub struct OtherSolve {
    /// The case as it is drawn.
    pub main: Solved,
}

/// A project line's own libraries, where its library files differ from
/// the line worked on's ([`Model::line_libraries`]).
#[derive(Debug, Default)]
pub struct LineLibraries {
    /// Its wire library.
    pub cables: Option<ohl_cables::Library>,
    /// Its structure types and insulators.
    pub types: Option<(
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    )>,
    /// What its structures are drawn from, where a type, a pole, a structure
    /// model or a cross-section differs.
    pub drawn: Option<crate::own_types::DrawnFrom>,
    /// Which differ, in words.
    pub kinds: Vec<&'static str>,
}

/// What a project line shown differs in from the line worked on (shared
/// with the project's own dirty sections: [`ohl_line::diff`]).
pub use ohl_line::diff::Differences;

/// A number not given before in this session (counted up).
pub fn next_serial() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Colours of the other project lines, in turn.
const OTHER_COLORS: [[u8; 3]; 4] = [
    [230, 120, 230],
    [120, 230, 140],
    [240, 170, 60],
    [120, 200, 255],
];

/// A LiDAR point: millimetres from the model origin, class.
pub type LidarPoint = ([i32; 3], u8);

/// A loaded model.
#[derive(Debug)]
pub struct Model {
    /// Where it came from.
    pub sources: Sources,
    /// The line (structure types resolved).
    pub line: crate::off_thread::Shared<Line>,
    /// Weather cases, solved.
    pub cases: Vec<crate::off_thread::Shared<Solved>>,
    /// Ground surface (shared with clearance checks).
    pub ground: Option<std::sync::Arc<Terrain>>,
    /// Where the ground comes from, in words (empty: built at opening).
    pub ground_source: String,
    /// The project's terrain surface settings (active, shown).
    pub surface_settings: crate::surfaces::SurfaceSettings,
    /// Other terrain surfaces shown.
    pub other_surfaces: Vec<crate::surfaces::OtherSurface>,
    /// The surface the checks use, for everyone (a project setting;
    /// `None`: this user's ground).
    pub check_surface: Option<String>,
    /// The time of scan per section, in words, as last read by Checks ›
    /// As-built wires › Time of scan (decided 2026-12-08; shown in the
    /// Sections table's *scanned*); empty: not read.
    pub scan_times: std::collections::BTreeMap<String, String>,
    /// That surface, read.
    pub check_ground: Option<std::sync::Arc<Terrain>>,
    /// The surface of the checks that could not be read, and why (said with
    /// every result, [`crate::check_ground::unread`]).
    pub check_ground_failed: Option<(String, String)>,
    /// The point cloud read (`FILE.ohl` or `FILE.ohl#name`).
    pub cloud: Option<String>,
    /// Orthophotos and drawings of the project (Project › Terrain › Backgrounds).
    pub backgrounds: crate::backgrounds::Loaded,
    /// The terrain background of the server joined: for the views only
    /// (none in the copies the checks work on).
    pub server_tiles: crate::server_tiles::ServerTiles,
    /// Backgrounds this user hides (`image:<layer>`, `drawing:<name>`).
    pub hidden_backgrounds: std::collections::BTreeSet<String>,
    /// The profile view's vertical exaggeration (heights drawn this many
    /// times larger than stations, kept when zooming); none: heights
    /// fitted to the stretch shown.
    pub profile_ratio: Option<f64>,
    /// The colours of the vegetation layers: grow-in points, danger trees
    /// (this user's view setting).
    pub vegetation_colors: [[u8; 3]; 2],
    /// The lines on the ground beside the line (View › Lines on the
    /// ground beside the line; this user's view setting).
    pub ground_lines: crate::ground_lines::Settings,
    /// Another user changed the drawing settings of the project line
    /// worked on (server mode): read them again.
    pub drawings_setting_changed: bool,
    /// The routes worked on (Versions › Working on…; O17 phase W, 2026-12-10;
    /// one route since 2026-11-01): the lists, the profile, the checks and
    /// the loads keep to them, the rest is drawn faded or hidden; empty:
    /// every route. Never every route of a line: ticking them all empties
    /// it.
    pub work_routes: std::collections::BTreeSet<String>,
    /// The routes not worked on hidden in the views, not faded (View ›
    /// Working on › Hide the other routes; this user's).
    pub hide_other_routes: bool,
    /// LiDAR points shown (thinned to the budget).
    pub points: crate::off_thread::Shared<Vec<LidarPoint>>,
    /// Origin of the points (and of the views), project coordinates.
    pub origin: [f64; 3],
    /// Class scheme of the points.
    pub scheme: ohl_lidar::ClassScheme,
    /// The survey file's points with their codes (`Sources::terrain`),
    /// sorted by the scheme's survey codes (O28, 2026-12-12): the ground
    /// built from its ground points, its targets checked by the point
    /// rules of their classes. None: no survey file.
    pub survey: Option<std::sync::Arc<Survey>>,
    /// What was loaded, for the status panel.
    pub log: Vec<String>,
    /// What the project names and was not read when it was opened, said
    /// once in the status line ([`crate::named_files`]; also in the log).
    pub not_read: Option<String>,
    /// Wire library (for re-solving after edits).
    pub library: ohl_cables::Library,
    /// Structure and insulator libraries, when the line uses types. The
    /// types light (2026-12-21): each read when first asked for, from the
    /// text the session holds, always whole.
    pub types: Option<(
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    )>,
    /// The project's foundations and grounds, in a copy of the model that
    /// draws them ([`Model::foundations_read`]; else none).
    foundations_copied: Option<std::sync::Arc<crate::stands_on::Library>>,
    /// What the lists show of the types (their id, name, kind, level…),
    /// without reading them: made with `types` ([`Model::set_types`]).
    pub type_index: std::sync::Arc<crate::type_index::TypeIndex>,
    /// The types' bodies as drawn (levels 2 and 3), shared by their
    /// structures ([`drawn_bodies`]); made again with the libraries. The
    /// structures of a reference state in use drawn deflected, each with
    /// its own ([`crate::structure_reference::frame`]).
    pub bodies: std::sync::Arc<ohl_structures_fe::drawn::Bodies>,
    /// The types' files as `bodies` were made from them, looked at again
    /// while the window draws ([`crate::model_files`]).
    pub model_files: crate::model_files::Stamps,
    /// The reference state whose deflected bodies are drawn (its key;
    /// none: the structures as drawn).
    pub reference_drawn: Option<String>,
    /// The structures merged with their types after the last edits, kept
    /// for the next (with these libraries; a new one with others).
    pub resolve_cache: ohl_line::library::ResolveCache,
    /// The routes of the structures, sections and jumpers, by line
    /// version ([`Model::routes_of`]).
    routes_cache: std::sync::Mutex<Option<(u64, std::sync::Arc<RoutesOf>)>>,
    /// What else the views and windows ask every frame, each kept by
    /// what it is made from ([`ModelKept`]).
    pub kept: std::sync::Arc<ModelKept>,
    /// The project to edit, or why the model is read-only.
    pub editing: Result<Editing, String>,
    /// The project's session when it is read-only for this user (a
    /// viewer): kept for a joined project's replica.
    pub viewer_session: Option<ohl_session::Session>,
    /// The server, when the project is joined (server mode).
    pub remote: Option<crate::remote::Remote>,
    /// Weather cases being solved in the background.
    pub solving: Vec<Solving>,
    /// On a large line, what the views show and ask to be solved
    /// ([`crate::view_solves`]).
    pub view: crate::view_solves::ViewSolves,
    /// Counts the changes of `line` (a solve started before one is
    /// dropped).
    pub line_version: u64,
    /// Counts the project operations (commits, merges, lines made or
    /// deleted, library files written, what others did on a server) and
    /// the changes of the line worked on: what is cached of the version
    /// state ([`crate::line_status`]) is read again when it, or
    /// `line_version`, changes.
    pub project_version: u64,
    /// The weather cases shown for the whole line (Display weather cases;
    /// empty: the case passed to the views).
    pub shown_cases: Vec<usize>,
    /// The case "Each section's own case (Sections table)": solved once,
    /// drawn by the per-section view ([`crate::own_case`]).
    pub own: crate::own_case::OwnCase,
    /// The weather case of the copy clicked last, where several are drawn
    /// and it is not the one shown (highlighted in the views and the
    /// properties); `None`: the case shown.
    pub selection_case: Option<usize>,
    /// A check result's weather case drawn on the sections it involves
    /// while it is selected ([`crate::result_case`]): first for them, the
    /// cases otherwise drawn after it.
    pub result_case: Option<crate::result_case::ResultCase>,
    /// The others selected with Shift+click (add) or Cmd/Ctrl+click
    /// (toggle), besides the selection (the one clicked last, shown in
    /// Properties): highlighted like it in every view and table
    /// ([`crate::selection::all_selected`]); never `Selection::None`, never
    /// the selection itself.
    pub selected_also: Vec<crate::selection::Selection>,
    /// When each weather case was last asked for by a view ([`Model::want`]):
    /// those asked for lately are brought up to date at once after an edit,
    /// the others solved again when next wanted ([`Model::sync`]).
    pub recently_wanted: std::collections::BTreeMap<usize, std::time::Instant>,
    /// When the line last changed by an edit or a library read again
    /// ([`Model::catch_up`]: the few cases shown just before, worked out
    /// in the background once edits have settled).
    pub edited_at: Option<std::time::Instant>,
    /// The edit a wake-up is set for ([`Model::catch_up`]).
    catch_up_armed: Option<std::time::Instant>,
    /// How long after the last edit the few cases shown just before are
    /// worked out in the background ([`SETTLE`]); none: only when shown or
    /// asked for. None in the tests, which drive their own frames (a background
    /// solve would keep them drawing); a test of it sets it.
    pub catch_up_after: Option<std::time::Duration>,
    /// A structure is being dragged (its line changed in memory only,
    /// [`Model::preview_move`]): nothing solved in the background from that
    /// line meanwhile.
    pub previewing: bool,
    /// The line kept in step with the session (O42: an edit taken in
    /// place, [`crate::in_place`]); none: made again whole at the next
    /// edit.
    pub in_step: Option<crate::in_place::InStep>,
    /// A copy of the model for another thread ([`Model::shared_copy`]):
    /// the session's reference index shared, for the line's version it was
    /// taken at ([`Model::session_index`]).
    session_index: Option<(u64, std::sync::Arc<ohl_line::index::LineIndex>)>,
    /// When the whole line of a weather case was last asked for by
    /// something shown (a sheet's preview, the lines on the ground,
    /// [`Model::want_whole`]): kept whole by the edits meanwhile, not
    /// solved whole again after each.
    pub whole_wanted: std::collections::BTreeMap<usize, std::time::Instant>,
    /// Why the routes worked on are those they are, when the program chose
    /// them at the first opening ([`crate::first_routes`]): said in the
    /// status bar until the user chooses.
    pub routes_chosen_for_you: Option<String>,
    /// Every route worked on was chosen by hand ([`ViewPrefs::every_route`]).
    pub every_route: bool,
    /// The routes worked on were ticked in Versions › Working on…: they
    /// are the routes edited too ([`crate::branch_ticks`]).
    pub ticks_edit: bool,
    /// The routes ticked on the branches, as kept
    /// ([`Model::keep_ticks`]).
    pub branch_ticks: std::collections::BTreeMap<String, crate::branch_ticks::Ticks>,
    /// An edit asked on a route not ticked: the window asks whether to
    /// work on it too.
    pub route_asked: Option<crate::branch_ticks::RouteAsked>,
    /// Every edit makes the line again whole (tests, measurements:
    /// `Model::set_whole_line_edits`).
    pub whole_line_edits: bool,
    /// Where the last edit's time went.
    pub last_edit: crate::edit::EditTimes,
    /// The structures coloured by usage in the plan and 3D views
    /// (Checks › Structure loads › Usage, Colour structures by usage); empty:
    /// not coloured.
    pub usage_marks: std::collections::BTreeMap<String, crate::loads::UsageMark>,
    /// The usage they show is out of date (the line changed since it was
    /// computed): the legend says so.
    pub usage_out_of_date: bool,
    /// The routes pinned to a library release whose entries are missing on
    /// the network, as its server told ([`crate::lost_entries`]).
    pub lost_entries: crate::lost_entries::LostEntries,
    /// Project lines shown next to the line worked on (Versions menu).
    pub other_lines: Vec<OtherLine>,
    /// The project lines shown drawn whole; else only what differs from
    /// the line worked on (the default, 2026-10-23).
    pub other_lines_whole: bool,
    /// Project lines another user changed since the last frame (server
    /// mode): those shown are read again; `""`: the line worked on was
    /// renamed or deleted (read again whole).
    pub lines_changed: Vec<String>,
    /// LiDAR classes not drawn (Project › Terrain).
    pub hidden_classes: std::collections::BTreeSet<u8>,
    /// Points per class of the whole point cloud (loaded or not).
    pub class_counts: Vec<(u8, u64)>,
    /// Withheld points per class of the cloud (O41: deleted as withheld,
    /// gone for every view and check; each check says how many it left
    /// out, [`crate::lidar_edit::withheld_note`]).
    pub withheld_counts: Vec<(u8, u64)>,
    /// The two above are not known yet, or could not be read: they are
    /// empty then, and what needs them waits ([`Model::checks_wait`],
    /// [`crate::cloud_counts`]).
    pub counts_wait: Option<crate::cloud_counts::CountsWait>,
    /// The class scheme meant (this user's, else the cloud's own) could not
    /// be read: why. Another stands in for it ([`Model::scheme`]), and no
    /// check runs by it ([`Model::checks_wait`]).
    pub scheme_failed: Option<String>,
    /// The points of the whole cloud, as its row in the project says
    /// (known at the opening, before they are counted by class).
    pub cloud_points: u64,
    /// The log entries of this run of the app changing
    /// [`crate::lidar_edit::BACKGROUND`] points or more, by entry: their
    /// undo or redo runs in the background too.
    pub point_entries: std::collections::BTreeMap<i64, usize>,
    /// Points of the cloud changed since the last frame (an edit, its
    /// undo, someone else's); the views read the points again
    /// ([`crate::lidar_edit::frame`]).
    pub points_changed: Option<crate::lidar_edit::PointsChanged>,
    /// The ground was built from the cloud's ground classes when the
    /// project opened (built again after a change of those points).
    pub ground_from_lidar: bool,
    /// The ground of the LiDAR points that is not there yet, or could not
    /// be made: what needs it waits, and says so ([`Model::ground_waits`]).
    pub ground_wait: Option<GroundWait>,
    /// The project's points are being written, or read again after an
    /// import: those here, and a ground made of them, are of before it
    /// ([`Model::ground_waits`], [`crate::cloud_watch`]).
    pub points_written: Option<crate::cloud_watch::PointsWritten>,
    /// What the project file said of the cloud as the points here were
    /// read (none: a model without a project's cloud).
    pub points_seen: Option<crate::cloud_watch::Seen>,
    /// The imports noticed while the project is open: what is read from the
    /// files imported ([`Model::scan_times`]) is of before the last one.
    pub imports: u64,
    /// The terrain surface being read that is to be the ground, or that of
    /// the checks ([`crate::surfaces`]): the ground here is another one, or
    /// the surface as it was before ([`Model::ground_waits`]).
    pub surface_read: Option<String>,
    /// Nobody chose the ground there is, or that there is none
    /// ([`crate::check_ground::not_chosen`]), as looked at last: the views
    /// say it ([`crate::surfaces::SurfacesWindow::look_at_ground`]).
    pub ground_not_chosen: bool,
    /// The ground's triangles by the 3D view's tiles, made with the ground
    /// in the background (of another ground, or none: made when drawn).
    pub ground_tiles: Option<std::sync::Arc<crate::chunks::GroundTiles>>,
    /// The revisions of what results computed on demand are computed
    /// from ([`Model::revision`]): a result shows when it is out of date.
    pub revisions: crate::revision::Revisions,
    /// Share of the point cloud shown near the camera, % (level of detail
    /// 0; kept with the project, [`LIDAR_PERCENT_SETTING`]).
    pub points_percent: f64,
    /// Working folder of the project's libraries (the project holds them);
    /// `None`: read from their files (a line file, or read-only).
    pub library_dir: Option<PathBuf>,
    /// What is known of that folder ([`Model::restore_libraries`]).
    pub library_copy: std::sync::Arc<crate::library_copies::Known>,
    /// Library files were saved while the project was lent to an action on
    /// LiDAR points ([`Model::store_libraries`]).
    pub store_owed: bool,
    /// What is written next to the wires in each view (Project › Sections › Display
    /// options; this user's choice).
    pub section_display: crate::annotations::SectionDisplay,
    /// How the display weather cases apply to the sections (this user's
    /// choice).
    pub cases_shown: CasesShown,
    /// The table columns the plugins in use add (from their manifests).
    pub plugin_columns: Vec<crate::tables::PluginColumn>,
    /// The directories of the check plugins in use (extension point
    /// `check`).
    pub check_plugins: Vec<std::path::PathBuf>,
    /// The checks they run (their menus, titles, values), and the plugins
    /// that could not be read ([`Model::set_check_plugins`]).
    pub checks: Vec<ohl_io::checks::PluginCheck>,
    /// Why a check plugin could not be read.
    pub check_problems: Vec<String>,
}

/// The wire library: given, else the `*.ohlw` files next to the model,
/// else `libraries/cables`.
pub fn library_path(s: &Sources) -> PathBuf {
    if let Some(p) = &s.library {
        return p.clone();
    }
    let dir = dir_of(&s.file);
    let has_wires = std::fs::read_dir(&dir).is_ok_and(|mut it| {
        it.any(|e| {
            e.is_ok_and(|e| {
                ohl_core::files::has_extension(&e.path(), ohl_cables::WIRE_FILE_EXTENSION)
            })
        })
    });
    if has_wires {
        dir
    } else {
        shipped_library("cables")
    }
}

/// The line, and the project's session when it is a project file: the
/// project line `line` when it is one, else the one the file opens on.
fn load_line(
    path: &Path,
    line: Option<&str>,
) -> Result<(Line, Option<ohl_session::Session>), String> {
    if ohl_core::files::is_project_file(path) {
        let mut s = ohl_session::Session::open(path).map_err(|e| e.to_string())?;
        if let Some(l) = line.filter(|l| s.is_line(l)) {
            s.select_line(l).map_err(|e| e.to_string())?;
        }
        if !s.has_line() {
            return Err(format!("{}: the project holds no line", path.display()));
        }
        Ok((s.export(), Some(s)))
    } else {
        Ok((Line::load(path).map_err(|e| e.to_string())?, None))
    }
}

/// Who edits, and whether they may; the session when they may not.
fn editing(
    session: Option<ohl_session::Session>,
    user: Option<&str>,
) -> (Result<Editing, String>, Option<ohl_session::Session>) {
    let Some(session) = session else {
        return (
            Err("a line file: open a project (.ohl) to edit (ohl project import)".into()),
            None,
        );
    };
    let user = user.map(str::to_owned).unwrap_or_else(crate::files::user);
    match session.role(&user) {
        Err(e) => (Err(e.to_string()), Some(session)),
        Ok(Some(ohl_session::Role::Viewer)) => (
            Err(format!("user {user} is a viewer of this project")),
            Some(session),
        ),
        Ok(Some(_)) => (Ok(Editing { session, user }), None),
        Ok(None) => (
            Err(format!(
                "user {user} has no role in this project (an admin adds users: ohl project user)"
            )),
            Some(session),
        ),
    }
}

/// The structure types' directory: given, else `Structures/` next to the
/// model (types belong to a project: none are shipped).
pub fn structures_dir(sources: &Sources) -> PathBuf {
    sources
        .structures
        .clone()
        .unwrap_or_else(|| dir_of(&sources.file).join("Structures"))
}

/// Where a model's section library is read from when it has no copy of
/// its own: `Sections/` next to the model, else the folder of the model.
pub fn sections_dir(sources: &Sources) -> PathBuf {
    let dir = dir_of(&sources.file).join("Sections");
    if dir.is_dir() {
        dir
    } else {
        dir_of(&sources.file)
    }
}

/// The insulator assemblies' directory.
pub fn insulators_dir(sources: &Sources) -> PathBuf {
    sources
        .insulators
        .clone()
        .unwrap_or_else(|| shipped_library("insulators"))
}

/// The directory next to the model.
pub fn model_dir(sources: &Sources) -> PathBuf {
    dir_of(&sources.file)
}

/// Structure and insulator libraries, for every line (2026-12-24: a line
/// without typed structures next to no `Structures` folder had none, so
/// that a string naming an insulator assembly was solved without its weight
/// and wind, and the string editor offered no assembly). The types as read,
/// whole; those whose file holds the text `session` holds of it can be let
/// go and read again from that text ([`Model::set_types`]; a file read
/// otherwise is kept).
#[allow(clippy::type_complexity)]
fn load_types(
    sources: &Sources,
    session: Option<&ohl_session::Session>,
) -> Result<
    (
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    ),
    String,
> {
    let dir = structures_dir(sources);
    let texts = session.map(|s| s.library_texts("structures"));
    let held = |path: &Path| -> Option<std::sync::Arc<dyn ohl_structures::ItemText>> {
        let text = texts.as_ref()?.get(path.file_name()?.to_str()?)?;
        Some(std::sync::Arc::new(text.clone()))
    };
    let structures =
        ohl_structures::StructureLibrary::load_dir_held(&dir, &held).map_err(|e| e.to_string())?;
    let insulators = ohl_structures::InsulatorLibrary::load_dir(&insulators_dir(sources))
        .map_err(|e| e.to_string())?;
    Ok((structures, insulators))
}

/// The structure types' bodies as drawn in the 3D view and the drawings
/// (levels 2 and 3: members, their profiles from the section library in
/// `sections`; [`ohl_structures_fe::drawn`]): made once per type and
/// extension, shared by the structures of a type, kept lean (2026-12-20:
/// 1.2 GB on a country network): each made again when first drawn near or
/// asked for by a check ([`ohl_structures_fe::drawn::Bodies::lean`]). A
/// section library that does not read leaves the members as lines.
///
/// Expected cost: reading each designed type's model (milliseconds).
pub fn drawn_bodies(
    types: Option<&(
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    )>,
    sections: &Path,
) -> std::sync::Arc<ohl_structures_fe::drawn::Bodies> {
    let Some((structures, _)) = types else {
        return Default::default();
    };
    let library = ohl_sections::SectionLibrary::load(sections).unwrap_or_else(|e| {
        log::warn!("cross-section library not read for the drawn members: {e}");
        Default::default()
    });
    std::sync::Arc::new(ohl_structures_fe::drawn::Bodies::lean(structures, &library))
}

/// The types' bodies as drawn ([`drawn_bodies`], their profiles from the
/// section library in `sections`), with those of the structures choosing
/// their legs one by one (`wanted`, [`leg_keys`]) as
/// [`Model::bodies_with_legs`] makes them; with the types' files as they
/// were made from them ([`crate::model_files`]) and what the lists show of
/// the types ([`crate::type_index`]).
fn bodies_made(
    types: &(
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    ),
    sections: &Path,
    wanted: &std::collections::BTreeSet<ohl_structures_fe::drawn::LegKey>,
) -> (
    crate::model_files::Stamps,
    std::sync::Arc<ohl_structures_fe::drawn::Bodies>,
    std::sync::Arc<crate::type_index::TypeIndex>,
) {
    let stamps = crate::model_files::Stamps::of(&types.0);
    let bodies = drawn_bodies(Some(types), sections);
    let index = std::sync::Arc::new(crate::type_index::TypeIndex::of(&types.0, &types.1));
    if bodies.has_legs_of(wanted) {
        return (stamps, bodies, index);
    }
    let library = ohl_sections::SectionLibrary::load(sections).unwrap_or_else(|e| {
        log::warn!("cross-section library not read for the drawn members: {e}");
        Default::default()
    });
    (
        stamps,
        std::sync::Arc::new(bodies.with_legs(&types.0, &library, wanted)),
        index,
    )
}

/// More structure types there than this (read for a check of the whole
/// line, a list of every branch…) are let go again
/// ([`Model::let_types_go`]): some 60 MB of a country's; the types of the
/// routes worked on are far fewer.
const TYPES_THERE: usize = 200;

/// Libraries as read (whole) with their structure types let go
/// ([`ohl_structures::Library::light`]).
fn light_types(
    (types, insulators): (
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    ),
) -> (
    ohl_structures::StructureLibrary,
    ohl_structures::InsulatorLibrary,
) {
    let light = types.light();
    drop_beside(types);
    (light, insulators)
}

/// `types` dropped on a thread of its own when many of its types are there
/// (freeing a country's takes some tenths of a second).
fn drop_beside(types: ohl_structures::StructureLibrary) {
    if types.there().0 > TYPES_THERE {
        let _ = std::thread::Builder::new()
            .name("structure types let go".into())
            .spawn(move || drop(types));
    }
}

/// What the structures of `line` choosing their legs one by one are drawn
/// with: their type, extension and legs (O30.4, decided 2026-12-13).
pub(crate) fn leg_keys(
    line: &ohl_line::Line,
) -> std::collections::BTreeSet<ohl_structures_fe::drawn::LegKey> {
    if line.structures.iter().all(|s| s.legs.is_empty()) {
        return Default::default();
    }
    let versions = ohl_loads::route_types::TypeVersions::of(line);
    line.structures
        .iter()
        .filter(|s| !s.legs.is_empty())
        .filter_map(|s| {
            Some((
                versions.type_of(s)?.to_owned(),
                s.extension.clone(),
                s.legs.clone(),
            ))
        })
        .collect()
}

impl Model {
    /// Its structure and insulator libraries as read (whole): what the
    /// lists show of the types made of them ([`crate::type_index`]), then
    /// the types let go, each read again when first asked for
    /// ([`ohl_structures::Library::light`]).
    pub(crate) fn set_types(
        &mut self,
        types: Option<(
            ohl_structures::StructureLibrary,
            ohl_structures::InsulatorLibrary,
        )>,
    ) {
        self.type_index = types
            .as_ref()
            .map(|(t, i)| std::sync::Arc::new(crate::type_index::TypeIndex::of(t, i)))
            .unwrap_or_default();
        self.types = types.map(light_types);
    }

    /// Which version of its type each structure is looked up by, where a
    /// route's library set holds one of its own
    /// ([`ohl_loads::route_types::TypeVersions`]): kept, asked per structure
    /// drawn.
    pub fn type_versions(&self) -> std::sync::Arc<ohl_loads::route_types::TypeVersions> {
        let key = (self.line_version, self.revisions.libraries);
        (self.kept.type_versions).get(key, || {
            std::sync::Arc::new(ohl_loads::route_types::TypeVersions::of(&self.line))
        })
    }

    /// The library set structure `id` takes its type from where it is on
    /// `routes` (none: on those it has; a structure not there yet: those of
    /// the line's own). 0: the model's library.
    pub fn library_set(&self, id: &str, routes: &[String]) -> usize {
        let line = &self.line;
        if line.route_libraries.is_empty() {
            return 0;
        }
        if routes.is_empty() {
            return line.structure_library(id, &self.routes_of().structures);
        }
        line.structure_library(id, &[(id.to_owned(), routes.to_vec())].into())
    }

    /// The id the library holds structure type `id` under in library set `set`
    /// ([`Self::library_set`]): that of the set's own version, else `id`.
    pub fn type_in_set<'a>(&'a self, set: usize, id: &'a str) -> &'a str {
        (self.line.route_libraries.qualified(set, "structures", id)).unwrap_or(id)
    }

    /// Whether the 3D view draws foundations: some structure has one, and they
    /// are not hidden.
    pub fn foundations_shown(&self) -> bool {
        !self.section_display.hide_foundations
            && (self.line.structures.iter()).any(ohl_line::Structure::has_foundation)
    }

    /// The project's foundations and grounds: their texts looked at, read
    /// again only where one is another.
    pub fn foundations_read(&self) -> std::sync::Arc<crate::stands_on::Library> {
        if let Some(l) = &self.foundations_copied {
            return l.clone();
        }
        let texts = crate::stands_on::Library::texts(self);
        let mut h = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(&texts, &mut h);
        let key = std::hash::Hasher::finish(&h);
        (self.kept.foundations_read).get(key, || {
            std::sync::Arc::new(crate::stands_on::Library::read(&texts))
        })
    }

    /// The types read since the last time let go when they are many
    /// ([`TYPES_THERE`]; what still uses them keeps its own). Asked while
    /// the window draws, every few seconds.
    pub(crate) fn let_types_go(&mut self) {
        if let Some((types, _)) = &mut self.types
            && types.there().0 > TYPES_THERE
        {
            let light = types.light();
            drop_beside(std::mem::replace(types, light));
        }
    }

    /// The drawn bodies kept in step with the legs the line's structures
    /// choose one by one: made for those newly chosen, nothing done when
    /// they are the same (a line without legs chosen: one look at each
    /// structure).
    pub(crate) fn bodies_with_legs(&mut self) {
        let Some((types, _)) = &self.types else {
            return;
        };
        let mut wanted = leg_keys(&self.line);
        // (Of the lines shown beside, those of the types it shares.)
        for o in &self.other_lines {
            let own = |id: &str| o.own_types.as_ref().is_some_and(|t| t.has(id));
            wanted.extend(leg_keys(&o.line).into_iter().filter(|k| !own(&k.0)));
        }
        if self.bodies.has_legs_of(&wanted) {
            return;
        }
        let library =
            ohl_sections::SectionLibrary::load(&self.sections_folder()).unwrap_or_else(|e| {
                log::warn!("cross-section library not read for the drawn members: {e}");
                Default::default()
            });
        self.bodies = std::sync::Arc::new(self.bodies.with_legs(types, &library, &wanted));
    }

    /// A file of the types' changed on the disk since the bodies were made
    /// from them ([`crate::model_files`]; code review 2026-12-20, M1): the
    /// bodies made again from the files as they are now, and what was
    /// worked out from them (their reach, the checks) taken as after a
    /// library change.
    pub fn model_files_changed(&mut self) {
        self.model_files = self.model_files.now();
        // (Every type read for them, on every core, and let go with them.)
        let types = self.types.as_ref().map(|(t, i)| {
            let t = t.light();
            t.read_every();
            (t, i.clone())
        });
        self.bodies = drawn_bodies(types.as_ref(), &self.sections_folder());
        self.bodies_with_legs();
        self.line_version += 1;
        self.revisions.libraries += 1;
    }
}

/// A LiDAR class of up to this many points is loaded whole (larger ones
/// are thinned to the point budget).
pub const SMALL_CLASS: u64 = 20_000;

/// A point cloud of more points is not read whole on opening: its ground
/// classes in the corridor, and its points shown from its levels of
/// detail (decoding every point takes ~1 s per 10⁷ points).
pub const SAMPLED_ABOVE: u64 = 20_000_000;

/// Which LiDAR points are loaded: every class, a small class (up to
/// [`SMALL_CLASS`] points) whole, every `stride`-th point of the others.
#[derive(Debug)]
pub struct Thinning {
    whole: [bool; 256],
    seen: [usize; 256],
    stride: usize,
}

impl Thinning {
    /// For a cloud of `counts` points per class.
    pub fn new(counts: &[(u8, u64)], stride: usize) -> Self {
        let mut whole = [false; 256];
        for (c, n) in counts {
            whole[*c as usize] = *n <= SMALL_CLASS;
        }
        Self {
            whole,
            seen: [0; 256],
            stride: stride.max(1),
        }
    }

    /// Whether the next point of class `c` is loaded.
    pub fn keep(&mut self, c: u8) -> bool {
        let n = &mut self.seen[c as usize];
        *n += 1;
        self.whole[c as usize] || (*n).is_multiple_of(self.stride)
    }
}

/// Project setting: the share of the point cloud shown near the camera, %.
pub const LIDAR_PERCENT_SETTING: &str = "app.lidar_percent";

/// Share of the point cloud shown near the camera by default, %.
pub const DEFAULT_LIDAR_PERCENT: f64 = 25.0;

/// Project setting holding the weather case file used.
pub const WEATHER_SETTING: &str = "app.weather";

/// Project setting: the project keeps libraries of its own from its
/// creation — nothing is copied in from files around it or given when it
/// opens (it starts empty; files come in from the library editors).
pub const OWN_LIBRARIES_SETTING: &str = "app.own-libraries";

/// The weather case file `named` by the project at `project` as the one
/// used last, where it may be read ([`crate::named_files`]); an error in
/// words: why not.
fn remembered_weather(project: &Path, named: &str) -> Result<PathBuf, String> {
    let p = crate::named_files::of_project(project, named)?;
    let kind = ohl_weather::WEATHER_FILE_EXTENSION;
    if p.extension().is_none_or(|e| !e.eq_ignore_ascii_case(kind)) {
        let named = crate::named_files::shown(named);
        return Err(format!("{named} is no weather case file (.{kind})"));
    }
    if !p.is_file() {
        return Err(format!("{} is not there", p.display()));
    }
    Ok(p)
}

/// What is said when the weather case file `named` by the project at
/// `project` is not the one `used`: which it was, why it is not read, what
/// is taken instead and how to have it (none: it is the one used).
fn weather_not_read(project: &Path, named: &str, used: Option<&Path>) -> Option<String> {
    let used = used
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned());
    if used.as_deref() == named.rsplit(['/', '\\']).next() {
        return None;
    }
    let why = match remembered_weather(project, named) {
        Err(e) => e,
        Ok(p) => format!("{} is not among its own", p.display()),
    };
    let instead = match used {
        Some(u) => format!("those of {u} are taken"),
        None => "the wires are shown at 15 °C in still air only".to_owned(),
    };
    Some(format!(
        "The weather cases this project used last are not read: {why}. Instead {instead}. To have \
         them: Project › Criteria › Weather cases library, Browse… for the file, then Use for the \
         model"
    ))
}

/// Keeps the weather case file in the project's settings: its name when
/// it is one of the project's own files (in the libraries' working
/// folder), else its absolute path.
pub fn remember_weather(session: &ohl_session::Session, path: &Path) {
    let p = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let own = p
        .parent()
        .is_some_and(|d| d.ends_with("weather") && crate::library_copies::holds(d));
    let value = match (own, p.file_name()) {
        (true, Some(name)) => name.to_string_lossy().into_owned(),
        _ => p.display().to_string(),
    };
    if let Err(e) = session.set_setting(WEATHER_SETTING, Some(&value)) {
        log::warn!("remembering the weather case file: {e}");
    }
}

/// The libraries a project keeps: kind (in the project) and file extension.
/// `loads`: the values typed over a structure's load table in the
/// structure application, `<stem>.loads.csv` (the type on its own) and
/// `<stem>.<placed structure>.loads.csv` (one placed structure), beside
/// the structure types ([`kind_files`]: only `*.loads.csv`), and the load
/// cases a design-code plugin made for a placed structure there
/// (`<stem>.<placed structure>.made-cases.toml`, 2026-12-22). `bolts`: the
/// bolt libraries (2026-11-02), in `Bolts/` beside the structure types,
/// where OHL-Structure and the structure checks read a structure's bolts
/// ([`ohl_structures::bolts::BoltLibrary::beside`]). `field-plans`: the
/// field plan templates (2026-11-02, `.ohlfp`), how the fields' cuts are
/// drawn and in which weather the wires hang. `parts`: the parts libraries
/// (2026-12-13, `.ohlparts`, roadmap O31), what the bill of parts is made
/// from. `plugin-parameters` ([`PLUGIN_PARAMETERS`], 2026-12-22): the
/// parameter files of the plugins, `<plugin>.toml`, in `Plugins/` beside the
/// structure types, where the member checks and OHL-Structure read them
/// ([`ohl_structure_link::plugin_check::parameters`]). [`FOUNDATIONS`] and
/// [`GROUNDS`] (2026-12-23): what the structures stand on
/// ([`ohl_line::Structure::foundation`]), in `Foundations/` and `Grounds/`
/// beside the structure types, where OHL-Structure's foundation panel looks.
/// [`FOUNDATION_PARTS`] (2026-12-24): the library the foundations name entries
/// of, in `FoundationParts/` there.
pub const PROJECT_LIBRARIES: [(&str, &str); 20] = [
    ("cables", ohl_cables::WIRE_FILE_EXTENSION),
    (
        "structures",
        ohl_structures::structures::STRUCTURE_FILE_EXTENSION,
    ),
    (
        "insulators",
        ohl_structures::insulators::INSULATOR_FILE_EXTENSION,
    ),
    ("weather", ohl_weather::WEATHER_FILE_EXTENSION),
    ("loadcases", ohl_loads::LOAD_CASE_FILE_EXTENSION),
    ("rules", ohl_clearance::rules::RULE_FILE_EXTENSION),
    (
        "galloping",
        ohl_clearance::galloping::GALLOPING_FILE_EXTENSION,
    ),
    ("ambient", ohl_thermal::ambient::AMBIENT_FILE_EXTENSION),
    ("costs", ohl_bom::cost::COST_FILE_EXTENSION),
    ("poles", ohl_structures_fe::pole::POLE_FILE_EXTENSION),
    ("femodels", ohl_structures_fe::model::MODEL_FILE_EXTENSION),
    ("sections", ohl_sections::SECTION_FILE_EXTENSION),
    ("bolts", ohl_structures::bolts::BOLT_FILE_EXTENSION),
    (
        ohl_electrical::field_plan::KIND,
        ohl_electrical::field_plan::EXTENSION,
    ),
    (ohl_bom::parts::KIND, ohl_bom::parts::PARTS_FILE_EXTENSION),
    ("loads", "csv"),
    (PLUGIN_PARAMETERS, "toml"),
    (
        FOUNDATIONS,
        ohl_foundation_model::foundation::FOUNDATION_FILE_EXTENSION,
    ),
    (GROUNDS, ohl_foundation_model::ground::GROUND_FILE_EXTENSION),
    (
        FOUNDATION_PARTS,
        ohl_foundation_model::parts::PARTS_FILE_EXTENSION,
    ),
];

/// The library kind of the foundation types.
pub const FOUNDATIONS: &str = ohl_session::country::FOUNDATION_KINDS[0];

/// The library kind of the grounds.
pub const GROUNDS: &str = ohl_session::country::FOUNDATION_KINDS[1];

/// The library kind of what the foundations name entries of: concretes,
/// reinforcing steels, micropiles, anchor bolts.
pub const FOUNDATION_PARTS: &str = ohl_session::country::FOUNDATION_KINDS[2];

/// The library kind of the plugins' parameter files.
pub const PLUGIN_PARAMETERS: &str = "plugin-parameters";

/// The folder of library `kind` in the working folder and in an export:
/// poles, structure models and typed structure loads go next to the
/// structure types that name them, bolt libraries into `Bolts/` beside
/// them (where a structure's bolts are read), the plugins' parameter files
/// into `Plugins/`, the foundations into `Foundations/`, the grounds into
/// `Grounds/`, the foundation parts into `FoundationParts/`.
pub fn library_folder(kind: &str) -> &str {
    match kind {
        "poles" | "femodels" | "loads" => "structures",
        "bolts" => "structures/Bolts",
        PLUGIN_PARAMETERS => "structures/Plugins",
        FOUNDATIONS => "structures/Foundations",
        GROUNDS => "structures/Grounds",
        FOUNDATION_PARTS => "structures/FoundationParts",
        _ => kind,
    }
}

/// The files of library `kind` (extension `extension`) at `at`: for
/// `loads` only the `*.loads.csv` files and the made load cases.
pub(crate) fn kind_files(at: &Path, kind: &str, extension: &str) -> Vec<PathBuf> {
    let mut files = files_at(at, extension);
    if kind == "loads" {
        let ends = |f: &PathBuf, with: &str| {
            f.file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(with))
        };
        files.retain(|f| ends(f, ".loads.csv"));
        let mut made = files_at(at, "toml");
        made.retain(|f| ends(f, ohl_structure_loads::MADE_CASES_SUFFIX));
        files.append(&mut made);
    }
    files
}

/// Where the working copies of projects' libraries go
/// ([`crate::library_copies`]: how long they stay).
pub fn libraries_root() -> PathBuf {
    crate::library_copies::root().to_path_buf()
}

/// The working folder of a project's libraries (one per project and
/// process): the model reads them there; the project holds them.
pub fn library_workdir(file: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let canon = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    canon.hash(&mut h);
    let stem = file
        .file_stem()
        .map_or("project".into(), |s| s.to_string_lossy().into_owned());
    crate::library_copies::root_for(file).join(format!(
        "{stem}-{:012x}-{}",
        h.finish() & 0xffff_ffff_ffff,
        std::process::id()
    ))
}

/// Files of `extension` at `at` (a file, or the files of a directory).
fn files_at(at: &Path, extension: &str) -> Vec<PathBuf> {
    if at.is_file() {
        return vec![at.to_path_buf()];
    }
    files_with_extension(at, extension)
}

/// The project's libraries: each kind the project does not hold yet is
/// copied into it from where the model would read it (given, next to the
/// project, or the default folders); one given on the command line
/// replaces the project's. Then they are written to a working folder and
/// `sources` points there. Without the right to change the project, the
/// libraries it lacks are read from their files as before.
/// A weather case file's text without the wind side of its cases
/// (`wind_from`, a display choice since), `None` when it has none.
pub fn without_wind_side(text: &str) -> Option<String> {
    let mut doc: toml_edit::DocumentMut = text.parse().ok()?;
    let mut changed = false;
    if let Some(cases) = doc.get_mut("case").and_then(|c| c.as_array_of_tables_mut()) {
        for case in cases.iter_mut() {
            changed |= case.remove("wind_from").is_some();
        }
    }
    changed.then(|| doc.to_string())
}

/// The project line's libraries as working copies (files the readers
/// take, `sources` pointed at them); `import`: when the project opens,
/// files given or next to it copied into the project first (not into a
/// joined copy: [`Sources::joined`]).
fn project_libraries(
    sources: &mut Sources,
    session: &mut ohl_session::Session,
    import: bool,
    log: &mut dyn FnMut(String),
) -> Result<(PathBuf, crate::library_copies::Known), String> {
    let user = sources.user.clone().unwrap_or_else(crate::files::user);
    // The weather file used last, when none is given and it may be read
    // ([`remembered_weather`]; else [`load`] says so).
    let remembered = session.setting(WEATHER_SETTING).ok().flatten();
    let own = session
        .setting(OWN_LIBRARIES_SETTING)
        .ok()
        .flatten()
        .is_some();
    crate::library_copies::claim(&crate::library_copies::root_for(&sources.file));
    let work = library_workdir(&sources.file);
    let _ = std::fs::remove_dir_all(&work);
    ohl_structure_edit::working_copy::mark(&work)
        .map_err(|e| format!("{}: {e}", work.display()))?;
    let mut known = crate::library_copies::Known::default();
    // Poles and structure models: from the structure types' folder (before
    // it points to the working copies).
    let (structures_given, structures_from) =
        (sources.structures.is_some(), structures_dir(sources));
    for (kind, ext) in PROJECT_LIBRARIES {
        let given = match kind {
            "cables" => sources.library.is_some(),
            "structures" => sources.structures.is_some(),
            "insulators" => sources.insulators.is_some(),
            "loadcases" => sources.load_cases.is_some(),
            "weather" => sources.weather.is_some(),
            "poles" | "femodels" | "loads" | "bolts" | PLUGIN_PARAMETERS | FOUNDATIONS
            | GROUNDS | FOUNDATION_PARTS => structures_given,
            _ => false,
        };
        let stored = session.library_files(kind).map_err(|e| e.to_string())?;
        let mut kept_in_files = false;
        if import && !sources.joined && !own && (stored.is_empty() || given) {
            // Files given, or next to the project: never the libraries
            // shipped with the program (a new project starts empty).
            let own =
                |p: PathBuf, shipped: &str| (given || p != shipped_library(shipped)).then_some(p);
            let from: Option<PathBuf> = match kind {
                "cables" => own(library_path(sources), "cables"),
                "structures" => own(structures_dir(sources), "structures"),
                "insulators" => own(insulators_dir(sources), "insulators"),
                "loadcases" => sources.load_cases.clone().or_else(|| {
                    files_at(&model_dir(sources), ohl_loads::LOAD_CASE_FILE_EXTENSION)
                        .into_iter()
                        .next()
                }),
                "weather" => sources.weather.clone().or_else(|| {
                    let named = remembered.as_deref()?;
                    remembered_weather(&sources.file, named).ok()
                }),
                "poles" | "femodels" | "loads" => own(structures_from.clone(), "structures"),
                // The `Bolts/` folder beside the structure types.
                "bolts" => own(structures_from.clone(), "structures")
                    .map(|d| d.join(ohl_structures::bolts::BOLTS_FOLDER)),
                PLUGIN_PARAMETERS => own(structures_from.clone(), "structures")
                    .map(|d| d.join(ohl_structure_link::plugin_check::BESIDE)),
                FOUNDATIONS => {
                    own(structures_from.clone(), "structures").map(|d| d.join("Foundations"))
                }
                GROUNDS => own(structures_from.clone(), "structures").map(|d| d.join("Grounds")),
                FOUNDATION_PARTS => own(structures_from.clone(), "structures")
                    .map(|d| d.join(ohl_foundation_model::parts::PARTS_FOLDER)),
                // The `Sections/` folder next to the project, else the
                // files next to it.
                "sections" => own(sections_dir(sources), "sections"),
                // Clearance rules, galloping, ambient cases, unit costs:
                // the files next to the project (none are shipped).
                _ => Some(model_dir(sources)),
            };
            let files = from
                .as_deref()
                .map(|f| kind_files(f, kind, ext))
                .unwrap_or_default();
            if !files.is_empty() {
                // One log entry, not undone by Undo (the program's doing).
                let mut copy = || -> Result<(), String> {
                    let mut changes = Vec::new();
                    // Given: replaces the project's (weather: adds a file).
                    if given && kind != "weather" && kind != "loadcases" {
                        for (name, _) in &stored {
                            changes.push((kind.to_owned(), name.clone(), None));
                        }
                    }
                    for f in &files {
                        let text = std::fs::read_to_string(f)
                            .map_err(|e| format!("{}: {e}", f.display()))?;
                        let name = f.file_name().map(|n| n.to_string_lossy().into_owned());
                        let name = name.unwrap_or_default();
                        changes.retain(|(_, n, _)| *n != name);
                        changes.push((kind.to_owned(), name, Some(text)));
                    }
                    session
                        .keep_library_files(&user, &changes)
                        .map_err(|e| e.to_string())
                };
                match copy() {
                    Ok(()) => log(format!(
                        "{kind}: {} file(s) copied into the project from {}",
                        files.len(),
                        from.as_deref().unwrap_or(Path::new("")).display()
                    )),
                    Err(e) => {
                        log(format!("{kind}: read from its files ({e})"));
                        kept_in_files = true;
                    }
                }
            }
        }
        if kept_in_files {
            known.read_elsewhere(kind);
            continue;
        }
        let mut stored = session.library_files(kind).map_err(|e| e.to_string())?;
        // C3's question 16: the routes' own entries, each in a file of its
        // own under its qualified id, read with the model's files (not
        // listed as files of the library windows: [`crate::library`]).
        let route_files: Vec<(String, String)> = session
            .engine_library_files(kind)
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|f| !stored.contains(f))
            .collect();
        if stored.is_empty() {
            // Its own empty library (saved files go into the project).
            if matches!(kind, "cables" | "structures" | "insulators") {
                let dir = known.folder(&work, kind)?;
                match kind {
                    "cables" => sources.library = Some(dir),
                    "structures" => sources.structures = Some(dir),
                    _ => sources.insulators = Some(dir),
                }
            } else if matches!(kind, "weather" | "loadcases") {
                if own {
                    // None of its own yet: not those of another project.
                    match kind {
                        "weather" => sources.weather = None,
                        _ => sources.load_cases = None,
                    }
                }
            } else {
                // Its own empty folder: none read from next to the project.
                let dir = known.folder(&work, kind)?;
                if kind == ohl_bom::parts::KIND {
                    // The parts library's page saves its new files there.
                    sources.parts = Some(dir);
                }
            }
            continue;
        }
        // Weather case files of earlier versions gave the wind side: now a
        // display choice. Converted when the project opens (kept as an
        // edit of the library file when this user may edit; in a joined
        // copy only read so).
        if kind == "weather" {
            for (name, text) in &mut stored {
                if let Some(converted) = without_wind_side(text) {
                    if sources.joined {
                        *text = converted;
                        continue;
                    }
                    match session.keep_library_files(
                        &user,
                        &[(kind.to_owned(), name.clone(), Some(converted.clone()))],
                    ) {
                        Ok(()) => log(format!(
                            "weather cases {name}: the wind side removed (a case without a \
                             direction is drawn from the right)"
                        )),
                        Err(e) => log(format!("weather cases {name}: not converted ({e})")),
                    }
                    *text = converted;
                }
            }
        }
        let dir = known.folder(&work, kind)?;
        for (name, text) in stored.iter().chain(&route_files) {
            if !ohl_session::safe_file_name(name) {
                return Err(format!("library file \"{name}\": not a plain file name"));
            }
            let at = dir.join(name);
            std::fs::write(&at, text).map_err(|e| format!("{name}: {e}"))?;
            known.as_kept(&at);
        }
        match kind {
            "cables" => sources.library = Some(dir),
            "structures" => sources.structures = Some(dir),
            "insulators" => sources.insulators = Some(dir),
            "loadcases" => {
                let wanted = sources
                    .load_cases
                    .as_deref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned());
                let name = wanted
                    .filter(|n| stored.iter().any(|(s, _)| s == n))
                    .unwrap_or_else(|| stored[0].0.clone());
                sources.load_cases = Some(dir.join(name));
            }
            "weather" => {
                // The file given, else the one used last, else the first.
                let wanted = sources
                    .weather
                    .as_deref()
                    .or(remembered.as_deref().map(Path::new))
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned());
                let name = wanted
                    .filter(|n| stored.iter().any(|(s, _)| s == n))
                    .unwrap_or_else(|| stored[0].0.clone());
                sources.weather = Some(dir.join(name));
            }
            k if k == ohl_bom::parts::KIND => sources.parts = Some(dir),
            // Read from the working folder ([`Model::project_files`]).
            _ => {}
        }
        log(format!("{kind}: {} file(s) from the project", stored.len()));
    }
    crate::library_copies::in_step(&work, std::time::SystemTime::now());
    Ok((work, known))
}

/// What the routes worked on hold (Versions › Working on…).
#[derive(Debug, Clone, Default)]
pub struct Scope {
    /// Structures on it.
    pub structures: std::collections::BTreeSet<String>,
    /// Sections on it.
    pub sections: std::collections::BTreeSet<String>,
    /// Jumpers on it.
    pub jumpers: std::collections::BTreeSet<String>,
}

impl Scope {
    /// Whether `sel` is on the routes worked on: a structure's and its
    /// points' by the structure, a span's by its section, a jumper's, a
    /// spacer's by either of its sections; anything else (an alignment
    /// point, a LiDAR or survey point) is.
    pub fn holds(&self, line: &ohl_line::Line, sel: &crate::selection::Selection) -> bool {
        use crate::selection::Selection as S;
        match sel {
            S::Structure(id)
            | S::Attachment { structure: id, .. }
            | S::String { structure: id, .. }
            | S::Point { structure: id, .. } => self.structures.contains(id),
            S::Span { section: id, .. }
            | S::SpanPoint { section: id, .. }
            | S::Spread { section: id, .. } => self.sections.contains(id),
            S::Jumper(id) | S::JumperPoint { jumper: id, .. } => self.jumpers.contains(id),
            S::Spacer(id) => line.spacers.iter().find(|x| &x.id == id).is_some_and(|x| {
                self.sections.contains(&x.a.section) || self.sections.contains(&x.b.section)
            }),
            S::None | S::AlignmentPoint { .. } | S::LidarPoint(_) | S::SurveyPoint(_) => true,
        }
    }
}

/// What a result run with routes worked on says of them first (O17 phase
/// W: "a result says the routes it covers"): "Working on route A: 12 of 120
/// sections — WHAT"; none: every route worked on.
pub fn worked_note(model: &Model, what: &str) -> Option<String> {
    let words = model.work_routes_words()?;
    let scope = model.scope()?;
    Some(format!(
        "Working on {words}: {} of {} sections and {} of {} structures — {what}",
        scope.sections.len(),
        model.line.sections.len(),
        scope.structures.len(),
        model.line.structures.len()
    ))
}

/// The routes each structure, section and jumper of the line is on
/// ([`ohl_line::Line::structure_routes`], [`ohl_line::Line::wire_routes`]).
#[derive(Debug, Default)]
pub struct RoutesOf {
    /// By structure.
    pub structures: std::collections::BTreeMap<String, Vec<String>>,
    /// By section.
    pub sections: std::collections::BTreeMap<String, Vec<String>>,
    /// By jumper.
    pub jumpers: std::collections::BTreeMap<String, Vec<String>>,
}

impl RoutesOf {
    /// Those of `line`.
    pub fn of(line: &Line) -> Self {
        // (The structures' found once: [`ohl_line::Line::wire_routes`]
        // finds them again, half the time on a country network.)
        let structures = line.structure_routes();
        let union = |ids: &mut dyn Iterator<Item = &str>| {
            let mut r: Vec<String> = ids
                .flat_map(|id| structures.get(id).into_iter().flatten().cloned())
                .collect();
            r.sort();
            r.dedup();
            r
        };
        let sections = line
            .sections
            .iter()
            .map(|s| {
                let on = union(&mut s.points.iter().map(|p| p.structure.as_str()));
                (s.id.clone(), on)
            })
            .collect();
        let jumpers = line
            .jumpers
            .iter()
            .map(|j| {
                let mut at = line.end_structures(&j.from);
                at.extend(line.end_structures(&j.to));
                (j.id.clone(), union(&mut at.iter().map(String::as_str)))
            })
            .collect();
        Self {
            sections,
            jumpers,
            structures,
        }
    }

    /// What the routes `worked` hold: an object on several routes is in it
    /// when one of them is among them (a junction tower in both).
    pub fn scope(&self, worked: &std::collections::BTreeSet<String>) -> Scope {
        let on = |of: &std::collections::BTreeMap<String, Vec<String>>| {
            of.iter()
                .filter(|(_, rs)| rs.iter().any(|r| worked.contains(r)))
                .map(|(id, _)| id.clone())
                .collect()
        };
        Scope {
            structures: on(&self.structures),
            sections: on(&self.sections),
            jumpers: on(&self.jumpers),
        }
    }
}

/// What a model keeps of what is asked every frame (decided 2026-11-10),
/// each by its own key ([`crate::kept::Kept`]). A new model starts with
/// nothing kept.
#[derive(Debug, Default)]
pub struct ModelKept {
    /// The weather case file's groups, by the file's path and the
    /// libraries' revision ([`crate::case_groups::groups_shared`]).
    pub case_groups: crate::case_groups::KeptGroups,
    /// The line's alignment views, by the line's version
    /// ([`Model::alignment_views`]).
    alignment_views: crate::kept::Kept<u64, std::sync::Arc<[ohl_line::route::AlignmentView]>>,
    /// The voltages of the line's sections, by the line's version
    /// ([`Model::line_voltages`]).
    line_voltages: crate::kept::Kept<u64, std::sync::Arc<[f64]>>,
    /// The line's objects as the windows list them, those of the routes
    /// worked on first ([`Model::object_rows`]).
    pub object_rows: crate::object_list::KeptRows,
    /// The same as the checks' scope menus take it, by the same
    /// ([`crate::check_ui::RouteOn::of`]).
    pub route_on: crate::kept::Kept<
        (u64, std::collections::BTreeSet<String>),
        Option<std::sync::Arc<crate::check_ui::RouteOn>>,
    >,
    /// The height each structure's name is written at, by the line's
    /// version ([`crate::annotations::structure_tops`]).
    pub structure_tops: crate::kept::Kept<u64, std::sync::Arc<[f64]>>,
    /// What each structure reaches but its strings as solved, by the
    /// line's version ([`crate::scene::Structures::new`]; 2026-12-19: made
    /// anew at each route ticked, with [`Self::body_reach`] 0.3–1.6 s on a
    /// country network with the masts' outlines).
    pub structure_reach: crate::kept::Kept<u64, std::sync::Arc<[ohl_render::Bounds]>>,
    /// How far each drawn body reaches from its type's origin, by the
    /// bodies drawn ([`crate::scene::Structures::new`]; 2026-12-19: each of
    /// the types' bodies walked again at each route ticked).
    pub body_reach: crate::kept::Kept<
        crate::kept::Same<ohl_structures_fe::drawn::Bodies>,
        std::sync::Arc<std::sync::Mutex<crate::scene::BodyReach>>,
    >,
    /// The alignments draped on the ground drawn, by the line's version
    /// and the ground drawn ([`crate::scene::Draped`]).
    pub alignments_draped: crate::kept::Kept<(u64, usize), std::sync::Arc<crate::scene::Draped>>,
    /// The members' box of each drawn body for what can be clicked, by
    /// the bodies drawn ([`crate::selection::BodyBoxes`]; 2026-12-19: each
    /// of the types' bodies gone through again whenever it was made).
    pub body_boxes: crate::kept::Kept<
        crate::kept::Same<ohl_structures_fe::drawn::Bodies>,
        std::sync::Arc<std::sync::Mutex<crate::selection::BodyBoxes>>,
    >,
    /// The project's foundations and grounds as read, by their texts
    /// ([`Model::foundations_read`]).
    foundations_read: crate::kept::Kept<u64, std::sync::Arc<crate::stands_on::Library>>,
    /// The versions of their types the structures read, by the line's
    /// version and the libraries' revision ([`Model::type_versions`]).
    type_versions:
        crate::kept::Kept<(u64, u64), std::sync::Arc<ohl_loads::route_types::TypeVersions>>,
    /// The rigid links drawn, by the line's version and the libraries'
    /// revision ([`crate::link_tool::drawn_links`]).
    pub rigid_links: crate::kept::Kept<(u64, u64), std::sync::Arc<[crate::link_tool::DrawnLink]>>,
    /// The line's systems and circuits as the profile draws them, by the
    /// line's version ([`crate::profile`]; 2026-12-19: worked out from the
    /// whole line for every drawing of a route).
    pub profile_electrical: crate::kept::Kept<u64, std::sync::Arc<ohl_drawing::Electrical>>,
    /// Where the strings are drawn, by weather case
    /// ([`crate::selection::string_pieces`]).
    pub string_pieces: crate::selection::KeptPieces,
    /// The weather cases the sections are drawn in
    /// ([`Model::sections_drawn`]).
    sections_drawn: crate::kept::Kept<SectionsDrawnKey, std::sync::Arc<SectionsDrawn>>,
    /// What can be clicked in a case, by what it is made from
    /// ([`crate::selection::pick_set`]; decided 2026-11-14: made again at
    /// every pointer move for the snap marker).
    pub pick_set:
        crate::kept::Kept<crate::selection::PickKey, std::sync::Arc<crate::selection::PickSet>>,
    /// The selected structure's legs as Properties lists them
    /// ([`crate::properties`]), by the line's version, the bodies, the
    /// structure, the ground and the reveals (2026-12-18: worked out in
    /// every frame, 9 ms of each with a lattice tower selected).
    pub legs: crate::properties::KeptLegs,
    /// The ground under the selected structure, by its place and the ground
    /// ([`crate::properties`]).
    pub ground_under: crate::properties::KeptGround,
    /// The parameters each jumper hangs under, by the line's version
    /// ([`Model::jumper_defaults`]).
    pub jumper_sets: crate::jumper_defaults::KeptJumperSets,
    /// What solves the line's sections together, by the line's version
    /// ([`crate::worked_part::Joined`]).
    pub worked_joined: crate::kept::Kept<u64, std::sync::Arc<crate::worked_part::Joined>>,
    /// The line's lookups kept between the display's scopes, by the
    /// line's version and address ([`Model::line_indexed`]).
    pub lookups: crate::kept::Kept<(u64, usize), ohl_line::lookups::KeptLookups>,
    /// An offline working set's neighbours, by the file's path
    /// ([`Model::offline_neighbours`]: read once, they never change in the
    /// file).
    pub offline_neighbours: crate::kept::Kept<
        std::path::PathBuf,
        std::sync::Arc<Result<crate::offline_neighbours::Neighbours, String>>,
    >,
    /// The reference fingerprint's structures' part, by the libraries'
    /// revision ([`Model::reference_part`]: the model files and poles read
    /// once per reading of the libraries and when one changed on the
    /// disk, not at every edit).
    pub reference_part: ReferencePart,
    /// The sections' display cases as indices of the weather cases, by
    /// the line's version and the number of cases
    /// ([`Model::display_cases`]).
    display_cases: crate::kept::Kept<(u64, usize), std::sync::Arc<DisplayCases>>,
    /// What the routes worked on hold, by the line's version and the
    /// routes ([`Model::scope_kept`]).
    scope: crate::kept::Kept<(u64, std::collections::BTreeSet<String>), std::sync::Arc<Scope>>,
    /// The part of the line the display solves for the routes worked on,
    /// by the line's version and the routes ([`Model::worked_part`]).
    worked_part: crate::kept::Kept<
        (u64, std::collections::BTreeSet<String>),
        Option<std::sync::Arc<crate::worked_part::WorkedPart>>,
    >,
    /// The sections not worked on as drawn, by the line's version, the
    /// routes, the libraries' revision and whether they are solved by the
    /// view ([`Model::not_calculated`]).
    not_calculated: crate::kept::Kept<
        (u64, std::collections::BTreeSet<String>, u64, bool),
        std::sync::Arc<crate::worked_part::NotCalculatedById>,
    >,
    /// Those of them drawn ([`Model::not_calculated_shown`]).
    not_calculated_shown: crate::kept::Kept<
        NotCalculatedKey,
        std::sync::Arc<Vec<std::sync::Arc<crate::worked_part::NotCalculated>>>,
    >,
    /// The sections with conditions of their own, by the line's version
    /// and the number of cases ([`Model::has_own_conditions`]).
    pub own_sections:
        crate::kept::Kept<(u64, usize), std::sync::Arc<std::collections::BTreeSet<String>>>,
    /// The wires' colours, line codes and directions, by the line's
    /// version and the colouring ([`Model::wire_styles`]; O17 phase W's
    /// question 27, decided 2026-12-10: made for every drawing of the
    /// wires before, seconds on a large line).
    wire_styles: crate::kept::Kept<
        (u64, crate::wire_style::Coloring),
        std::sync::Arc<crate::wire_style::Styles>,
    >,
    /// What Properties says of the object selected that takes the whole
    /// line to find, by the line's version ([`Model::panel_facts`]).
    panel_facts: crate::kept::Kept<u64, std::sync::Arc<PanelFacts>>,
    /// The line's index when the one kept between edits is not in step,
    /// by the line's version ([`Model::line_index`]).
    line_index: crate::kept::Kept<u64, std::sync::Arc<ohl_line::index::LineIndex>>,
}

impl ModelKept {
    /// The wires' colours of line version `before`, whatever they are
    /// coloured by, those of `now` too ([`Model::carry_through_preview`]).
    fn carry_styles(&self, before: u64, now: u64) {
        use crate::wire_style::Coloring;
        for coloring in [Coloring::Circuits, Coloring::Systems] {
            self.wire_styles
                .carry(&(before, coloring), (now, coloring), |s| s);
        }
    }
}

/// What the Properties panel says of the object selected that takes the
/// whole line to find: each worked out when first asked, kept while the
/// line stays (2026-12-17: in every frame before, 15 ms with a structure
/// selected and 49 ms with a span on a country network).
#[derive(Debug, Default)]
pub struct PanelFacts {
    case_sets: std::sync::OnceLock<ohl_line::CaseSets>,
    phases: std::sync::OnceLock<std::collections::BTreeMap<String, Option<(usize, usize)>>>,
    wires_at: std::sync::OnceLock<std::collections::HashMap<String, WiresAt>>,
    section_wires: std::sync::Mutex<std::collections::HashMap<String, Option<String>>>,
    string_values: std::sync::OnceLock<Vec<String>>,
}

/// The spans and jumpers at a structure ([`PanelFacts::wires_at`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiresAt {
    /// (section, span), in the line's order.
    pub spans: Vec<(usize, usize)>,
    /// The jumpers, in the line's order.
    pub jumpers: Vec<usize>,
}

impl PanelFacts {
    /// The load cases each structure takes ([`Line::case_sets`]).
    pub fn case_sets(&self, line: &Line) -> &ohl_line::CaseSets {
        self.case_sets.get_or_init(|| line.case_sets())
    }

    /// Each section's system and phase ([`Line::section_phases`]; none
    /// where they contradict each other).
    pub fn phases(
        &self,
        line: &Line,
    ) -> &std::collections::BTreeMap<String, Option<(usize, usize)>> {
        self.phases
            .get_or_init(|| line.section_phases().unwrap_or_default())
    }

    /// The spans ending at structure `id` and the jumpers with a point on
    /// it.
    pub fn wires_at(&self, line: &Line, id: &str) -> WiresAt {
        self.wires_at
            .get_or_init(|| {
                let mut out = std::collections::HashMap::<String, WiresAt>::new();
                for (k, s) in line.sections.iter().enumerate() {
                    for (span, w) in s.points.windows(2).enumerate() {
                        let (a, b) = (&w[0].structure, &w[1].structure);
                        out.entry(a.clone()).or_default().spans.push((k, span));
                        if a != b {
                            out.entry(b.clone()).or_default().spans.push((k, span));
                        }
                    }
                }
                for (k, j) in line.jumpers.iter().enumerate() {
                    for p in j.points() {
                        let at = out.entry(p.structure.clone()).or_default();
                        if at.jumpers.last() != Some(&k) {
                            at.jumpers.push(k);
                        }
                    }
                }
                out
            })
            .get(id)
            .cloned()
            .unwrap_or_default()
    }

    /// The strings computed without a weight or a wind area
    /// ([`ohl_clearance::solve_notes::strings_without_values`]).
    pub fn strings_without_values(&self, line: &Line) -> &[String] {
        self.string_values
            .get_or_init(|| ohl_clearance::solve_notes::strings_without_values(line))
    }

    /// Section `id`'s wire as its route's library set reads it
    /// ([`Line::section_wire`]).
    pub fn section_wire(&self, line: &Line, id: &str) -> Option<String> {
        let mut kept = self
            .section_wires
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.entry(id.to_owned())
            .or_insert_with(|| line.section_wire(id))
            .clone()
    }
}

/// The weather cases the sections are drawn in ([`Model::sections_drawn`]).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SectionsDrawn {
    /// Each section's first ([`Model::section_case`]), in line order.
    pub first: Vec<usize>,
    /// Every case a section is drawn in.
    pub cases: std::collections::BTreeSet<usize>,
}

/// What [`SectionsDrawn`] is made from: all [`Model::section_cases`]
/// reads.
#[derive(Debug, PartialEq)]
struct SectionsDrawnKey {
    line: u64,
    cases: usize,
    case: usize,
    per_section: bool,
    shown: Vec<usize>,
    stand_in: bool,
    result: Option<(usize, Vec<String>)>,
}

/// What the sections drawn as not calculated are kept by
/// ([`Model::not_calculated_shown`]).
#[derive(Debug, PartialEq)]
struct NotCalculatedKey {
    line: u64,
    routes: std::collections::BTreeSet<String>,
    libraries: u64,
    by_view: bool,
    case: usize,
    shown: Vec<usize>,
    per_section: bool,
    /// Each case's solution and whether it is of the whole line.
    solved: Vec<(u64, bool)>,
    result: Option<usize>,
}

/// The sections' display cases as indices of the model's weather cases
/// (section id → indices, the first first; names not among the cases left
/// out: [`Model::display_unknown`]).
pub type DisplayCases = std::collections::BTreeMap<String, Vec<usize>>;

/// The reference fingerprint's structures' part with the libraries'
/// revision it was kept for ([`ModelKept::reference_part`]).
pub type ReferencePart = std::sync::Mutex<(u64, ohl_loads::reference::StructuresPart)>;

/// `kept`'s structures' part, forgotten first when it was kept for
/// another revision of the libraries than `revision`.
pub fn reference_part_for(
    kept: &ReferencePart,
    revision: u64,
) -> std::sync::MutexGuard<'_, (u64, ohl_loads::reference::StructuresPart)> {
    let mut part = kept
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if part.0 != revision {
        *part = (revision, Default::default());
    }
    part
}

#[cfg(test)]
thread_local! {
    /// How often this thread worked out a line's alignment views for
    /// [`Model::alignment_views`].
    pub(crate) static ALIGNMENT_VIEWS_MADE: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
    /// The same for [`Model::line_voltages`].
    pub(crate) static LINE_VOLTAGES_MADE: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

impl Model {
    /// The reference fingerprint's structures' part kept for the libraries
    /// as read ([`crate::structure_reference::check`]): forgotten whenever
    /// a library is read again or written (the libraries' revision).
    pub fn reference_part(
        &self,
    ) -> std::sync::MutexGuard<'_, (u64, ohl_loads::reference::StructuresPart)> {
        reference_part_for(&self.kept.reference_part, self.revisions.libraries)
    }

    /// The routes of the line's structures, sections and jumpers, worked
    /// out once per version of the line (the panels ask every frame).
    pub fn routes_of(&self) -> std::sync::Arc<RoutesOf> {
        if let Ok(m) = self.routes_cache.lock()
            && let Some((v, r)) = m.as_ref()
            && *v == self.line_version
        {
            return r.clone();
        }
        let r = std::sync::Arc::new(RoutesOf::of(&self.line));
        if let Ok(mut m) = self.routes_cache.lock() {
            *m = Some((self.line_version, r.clone()));
        }
        r
    }

    /// What Properties says of the object selected that takes the whole
    /// line to find ([`PanelFacts`]), kept by the line's version.
    pub fn panel_facts(&self) -> std::sync::Arc<PanelFacts> {
        self.kept
            .panel_facts
            .get(self.line_version, std::sync::Arc::default)
    }

    /// The sections' display cases as indices of the weather cases (the
    /// names saved with the line, [`ohl_line::Section::display_cases`];
    /// decided 2026-12-06), kept by the line's version and the number of
    /// cases (a merge or a new weather case file changes the line's
    /// version too).
    pub fn display_cases(&self) -> std::sync::Arc<DisplayCases> {
        self.kept
            .display_cases
            .get((self.line_version, self.cases.len()), || {
                std::sync::Arc::new(
                    self.line
                        .sections
                        .iter()
                        .filter_map(|s| {
                            let ks: Vec<usize> = s
                                .display_cases
                                .iter()
                                .filter_map(|n| self.cases.iter().position(|c| c.case.name == *n))
                                .collect();
                            (!ks.is_empty()).then(|| (s.id.clone(), ks))
                        })
                        .collect(),
                )
            })
    }

    /// Section `id`'s display settings (saved with the line, decided
    /// 2026-12-06): its display cases by name and its display temperature
    /// (°C), as one logged, undoable command — on a model without a
    /// project to edit, on its line in memory only (gone when the line is
    /// read again). What was done, or why not. (The Sections table edits
    /// them through the section's editor; this is the tests' way.)
    #[cfg(test)]
    pub fn set_display(
        &mut self,
        id: &str,
        cases: Vec<String>,
        temperature: Option<f64>,
    ) -> Result<String, String> {
        if self.can_edit().is_ok() {
            let mut s = self
                .stored_line()
                .and_then(|l| l.sections.iter().find(|s| s.id == id))
                .ok_or_else(|| format!("no section {id}"))?
                .clone();
            s.display_cases = cases;
            s.display_temperature_c = temperature;
            let value = serde_json::to_value(&s).map_err(|e| e.to_string())?;
            return self
                .apply(
                    &format!("section {id}: display settings"),
                    ohl_session::Command::Put {
                        kind: ohl_session::Kind::Section,
                        id: id.to_owned(),
                        value,
                        ord: None,
                    },
                )
                .map_err(|e| e.to_string());
        }
        let s = self
            .line
            .sections
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("no section {id}"))?;
        s.display_cases = cases;
        s.display_temperature_c = temperature;
        self.line_version += 1;
        crate::structure_reference::recheck(self);
        Ok(format!(
            "section {id}: display settings (in memory: no project to edit)"
        ))
    }

    /// [`Model::set_display`] by the weather cases' indices (one out of
    /// range: a name that is none of them), no display temperature.
    #[cfg(test)]
    pub fn display_at(&mut self, id: &str, ks: &[usize]) {
        let names = ks
            .iter()
            .map(|&k| {
                self.cases
                    .get(k)
                    .map_or_else(|| format!("no case {k}"), |c| c.case.name.clone())
            })
            .collect();
        self.set_display(id, names, None).unwrap();
    }

    /// The sections' display case names not among the weather cases:
    /// (section, name), in the line's order — listed where they are used,
    /// nothing put in their place.
    pub fn display_unknown(&self) -> Vec<(String, String)> {
        self.line
            .sections
            .iter()
            .flat_map(|s| {
                s.display_cases
                    .iter()
                    .filter(|n| !self.cases.iter().any(|c| c.case.name == **n))
                    .map(|n| (s.id.clone(), n.clone()))
            })
            .collect()
    }

    /// The line's alignments with the structures on them
    /// ([`ohl_line::Line::alignment_views`]: every structure placed on
    /// every alignment by distance), worked out once per version of the
    /// line and shared (decided 2026-11-10: the profile, the plan, the
    /// cross-sections and the open Drawings, Plans and Spotting windows
    /// each worked them out on every frame).
    pub fn alignment_views(&self) -> std::sync::Arc<[ohl_line::route::AlignmentView]> {
        self.kept.alignment_views.get(self.line_version, || {
            #[cfg(test)]
            ALIGNMENT_VIEWS_MADE.with(|n| n.set(n.get() + 1));
            self.line.alignment_views().into()
        })
    }

    /// The nominal voltages of the line's sections, kV (0: earthed), lowest
    /// first ([`ohl_clearance::zone::line_voltages`]), worked out once per
    /// version of the line and shared (2026-12-27: the windows with rules
    /// by voltage followed every circuit of a country network on every
    /// frame).
    pub fn line_voltages(&self) -> std::sync::Arc<[f64]> {
        self.kept.line_voltages.get(self.line_version, || {
            #[cfg(test)]
            LINE_VOLTAGES_MADE.with(|n| n.set(n.get() + 1));
            ohl_clearance::zone::line_voltages(&self.line).into()
        })
    }

    /// The wires' styles of `line` coloured as `coloring` says
    /// ([`crate::wire_style::Styles::new`]): for the line worked on, made
    /// once per version of the line and colouring and shared; for another
    /// line (a project line shown), made now.
    pub fn wire_styles(
        &self,
        line: &ohl_line::Line,
        coloring: crate::wire_style::Coloring,
    ) -> std::sync::Arc<crate::wire_style::Styles> {
        if !std::ptr::eq(line, &*self.line) || crate::kept::searched() {
            return std::sync::Arc::new(crate::wire_style::Styles::new(line, coloring));
        }
        self.kept
            .wire_styles
            .get((self.line_version, coloring), || {
                std::sync::Arc::new(crate::wire_style::Styles::new(&self.line, coloring))
            })
    }

    /// The solution weather case `case` is drawn from, by its serial (0
    /// for none): another serial, another drawing of the case.
    pub fn drawn_serials(&self, case: usize) -> u64 {
        self.cases.get(case).map_or(0, |c| c.serial)
    }

    /// The routes worked on (Versions › Working on…); none: every route.
    pub fn working_on(&self) -> Option<&std::collections::BTreeSet<String>> {
        (!self.work_routes.is_empty()).then_some(&self.work_routes)
    }

    /// The one route worked on, when exactly one is (the profile's, a new
    /// alignment's).
    pub fn one_work_route(&self) -> Option<&str> {
        match self.work_routes.len() {
            1 => self.work_routes.first().map(String::as_str),
            _ => None,
        }
    }

    /// The routes worked on in words: "route A", "routes A, B"; none:
    /// every route.
    pub fn work_routes_words(&self) -> Option<String> {
        let rs = self.working_on()?;
        let list = rs.iter().map(String::as_str).collect::<Vec<_>>().join(", ");
        Some(if rs.len() == 1 {
            format!("route {list}")
        } else {
            format!("routes {list}")
        })
    }

    /// Sets the routes calculated (those of `routes` the line has; every
    /// route of the line, or none: every route); the routes edited stay
    /// ([`Model::tick_routes`] sets both): for the tests of what is
    /// calculated.
    #[cfg(test)]
    pub fn set_work_routes(&mut self, routes: std::collections::BTreeSet<String>) {
        let known: std::collections::BTreeSet<String> = routes
            .into_iter()
            .filter(|r| self.line.routes.iter().any(|x| &x.id == r))
            .collect();
        self.work_routes = if known.len() >= self.line.routes.len() {
            Default::default()
        } else {
            known
        };
        // The user's choice from now on, every route too (2026-12-16).
        self.every_route = self.work_routes.is_empty();
        self.routes_chosen_for_you = None;
        self.ticks_edit = false;
    }

    /// The part of the line the display solves ([`crate::worked_part`]):
    /// what the routes worked on need; none: the whole line — every route
    /// worked on, nearly all of it needed, or the lines on the ground
    /// drawn from the outermost conductor of every route (they need every
    /// section's wires, [`crate::ground_lines::Settings::reads_wires`]).
    /// Worked out once per version of the line and choice of routes.
    ///
    /// Expected cost: a pass over the line and a copy of the part, at an
    /// edit or a change of the routes (country model:
    /// docs/development/performance.md).
    pub fn worked_part(&self) -> Option<std::sync::Arc<crate::worked_part::WorkedPart>> {
        self.working_on()?;
        if self.ground_lines.reads_wires() {
            return None;
        }
        self.kept
            .worked_part
            .get((self.line_version, self.work_routes.clone()), || {
                self.worked_part_made()
            })
    }

    /// [`Model::worked_part`] made anew, not kept: what a copy of the
    /// model on another thread makes for routes about to be applied
    /// ([`crate::working_on`]), handed to the model by
    /// [`Model::worked_part_given`].
    pub fn worked_part_made(&self) -> Option<std::sync::Arc<crate::worked_part::WorkedPart>> {
        self.working_on()?;
        if self.ground_lines.reads_wires() {
            return None;
        }
        let _made = crate::perf::span("worked part made");
        let scope = {
            let _s = crate::perf::span("worked part: scope");
            self.scope()?
        };
        let index = {
            let _s = crate::perf::span("worked part: line index");
            self.line_index()
        };
        // What solves sections together, kept over the ticks.
        let joined = self.kept.worked_joined.get(self.line_version, || {
            let _joined = crate::perf::span("worked part: what is solved together");
            std::sync::Arc::new(crate::worked_part::Joined::of(&self.line, &index))
        });
        let _part = crate::perf::span("worked part: the exact sections, copied");
        let (sections, jumpers) = (&scope.sections, &scope.jumpers);
        crate::worked_part::WorkedPart::of_joined(&self.line, &index, sections, jumpers, &joined)
            .map(std::sync::Arc::new)
    }

    /// The worked part `part` made ([`Model::worked_part_made`]) for the
    /// line at version `version` and `routes`, kept for them: what
    /// [`Model::worked_part`] answers once they are worked on (a line
    /// changed since: not kept, made again then).
    pub fn worked_part_given(
        &self,
        version: u64,
        routes: std::collections::BTreeSet<String>,
        part: Option<std::sync::Arc<crate::worked_part::WorkedPart>>,
    ) {
        if version == self.line_version && !routes.is_empty() && !self.ground_lines.reads_wires() {
            self.kept.worked_part.put((version, routes), part);
        }
    }

    /// [`crate::worked_part::WorkedPart::of`] of the line for `scope`
    /// (`index`: the line's), with what solves its sections together kept
    /// by the line's version (2026-12-19: a check's run on a route of a
    /// country worked it out again, 330-380 ms at each Run).
    pub fn part_for(
        &self,
        index: &ohl_line::index::LineIndex,
        scope: &Scope,
    ) -> Option<crate::worked_part::WorkedPart> {
        let joined = self.kept.worked_joined.get(self.line_version, || {
            std::sync::Arc::new(crate::worked_part::Joined::of(&self.line, index))
        });
        let (sections, jumpers) = (&scope.sections, &scope.jumpers);
        crate::worked_part::WorkedPart::of_joined(&self.line, index, sections, jumpers, &joined)
    }

    /// Structure `id` is shown at another place while it is dragged
    /// ([`Model::preview_move`]; the line's version before it: `before`):
    /// what the routes and alignments hold and the wires' colours stay
    /// what they were, and the part solved for the routes worked on is the
    /// one of before with the structure where it is now (2026-12-17: all
    /// found again from the whole line at every step of a drag, seconds on
    /// a country network). Let go, or given up, they are found again from
    /// the line.
    pub(crate) fn carry_through_preview(&mut self, before: u64, id: &str) {
        let now = self.line_version;
        if let Ok(mut m) = self.routes_cache.lock()
            && let Some((v, _)) = m.as_mut()
            && *v == before
        {
            *v = now;
        }
        let on = self.work_routes.clone();
        let key = |v: u64| (v, on.clone());
        self.kept.scope.carry(&key(before), key(now), |s| s);
        self.kept.alignment_views.carry(&before, now, |v| v);
        self.kept.object_rows.carry(before, now);
        self.kept.route_on.carry(&key(before), key(now), |r| r);
        self.kept.carry_styles(before, now);
        let line = &self.line;
        self.kept.worked_part.carry(&key(before), key(now), |part| {
            let mut part = part?;
            let p = std::sync::Arc::make_mut(&mut part);
            p.line.reference_stale("a structure being moved");
            if let Some(s) = p.line.structures.iter_mut().find(|s| s.id == id)
                && let Some(now) = line.structure(id)
            {
                *s = now.clone();
            }
            Some(part)
        });
        // (Drawn from its stringing data between where its structures
        // stand: a section there not worked on is made again.)
        let part = self.worked_part();
        let libraries = self.revisions.libraries;
        // (On a large line every section is drawn so where it is not
        // solved: those there made again, the others kept.)
        if self.by_view() {
            let index = self.line_index();
            let (line, library) = (&self.line, &self.library);
            let drawn = |v: u64| (v, on.clone(), libraries, true);
            self.kept
                .not_calculated
                .carry(&drawn(before), drawn(now), |mut all| {
                    let by_id = std::sync::Arc::make_mut(&mut all);
                    for s in &line.sections {
                        if s.points.iter().any(|p| p.structure == id)
                            && let Some(d) = by_id.get_mut(&s.id)
                        {
                            *d = std::sync::Arc::new(crate::worked_part::NotCalculated::of(
                                line, &index, library, s, d.why,
                            ));
                        }
                    }
                    all
                });
            return;
        }
        let drawn = |v: u64| (v, on.clone(), libraries, false);
        if part.is_some_and(|part| {
            self.line.sections.iter().all(|s| {
                part.sections.contains(&s.id) || s.points.iter().all(|p| p.structure != id)
            })
        }) {
            self.kept
                .not_calculated
                .carry(&drawn(before), drawn(now), |d| d);
        }
    }

    /// Runs `f` with the line's lookups open ([`ohl_line::lookups`]),
    /// those of earlier scopes at this version of the line kept
    /// (2026-12-19: each scope of a country network's display gathered
    /// the ids of all its sections again): the same answers as fresh
    /// lookups, the line's version being stepped at every change of it.
    pub(crate) fn line_indexed<R>(&self, f: impl FnOnce() -> R) -> R {
        let at = std::ptr::from_ref::<Line>(&self.line) as usize;
        let kept = self.kept.lookups.get((self.line_version, at), || {
            ohl_line::lookups::KeptLookups::new(&self.line, self.line_version)
        });
        ohl_line::lookups::indexed_kept(&self.line, &kept, self.line_version, f)
    }

    /// The line's index: the one kept between edits when it is in step,
    /// else the session's when the line is its line resolved (the same
    /// objects in the same places: the same index; 2026-12-20, one index
    /// instead of two, 89 MB on a country), else one made for this version
    /// of the line and kept with it.
    pub(crate) fn line_index(&self) -> IndexOf<'_> {
        match self.kept_index().or_else(|| self.session_index()) {
            Some(i) => IndexOf::Kept(i),
            None => IndexOf::Made(self.kept.line_index.get(self.line_version, || {
                std::sync::Arc::new(ohl_line::index::LineIndex::of(&self.line))
            })),
        }
    }

    /// The session's reference index, when the line is the session's line
    /// resolved at this version (in step with it, nothing previewed) and
    /// the session has made it.
    pub(crate) fn session_index(&self) -> Option<&ohl_line::index::LineIndex> {
        if let Some((version, index)) = &self.session_index {
            return (*version == self.line_version).then_some(&**index);
        }
        self.session_in_step()?.line_index_made()
    }

    /// The session, when the line is its line resolved at this version
    /// (in step with it, nothing previewed).
    fn session_in_step(&self) -> Option<&ohl_session::Session> {
        let step = self.in_step.as_ref()?;
        let session = self.session()?;
        (step.version == self.line_version
            && step.previewed.is_empty()
            && !self.previewing
            && step.line == session.current_line())
        .then_some(session)
    }

    /// The session's reference index for a copy of the model
    /// ([`Model::shared_copy`]): shared, the session copying it before a
    /// change while the copy holds it.
    fn session_index_shared(&self) -> Option<(u64, std::sync::Arc<ohl_line::index::LineIndex>)> {
        if let Some(kept) = &self.session_index {
            return Some(kept.clone());
        }
        let index = self.session_in_step()?.line_index_shared()?;
        Some((self.line_version, index))
    }

    /// Lets go of the line's reference indexes the model holds (the one
    /// kept between edits, the one made for a version): for measuring
    /// what they hold only.
    #[cfg(test)]
    pub(crate) fn let_go_indexes_for_measuring(&mut self) -> (bool, bool) {
        let kept = self.in_step.as_mut().and_then(|s| s.index.take()).is_some();
        let made = self.kept.line_index.last().is_some();
        self.kept.line_index.forget();
        (kept, made)
    }

    /// The line's reference index kept between edits, when it is in step.
    pub(crate) fn kept_index(&self) -> Option<&ohl_line::index::LineIndex> {
        self.in_step
            .as_ref()
            .filter(|s| s.version == self.line_version)
            .and_then(|s| s.index.as_ref())
    }

    /// Whether the views need no solve in weather case `k`: solved whole,
    /// or for the routes worked on; on a large line, for what they show
    /// ([`crate::view_solves`]).
    pub fn drawn_up(&self, k: usize) -> bool {
        if self.by_view() {
            return self.view_up(k);
        }
        self.cases.get(k).is_some_and(|c| {
            c.solved_as_shown() || {
                let part = self.worked_part();
                part.is_some() && c.drawn_for(part.as_deref())
            }
        })
    }

    /// Whether section or jumper `id` has no answer in weather case `k`
    /// because its routes are not worked on — "not calculated", neither
    /// failed nor about to be solved by itself ([`Model::missing`]).
    pub fn not_worked(&self, id: &str, k: usize) -> bool {
        self.missing(id, k) == Some(crate::worked_part::Why::NotWorkedOn)
    }

    /// The sections not solved with the routes worked on, as drawn from
    /// their stringing data, by id ([`crate::worked_part::NotCalculated`]);
    /// empty: the whole line is solved. On a large line solved as the views
    /// show it ([`crate::view_solves`]): every section.
    pub fn not_calculated(&self) -> std::sync::Arc<crate::worked_part::NotCalculatedById> {
        use crate::worked_part::Why;
        let (part, by_view) = (self.worked_part(), self.by_view());
        if part.is_none() && !by_view {
            return Default::default();
        }
        let key = (
            self.line_version,
            self.work_routes.clone(),
            self.revisions.libraries,
            by_view,
        );
        let none = std::collections::BTreeSet::new();
        let solved = match &part {
            Some(p) if !by_view => &p.sections,
            _ => &none,
        };
        let why = |id: &str| match &part {
            Some(p) if !p.sections.contains(id) => Why::NotWorkedOn,
            _ => Why::NotYet,
        };
        // Those drawn for the routes worked on before, of the same line
        // and libraries: kept.
        let before = self
            .kept
            .not_calculated
            .last()
            .filter(|(k, _)| k.0 == key.0 && k.2 == key.2)
            .map(|(_, made)| made);
        self.kept.not_calculated.get(key, || {
            let _s = crate::perf::span("not calculated: drawn");
            let index = std::cell::OnceCell::new();
            std::sync::Arc::new(crate::worked_part::not_calculated_from(
                &self.line,
                || &**index.get_or_init(|| self.line_index()),
                &self.library,
                solved,
                before.as_deref(),
                why,
            ))
        })
    }

    /// Every section drawn as not calculated with weather case `case`
    /// shown, each once, in line order: not worked on, and in none of the
    /// cases it is drawn in solved (a case a check solved whole draws it
    /// as solved); on a large line those no view has shown yet too, not
    /// solved in one of the cases they are drawn in
    /// ([`crate::view_solves`]). Kept while nothing it is made from changes
    /// (the plan asks every frame).
    pub fn not_calculated_shown(
        &self,
        case: usize,
    ) -> std::sync::Arc<Vec<std::sync::Arc<crate::worked_part::NotCalculated>>> {
        let all = self.not_calculated();
        if all.is_empty() {
            return Default::default();
        }
        let key = NotCalculatedKey {
            line: self.line_version,
            routes: self.work_routes.clone(),
            libraries: self.revisions.libraries,
            by_view: self.by_view(),
            case,
            shown: self.shown_cases.clone(),
            per_section: self.cases_shown == CasesShown::PerSection,
            solved: self
                .cases
                .iter()
                .chain([&self.own.solved])
                .map(|c| (c.serial, c.ready))
                .collect(),
            result: self.result_case.as_ref().and_then(|r| r.case),
        };
        self.kept.not_calculated_shown.get(key, || {
            let _s = crate::perf::span("not calculated: shown");
            std::sync::Arc::new(
                self.line
                    .sections
                    .iter()
                    .filter_map(|s| all.get(&s.id))
                    .filter(|d| {
                        let cases = self.section_cases(&d.section, case);
                        let mut held = cases
                            .iter()
                            .map(|&k| self.solved(k).is_some_and(|c| c.holds(&d.section)));
                        match d.why {
                            crate::worked_part::Why::NotWorkedOn => !held.any(|h| h),
                            crate::worked_part::Why::NotYet => !held.all(|h| h),
                        }
                    })
                    .cloned()
                    .collect(),
            )
        })
    }

    /// Span `span` of section `section` as drawn where it is not
    /// calculated with weather case `case` shown: where a view looks or
    /// highlights, never a solved wire.
    pub fn not_calculated_span(
        &self,
        section: &str,
        span: usize,
        case: usize,
    ) -> Option<Vec<[f64; 3]>> {
        self.missing(section, self.section_case(section, case))?;
        let drawn = self.not_calculated();
        let points = drawn.get(section)?.spans.get(span)?;
        (points.len() > 1).then(|| points.clone())
    }

    /// A copy of the model for a piece of the display made off the
    /// window's thread ([`crate::off_thread`]): the line, the weather
    /// cases' solutions, the points and what the model keeps shared with
    /// it (no copy of them; a change of the model's afterwards leaves the
    /// copy's as they were), the rest the display reads copied (small).
    /// What the display does not read is left empty: the session and
    /// editing, the solves under way, the project lines shown, the log,
    /// the other surfaces, the plugins' columns and checks; the structure
    /// types only with the volumes on the strings or the foundations shown
    /// (the drawings that read them).
    ///
    /// Expected cost: well under a millisecond (no copy of the line or
    /// of a solution).
    pub fn shared_copy(&self) -> Model {
        let _s = crate::perf::span("model copied for a piece");
        Model {
            sources: self.sources.clone(),
            line: self.line.clone(),
            cases: self.cases.clone(),
            ground: self.ground.clone(),
            ground_source: self.ground_source.clone(),
            surface_settings: self.surface_settings.clone(),
            other_surfaces: Vec::new(),
            check_surface: self.check_surface.clone(),
            scan_times: self.scan_times.clone(),
            check_ground: self.check_ground.clone(),
            check_ground_failed: self.check_ground_failed.clone(),
            cloud: self.cloud.clone(),
            backgrounds: self.backgrounds.clone(),
            server_tiles: Default::default(),
            hidden_backgrounds: self.hidden_backgrounds.clone(),
            profile_ratio: self.profile_ratio,
            vegetation_colors: self.vegetation_colors,
            ground_lines: self.ground_lines.clone(),
            drawings_setting_changed: self.drawings_setting_changed,
            work_routes: self.work_routes.clone(),
            hide_other_routes: self.hide_other_routes,
            points: self.points.clone(),
            origin: self.origin,
            scheme: self.scheme.clone(),
            survey: self.survey.clone(),
            log: Vec::new(),
            not_read: None,
            library: self.library.clone(),
            types: if self.section_display.string_volumes || self.foundations_shown() {
                self.types.clone()
            } else {
                None
            },
            foundations_copied: (self.foundations_shown()).then(|| self.foundations_read()),
            type_index: self.type_index.clone(),
            bodies: self.bodies.clone(),
            model_files: self.model_files.clone(),
            reference_drawn: self.reference_drawn.clone(),
            resolve_cache: Default::default(),
            routes_cache: std::sync::Mutex::new(
                self.routes_cache
                    .lock()
                    .map(|r| r.clone())
                    .unwrap_or_default(),
            ),
            kept: self.kept.clone(),
            editing: Err("a copy of the model for the display".into()),
            viewer_session: None,
            remote: None,
            solving: Vec::new(),
            view: self.view.shared_copy(),
            line_version: self.line_version,
            project_version: self.project_version,
            shown_cases: self.shown_cases.clone(),
            own: self.own.shared_copy(),
            selection_case: self.selection_case,
            result_case: self
                .result_case
                .as_ref()
                .map(crate::result_case::ResultCase::shared_copy),
            selected_also: Vec::new(),
            recently_wanted: Default::default(),
            edited_at: self.edited_at,
            catch_up_armed: None,
            catch_up_after: self.catch_up_after,
            previewing: self.previewing,
            in_step: None,
            session_index: self.session_index_shared(),
            whole_wanted: Default::default(),
            routes_chosen_for_you: None,
            every_route: self.every_route,
            ticks_edit: self.ticks_edit,
            branch_ticks: Default::default(),
            route_asked: None,
            whole_line_edits: self.whole_line_edits,
            last_edit: Default::default(),
            usage_marks: self.usage_marks.clone(),
            usage_out_of_date: self.usage_out_of_date,
            lost_entries: self.lost_entries.clone(),
            other_lines: Vec::new(),
            other_lines_whole: self.other_lines_whole,
            lines_changed: self.lines_changed.clone(),
            hidden_classes: self.hidden_classes.clone(),
            class_counts: self.class_counts.clone(),
            withheld_counts: self.withheld_counts.clone(),
            counts_wait: self.counts_wait.clone(),
            scheme_failed: self.scheme_failed.clone(),
            cloud_points: self.cloud_points,
            point_entries: Default::default(),
            points_changed: None,
            ground_from_lidar: self.ground_from_lidar,
            ground_wait: self.ground_wait.clone(),
            points_written: self.points_written,
            points_seen: self.points_seen.clone(),
            imports: self.imports,
            surface_read: self.surface_read.clone(),
            ground_not_chosen: self.ground_not_chosen,
            ground_tiles: self.ground_tiles.clone(),
            revisions: self.revisions.copy(),
            points_percent: self.points_percent,
            library_dir: self.library_dir.clone(),
            library_copy: self.library_copy.clone(),
            store_owed: false,
            section_display: self.section_display.clone(),
            cases_shown: self.cases_shown,
            plugin_columns: Vec::new(),
            check_plugins: Vec::new(),
            checks: Vec::new(),
            check_problems: Vec::new(),
        }
    }

    /// What the routes worked on hold; none: all the line is worked on.
    /// An object on several routes is in it when one of its routes is
    /// worked on (a junction tower in both).
    pub fn scope(&self) -> Option<Scope> {
        Some(self.routes_of().scope(self.working_on()?))
    }

    /// [`Model::scope`] kept while the line and the routes worked on are
    /// the same: what the views ask at every frame and for every tile they
    /// draw.
    pub fn scope_kept(&self) -> Option<std::sync::Arc<Scope>> {
        let on = self.working_on()?;
        Some(self.kept.scope.get((self.line_version, on.clone()), || {
            std::sync::Arc::new(self.routes_of().scope(on))
        }))
    }

    /// The files of library `kind` (clearance rules, galloping, ambient
    /// cases, unit costs): the project's working copies, else (a line
    /// file, or kept in their files) those next to the model.
    pub fn project_files(&self, kind: &str) -> Vec<PathBuf> {
        let ext = PROJECT_LIBRARIES
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or("", |(_, e)| e);
        let dir = self
            .copies()
            .map(|w| w.join(library_folder(kind)))
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| model_dir(&self.sources));
        files_with_extension(&dir, ext)
    }

    /// The section library (`.ohlsec`) the structure models refer to: the
    /// project's working copies, else ([`sections_dir`]) the files next to
    /// the model; empty when there are none.
    pub fn section_library(&self) -> Result<ohl_sections::SectionLibrary, String> {
        ohl_sections::SectionLibrary::load(&self.sections_folder())
    }

    /// Where the section library is read from: the project's working
    /// copies, else [`sections_dir`].
    pub fn sections_folder(&self) -> PathBuf {
        self.copies()
            .map(|w| w.join(library_folder("sections")))
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| sections_dir(&self.sources))
    }

    /// What is missing in the working copies of the project's libraries
    /// written again from the project ([`crate::library_copies::restore`]);
    /// how many files.
    pub fn restore_libraries(&self) -> Result<usize, String> {
        match (&self.library_dir, self.session()) {
            (Some(work), Some(s)) => crate::library_copies::restore(work, &self.library_copy, s)
                .map_err(|e| format!("the working copy of the project's libraries: {e}")),
            _ => Ok(0),
        }
    }

    /// The working folder of the project's libraries, whole (looked at once
    /// a second at most: a window asks at every frame).
    fn copies(&self) -> Option<&Path> {
        let work = self.library_dir.as_deref()?;
        if self.library_copy.due(std::time::Duration::from_secs(1))
            && let Err(e) = self.restore_libraries()
        {
            log::warn!("{e}");
        }
        Some(work)
    }

    /// Keeps the working copies of the project's libraries in the project
    /// (after a library page or the weather case table saved one): every
    /// file of the working folder put, and those a command deleted by name
    /// removed ([`ohl_structure_edit::working_copy`]). A file missing for
    /// any other reason is written again. Nothing for a line file or
    /// libraries read from their files.
    pub fn store_libraries(&mut self) -> Result<usize, String> {
        use ohl_structure_edit::working_copy;
        // (The project is lent to an action on LiDAR points: what was saved
        // is taken when it ends, [`crate::lidar_edit::frame`].)
        if self.library_dir.is_some()
            && matches!(&self.editing, Err(why) if why == crate::lidar_edit::BUSY)
        {
            self.store_owed = true;
            return Err(format!(
                "{}: the libraries saved meanwhile are kept in the project once it ends",
                crate::lidar_edit::BUSY
            ));
        }
        self.restore_libraries()?;
        let looked = std::time::SystemTime::now();
        let (Some(work), Ok(e)) = (&self.library_dir, &self.editing) else {
            return Ok(0);
        };
        let work = work.clone();
        let removed = working_copy::removed(&work);
        // What changed, as project edits (sent to the server when joined).
        let mut ops = Vec::new();
        let mut n = 0;
        for (kind, ext) in PROJECT_LIBRARIES {
            let dir = work.join(library_folder(kind));
            if !dir.is_dir() {
                continue;
            }
            let stored: std::collections::BTreeMap<String, String> = e
                .session
                .library_files(kind)
                .map_err(|e| e.to_string())?
                .into_iter()
                .collect();
            let files = kind_files(&dir, kind, ext);
            let names: Vec<String> = files
                .iter()
                .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect();
            for (f, name) in files.iter().zip(&names) {
                let text = std::fs::read_to_string(f).map_err(|e| format!("{name}: {e}"))?;
                n += 1;
                // (A joined copy's weather cases of an earlier version are
                // read converted: no change of the user's.)
                let same = stored.get(name).is_some_and(|s| {
                    *s == text
                        || self.sources.joined
                            && kind == "weather"
                            && without_wind_side(s).as_ref() == Some(&text)
                });
                if same {
                    self.library_copy.as_kept(f);
                } else {
                    ops.push(ohl_server::Op::PutLibrary {
                        kind: kind.to_owned(),
                        name: name.clone(),
                        text,
                    });
                }
            }
            for name in stored.keys() {
                let of_copy = Path::new(library_folder(kind)).join(name);
                if !names.contains(name) && removed.contains(&of_copy) {
                    ops.push(ohl_server::Op::DeleteLibrary {
                        kind: kind.to_owned(),
                        name: name.clone(),
                    });
                }
            }
        }
        for op in ops {
            let what = op.describe();
            let (of_copy, deleted) = match &op {
                ohl_server::Op::PutLibrary { kind, name, .. } => {
                    (Path::new(library_folder(kind)).join(name), false)
                }
                ohl_server::Op::DeleteLibrary { kind, name } => {
                    (Path::new(library_folder(kind)).join(name), true)
                }
                _ => unreachable!("library files only"),
            };
            let done = self.project_op(&what, op).map_err(|e| e.to_string());
            // (A deletion refused: the file is written again the next time.)
            if deleted && let Err(e) = working_copy::forget(&work, &of_copy) {
                log::warn!("{}: {e}", work.display());
            }
            done?;
            if !deleted {
                self.library_copy.as_kept(&work.join(of_copy));
            }
        }
        crate::library_copies::in_step(&work, looked);
        Ok(n)
    }

    /// Writes the project's libraries to `dir` (a folder per kind), to
    /// share them or compare them with other data.
    pub fn export_libraries(&self, dir: &Path) -> Result<usize, String> {
        let e = self.editing.as_ref().map_err(Clone::clone)?;
        let mut n = 0;
        for (kind, _) in PROJECT_LIBRARIES {
            let files = e.session.library_files(kind).map_err(|e| e.to_string())?;
            if files.is_empty() {
                continue;
            }
            let to = dir.join(library_folder(kind));
            std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
            for (name, text) in files {
                // A name from the project file (a crafted one: "../…", an
                // absolute path) never leaves the folder chosen.
                if !ohl_session::safe_file_name(&name) {
                    return Err(format!("library file \"{name}\": not a plain file name"));
                }
                std::fs::write(to.join(&name), text).map_err(|e| format!("{name}: {e}"))?;
                n += 1;
            }
        }
        Ok(n)
    }
}

/// The weather cases: from the file given, else still air at 15 °C.
fn load_cases(sources: &Sources) -> Result<Vec<WeatherCase>, String> {
    Ok(match &sources.weather {
        Some(p) => WeatherCases::load(p)?.cases,
        None => vec![WeatherCase::still(
            "15 °C",
            ohl_core::units::Temperature::from_celsius(15.0),
        )],
    })
}

impl Model {
    /// Why what needs the ground must wait: the ground of the LiDAR points
    /// is still being made, or could not be made ([`Model::ground_wait`]),
    /// or the terrain surface that is the ground is being read; or points
    /// are being imported, from the start of the import until they are read
    /// ([`Model::points_written`]). None: the ground is there and is that of
    /// the points now, or the project has none.
    ///
    /// Asked by everything that computes with the ground or edits by it
    /// ([`Model::can_edit`], the checks' Run, the drawings): without it
    /// they would take the project for one without a ground.
    pub fn ground_waits(&self) -> Option<String> {
        self.edits_wait()
            .or_else(|| self.points_not_whole().filter(|_| self.ground_of_points()))
    }

    /// [`Model::ground_waits`] but for an import by another program: the
    /// files missing may be imported.
    pub(crate) fn edits_wait(&self) -> Option<String> {
        use crate::cloud_counts::CountsWait::NotRead;
        let of_points = self.ground_of_points();
        (self.surface_read.as_ref())
            .map(|n| format!("the terrain surface \"{n}\" is still being read"))
            .or_else(|| self.ground_wait.as_ref().map(GroundWait::words))
            .or_else(|| self.points_written.map(|w| w.words()))
            .or_else(|| {
                let failed = |w: &&_| of_points && matches!(w, NotRead { .. });
                self.counts_wait.as_ref().filter(failed).map(|w| w.words())
            })
    }

    /// Whether the ground is, or is to be, the one made from the LiDAR
    /// points: no surface and no survey file is it.
    pub fn ground_of_points(&self) -> bool {
        self.ground_source.is_empty() && self.cloud.is_some()
    }

    /// Whether another ground than the survey file given is the one now
    /// ([`Sources::ground_of_view`]).
    pub fn ground_of_view(&self) -> bool {
        self.sources.terrain.is_some() && !self.ground_source.starts_with("survey file ")
    }

    /// Whether points of a ground class changed since the last frame, the
    /// ground made from them still to be asked for
    /// ([`crate::lidar_edit::frame`]).
    pub fn ground_points_changed(&self) -> bool {
        self.ground_from_lidar
            && self.ground_of_points()
            && self.points_changed.as_ref().is_some_and(|c| {
                let ground = self.scheme.codes_with_role("ground");
                ground.iter().any(|k| c.classes.contains(k))
            })
    }

    /// The cloud to read the LiDAR points of a place from, where those
    /// loaded ([`Model::points`]) are a thinned share of it (fewer than
    /// half): the profile and the cross-sections read theirs by place
    /// ([`crate::profile`]); none: those loaded are all, or nearly, or
    /// the cloud's file is not there (none is made by asking).
    pub fn points_by_place(&self) -> Option<&str> {
        let all: u64 = if self.counts_wait.is_some() {
            self.cloud_points
        } else {
            self.class_counts.iter().map(|c| c.1).sum()
        };
        self.cloud.as_deref().filter(|spec| {
            all > 2 * self.points.len() as u64 && ohl_lidar::cloud_spec(spec).0.is_file()
        })
    }

    /// What of the ground is there to be drawn: of one made from the LiDAR
    /// points in pieces those made so far, near the routes worked on
    /// ([`crate::lidar_edit::frame`]), else the ground. For drawing only:
    /// what is worked out asks [`Model::ground`], which makes the pieces it
    /// is asked about.
    pub fn ground_drawn(&self) -> Option<std::sync::Arc<Terrain>> {
        let ground = self.ground.as_ref()?;
        if let Some(t) = &self.ground_tiles
            && std::sync::Arc::ptr_eq(&t.whole, ground)
        {
            return Some(t.of.clone());
        }
        Some(if ground.is_part() {
            std::sync::Arc::new(ground.there())
        } else {
            ground.clone()
        })
    }

    /// What [`Model::ground_drawn`] is, for keys: the same while the same
    /// is drawn.
    pub fn ground_drawn_key(&self) -> usize {
        match (&self.ground, &self.ground_tiles) {
            (Some(g), Some(t)) if std::sync::Arc::ptr_eq(&t.whole, g) => {
                std::sync::Arc::as_ptr(&t.of) as usize
            }
            (g, _) => g.as_ref().map_or(0, |g| std::sync::Arc::as_ptr(g) as usize),
        }
    }

    /// The ground the checks use: the project's surface for them, else
    /// this user's ground.
    pub fn ground_for_checks(&self) -> Option<std::sync::Arc<Terrain>> {
        match &self.check_surface {
            Some(n) if self.surface_settings.active.as_ref() == Some(n) => self.ground.clone(),
            Some(_) => self.check_ground.clone(),
            None => self.ground.clone(),
        }
    }

    /// The terrain surfaces called `names` (the rules' own surfaces,
    /// [`ohl_clearance::Rule::surface`]): those this model holds (the
    /// surface shown, the checks' surface) shared, and the names of the
    /// others, to read from the project file ([`surfaces_read`]).
    pub fn held_surfaces(
        &self,
        names: &[String],
    ) -> (Vec<(String, std::sync::Arc<Terrain>)>, Vec<String>) {
        let mut held = Vec::new();
        let mut missing = Vec::new();
        for n in names {
            let have = if self.surface_settings.active.as_ref() == Some(n) {
                self.ground.clone()
            } else if self.check_surface.as_ref() == Some(n) {
                self.ground_for_checks()
            } else {
                None
            };
            match have {
                Some(t) => held.push((n.clone(), t)),
                None => missing.push(n.clone()),
            }
        }
        (held, missing)
    }

    /// Reads the surface of the checks when it is not read yet (a check
    /// needs it).
    pub fn ensure_check_ground(&mut self) {
        if let Some(n) = &self.check_surface
            && self.surface_settings.active.as_ref() != Some(n)
            && self.check_ground.is_none()
        {
            match crate::surfaces::load(&self.sources.file, n) {
                Ok(g) => {
                    self.check_ground = Some(std::sync::Arc::new(g));
                    self.check_ground_failed = None;
                }
                Err(e) => {
                    log::warn!("surface of the checks {n}: {e}");
                    self.check_ground_failed = Some((n.clone(), e));
                }
            }
        }
    }

    /// Uses the class scheme file `path` (`None`: the point cloud's own)
    /// for this project: names, roles and colours of the LiDAR classes.
    pub fn use_class_scheme(&mut self, path: Option<PathBuf>) -> Result<(), String> {
        let (scheme, failed) = match &path {
            Some(p) => (ohl_lidar::ClassScheme::load(p)?, None),
            None => {
                let own = match &self.cloud {
                    Some(spec) => ohl_pointcloud::open_source(spec)?.class_scheme(),
                    None => None,
                };
                // One that no longer reads (e.g. an old format kept with
                // the points): the standard classes for the views, no check
                // ([`Model::scheme_failed`]).
                match own.map(|t| ohl_lidar::ClassScheme::parse(&t)) {
                    Some(Ok(s)) => (s, None),
                    Some(Err(e)) => (ohl_lidar::ClassScheme::asprs(), Some(own_failed(&e))),
                    None => (ohl_lidar::ClassScheme::asprs(), None),
                }
            }
        };
        self.scheme = scheme;
        self.scheme_failed = failed;
        // Remembered: an empty path is "the cloud's own".
        self.sources.class_scheme = Some(path.unwrap_or_default());
        self.apply_survey_codes()?;
        Ok(())
    }

    /// Sorts the survey file's points again by the scheme's survey codes
    /// (O28) and, when the ground is the survey file's, triangulates it
    /// again; whether the ground changed. Milliseconds for a survey file
    /// of thousands of points (about 1 s per million).
    pub fn apply_survey_codes(&mut self) -> Result<bool, String> {
        let Some(survey) = &self.survey else {
            return Ok(false);
        };
        let (survey, ground) = match &survey.kept {
            Some((name, kept)) => Survey::from_kept(name, kept.clone(), &self.scheme)?,
            None => Survey::build(survey.points.clone(), &self.scheme)?,
        };
        let same = self
            .survey
            .as_ref()
            .is_some_and(|s| s.split == survey.split);
        let kept = survey.kept.is_some();
        self.survey = Some(std::sync::Arc::new(survey));
        if same || !(kept || self.ground_source.starts_with("survey file")) {
            return Ok(false);
        }
        self.ground = Some(std::sync::Arc::new(ground));
        // Another ground: every result on it is out of date (2026-12-24;
        // what the codes make of the points is compared by itself,
        // [`crate::revision::Revision::classes`]).
        self.revisions.ground = crate::revision::fresh();
        Ok(true)
    }

    /// Survey points of surface `name` changed (an edit, its undo,
    /// someone else's; O37): when they are the ground's, read again,
    /// sorted by the scheme and the ground triangulated again; when the
    /// surface is the checks' (another one), its mesh read again. The
    /// ground's revision changes either way, so every clearance result
    /// on it is out of date. Whether anything was read again.
    ///
    /// Cost: reading the surface (some ms per 10⁴ points) and
    /// triangulating its ground points (about 1 s per 10⁶).
    pub fn take_survey_change(&mut self, name: &str) -> Result<bool, String> {
        let Some(session) = self.session() else {
            return Ok(false);
        };
        let ground = self
            .survey
            .as_ref()
            .and_then(|s| s.kept.as_ref())
            .is_some_and(|(n, _)| n == name);
        let kept = if ground {
            let kept = session
                .surface_survey(name)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("surface {name} keeps no survey points"))?;
            Some(Survey::from_kept(name, kept, &self.scheme)?)
        } else {
            None
        };
        let check = if self.check_surface.as_deref() == Some(name) && self.check_ground.is_some() {
            let (points, triangles) = session.surface(name).map_err(|e| e.to_string())?;
            Some(Terrain::from_mesh(points, triangles).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let read = kept.is_some() || check.is_some();
        if let Some((survey, ground)) = kept {
            self.survey = Some(std::sync::Arc::new(survey));
            self.ground = Some(std::sync::Arc::new(ground));
        }
        if let Some(t) = check {
            self.check_ground = Some(std::sync::Arc::new(t));
        }
        if read {
            self.revisions.ground = crate::revision::fresh();
        }
        Ok(read)
    }

    /// What this user shows of the project now (remembered locally).
    pub fn view_prefs(&self) -> ViewPrefs {
        ViewPrefs {
            surfaces: self.surface_settings.clone(),
            lidar_percent: Some(self.points_percent),
            hidden_classes: self.hidden_classes.clone(),
            class_scheme: self.sources.class_scheme.clone(),
            cloud: self.sources.cloud.clone(),
            section_display: self.section_display.clone(),
            cases_shown: self.cases_shown,
            hidden_backgrounds: self.hidden_backgrounds.clone(),
            profile_ratio: self.profile_ratio,
            work_route: None,
            // (Chosen by the program at the first opening: no choice of the
            // user's, chosen again at the next.)
            work_routes: if self.routes_chosen_for_you.is_some() {
                Vec::new()
            } else {
                self.work_routes.iter().cloned().collect()
            },
            every_route: self.every_route,
            branch_ticks: {
                let mut kept = self.branch_ticks.clone();
                let branch = self.project_line();
                match self.ticks().filter(|_| !branch.is_empty()) {
                    Some(t) => kept.insert(branch, t),
                    None => kept.remove(&branch),
                };
                kept
            },
            working_set_seen: self.editing.is_ok().then(|| crate::branch_ticks::SeenSet {
                routes: self.working_set(),
            }),
            hide_other_routes: self.hide_other_routes,
            vegetation_colors: Some(self.vegetation_colors),
            ground_lines: self.ground_lines.clone(),
            line: self.session().map(|s| s.current_line().to_owned()),
            shown_lines: self.other_lines.iter().map(|o| o.name.clone()).collect(),
        }
    }

    /// Solves the weather cases `wanted` that the views are not up to date
    /// in, in the background (one thread each): on the routes worked on
    /// ([`Model::worked_part`]; every route: the whole line); on a large
    /// line, the sections the views show ([`crate::view_solves`]).
    /// [`Model::poll_solved`] takes them.
    ///
    /// **For views only**: who needs every section asks
    /// [`Model::want_whole`] or [`Model::ensure_solved`].
    pub fn want(&mut self, wanted: impl IntoIterator<Item = usize>, ctx: &eframe::egui::Context) {
        let now = std::time::Instant::now();
        let wanted: Vec<usize> = wanted.into_iter().collect();
        for &k in &wanted {
            self.recently_wanted.insert(k, now);
        }
        if self.by_view() {
            self.want_in_view(&wanted, ctx);
            return;
        }
        for k in wanted {
            self.start_solving(k, false, ctx);
        }
    }

    /// [`Model::want`] of the **whole line** in the cases `wanted`,
    /// whatever the routes worked on (a sheet's preview): counted as asked
    /// for, so that the edits meanwhile keep them whole.
    pub fn want_whole(
        &mut self,
        wanted: impl IntoIterator<Item = usize>,
        ctx: &eframe::egui::Context,
    ) {
        let now = std::time::Instant::now();
        for k in wanted {
            self.recently_wanted.insert(k, now);
            self.whole_wanted.insert(k, now);
            self.start_solving(k, true, ctx);
        }
    }

    /// [`Model::want_whole`] without counting the cases as asked for by a
    /// view: solved in the background, a few at a time, and not brought up
    /// to date at once by the edits meanwhile (an export of every weather
    /// case waits for them instead: [`crate::drawings`]).
    pub fn want_later(
        &mut self,
        wanted: impl IntoIterator<Item = usize>,
        ctx: &eframe::egui::Context,
    ) {
        for k in wanted {
            self.start_solving(k, true, ctx);
        }
    }

    /// Solves weather case `k` in the background on every route worked on.
    pub(crate) fn solve_worked(&mut self, k: usize, ctx: &eframe::egui::Context) {
        self.start_solving(k, false, ctx);
    }

    /// Solves weather case `k` in the background when it is not solved
    /// (nor being solved), a few at a time: the whole line, or what the
    /// routes worked on need.
    fn start_solving(&mut self, k: usize, whole: bool, ctx: &eframe::egui::Context) {
        // (Not from a line being dragged: solved when it is let go.)
        if self.previewing || k >= self.cases.len() || self.cases[k].solved_as_shown() {
            return;
        }
        let part = if whole { None } else { self.worked_part() };
        let c = &self.cases[k];
        if part.is_some() && c.drawn_for(part.as_deref())
            || self
                .solving
                .iter()
                .any(|s| s.case == k && (s.whole || part.is_some() && !s.view))
        {
            return;
        }
        // A few at a time (each spreads over the cores): the next
        // started when one is in (asked again every frame).
        if self.solving.len() >= SOLVING_AT_ONCE {
            return;
        }
        // (A part is all its solve reads of the line: the line not
        // copied.)
        let line = part.is_none().then(|| self.line.clone());
        let (library, case) = (self.library.clone(), c.case.clone());
        let start = c.start();
        let whole = part.is_none();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        crate::off_thread::spawn("a case solved", None, move || {
            let on = match (&line, &part) {
                (Some(l), _) => l,
                (None, Some(p)) => &p.line,
                (None, None) => return,
            };
            let _ = tx.send(Solved::on_part(on, &library, case, part.clone(), start));
            ctx.request_repaint();
        });
        self.solving.push(Solving {
            case: k,
            version: self.line_version,
            whole,
            view: false,
            rx,
        });
    }

    /// The weather cases an edit left to solve that were shown just
    /// before (the [`RECENT_CATCH_UP`] asked for by a view last, those
    /// shown now left out: [`Model::recent_cases`]), worked out in the
    /// background once the edits have settled ([`SETTLE`] after the last).
    /// Every other case stays pending until it is needed — shown, picked,
    /// or asked for by a check, a table, a report or an export, which
    /// solves it first ([`Model::ensure_solved`]): none is shown or used
    /// stale, and the work after an edit does not grow with the number of
    /// weather cases.
    ///
    /// Earlier decision (2026-11-18): every case left was solved here.
    /// Decision (2026-11-29): "maybe we should keep the resolve to when
    /// it's actually needed […] as we might have hundreds of cases".
    ///
    /// Not counted as wanted (the next edit does not wait on them either).
    /// Expected cost: at most [`RECENT_CATCH_UP`] case solves per edit,
    /// on background threads.
    pub fn catch_up(&mut self, ctx: &eframe::egui::Context) {
        let (Some(at), Some(settle)) = (self.edited_at, self.catch_up_after) else {
            return;
        };
        // (On a large line a case is solved for the views that show it.)
        let recent = if self.by_view() {
            Vec::new()
        } else {
            self.recent_cases()
        };
        if recent.iter().all(|&k| self.drawn_up(k)) {
            self.edited_at = None;
            return;
        }
        let since = at.elapsed();
        if since < settle {
            // A frame then, without input (a thread waking it: not a
            // repaint asked now, which would keep the window drawing).
            if self.catch_up_armed != Some(at) {
                self.catch_up_armed = Some(at);
                let (ctx, wait) = (ctx.clone(), settle - since);
                crate::off_thread::spawn("a frame asked later", None, move || {
                    std::thread::sleep(wait);
                    ctx.request_repaint();
                });
            }
            return;
        }
        for k in recent {
            self.start_solving(k, false, ctx);
        }
    }

    /// The weather cases a view asked for last that are not kept up to
    /// date at once ([`Model::live_cases`]), the latest first, at most
    /// [`RECENT_CATCH_UP`]: what [`Model::catch_up`] solves again.
    pub fn recent_cases(&self) -> Vec<usize> {
        let live = self.live_cases();
        let mut asked: Vec<(std::time::Instant, usize)> = self
            .recently_wanted
            .iter()
            .filter(|(k, _)| **k < self.cases.len() && !live.contains(k))
            .map(|(k, t)| (*t, *k))
            .collect();
        asked.sort_unstable_by(|a, b| b.cmp(a));
        asked
            .into_iter()
            .take(RECENT_CATCH_UP)
            .map(|(_, k)| k)
            .collect()
    }

    /// Solves the project lines shown in the weather cases `wanted` that
    /// they are not solved in yet, each on its own thread: the line worked
    /// on's solution in that case copied and only the sections that differ
    /// solved again ([`SolvedLine::update`](ohl_line::incremental::SolvedLine::update));
    /// a case the line worked on is not solved in yet waits for it. Their
    /// differences are compared again when the line worked on changed.
    ///
    /// Each case as it is given, as the line worked on's (2026-12-15;
    /// both sides from 2026-11-16 until then).
    ///
    /// Expected cost: one section solve per differing section and case,
    /// on background threads (a new line: none).
    pub fn want_others(&mut self, wanted: &[usize], ctx: &eframe::egui::Context) {
        // (Not against a line being dragged: when it is let go.)
        if self.previewing || self.other_lines.is_empty() {
            return;
        }
        let wanted: Vec<usize> = wanted
            .iter()
            .copied()
            .filter(|&k| k < self.cases.len())
            .collect();
        // With routes ticked, on the same routes ([`Model::worked_part`]).
        let drawn: Vec<bool> = wanted.iter().map(|&k| self.drawn_up(k)).collect();
        let routes = self.worked_part().and(self.working_on().cloned());
        let by_view = self.by_view();
        for o in &mut self.other_lines {
            if o.differs_for != self.line_version {
                o.differs = crate::own_types::differences(
                    &self.line,
                    &o.line,
                    &o.cables_changed,
                    o.own_types.as_ref(),
                    self.types.as_ref().map(|t| &t.0),
                );
                o.differs_for = self.line_version;
            }
            let part = if by_view {
                None
            } else {
                o.worked_part(routes.as_ref())
            };
            for (&k, &drawn) in wanted.iter().zip(&drawn) {
                let (Some(mine), Some(theirs)) = (self.cases.get(k), o.cases.get(k)) else {
                    continue;
                };
                if o.solving.iter().any(|(j, _)| *j == k) {
                    continue;
                }
                // On a large line solved for the views: the sections the line
                // worked on holds, and those that differ, when it holds
                // others.
                let in_view = by_view && !mine.ready;
                if in_view && (!mine.answered() || o.solved_from.get(&k) == Some(&mine.serial)) {
                    continue;
                }
                // From the line worked on's, when it has it.
                if theirs.ready || part.is_some() && theirs.drawn_for(part.as_deref()) || !drawn {
                    continue;
                }
                let mut main = Solved::pending(mine.case.clone());
                main.live = mine.live.clone();
                main.ready = mine.ready;
                main.covers = mine.covers.clone();
                let library = o.library.clone().unwrap_or_else(|| self.library.clone());
                let line = o.line.clone();
                let dirty: Vec<String> = o.differs.sections.iter().cloned().collect();
                let part = part.clone();
                o.solved_from.insert(k, mine.serial);
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx = ctx.clone();
                crate::off_thread::spawn("another line solved", None, move || {
                    let part = if in_view {
                        crate::view_solves::other_part(&line, &main, &dirty)
                    } else {
                        part
                    };
                    main.update_on(&line, &library, &dirty, part);
                    let _ = tx.send(OtherSolve { main });
                    ctx.request_repaint();
                });
                o.solving.push((k, rx));
            }
        }
    }

    /// Takes the project lines' cases solved in the background; whether
    /// any arrived.
    pub fn poll_others(&mut self) -> bool {
        let mut any = false;
        for o in &mut self.other_lines {
            let mut keep = Vec::new();
            for (k, rx) in std::mem::take(&mut o.solving) {
                match rx.try_recv() {
                    Ok(s) if k < o.cases.len() => {
                        o.cases[k] = s.main.into();
                        o.serial = next_serial();
                        any = true;
                    }
                    Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
                    Err(std::sync::mpsc::TryRecvError::Empty) => keep.push((k, rx)),
                }
            }
            o.solving = keep;
        }
        any
    }

    /// [`Model::poll_solved`], the names (the tests).
    #[cfg(test)]
    pub fn poll_solving(&mut self) -> Vec<String> {
        self.poll_solved().0
    }

    /// Takes the weather cases solved in the background; their names. A
    /// case solved from a line changed since is dropped (wanted again, it
    /// is solved again), one on a part too when the routes worked on
    /// changed meanwhile or the whole line is solved already. And whether a
    /// batch solved for the views came ([`crate::view_solves`]; not among
    /// the names).
    pub fn poll_solved(&mut self) -> (Vec<String>, bool) {
        let mut done = Vec::new();
        let mut in_view = false;
        let version = self.line_version;
        let mut keep = Vec::new();
        for run in std::mem::take(&mut self.solving) {
            match run.rx.try_recv() {
                Ok(mut s) if run.version == version && run.case < self.cases.len() => {
                    let k = run.case;
                    if run.view {
                        in_view |= self.take_in_view(k, s);
                        continue;
                    }
                    let part = self.worked_part();
                    if !s.ready && (self.cases[k].ready || !s.drawn_for(part.as_deref())) {
                        continue;
                    }
                    done.push(s.case.name.clone());
                    s.inherit(&self.cases[k]);
                    crate::off_thread::dropped(std::mem::replace(&mut self.cases[k], s.into()));
                }
                Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => keep.push(run),
            }
        }
        self.solving = keep;
        (done, in_view)
    }

    /// Solves weather case `k` now if it is not, **the whole line**
    /// whatever the routes worked on (a check or a script needs it).
    ///
    /// The case as it is drawn (what a check takes too).
    pub fn ensure_solved(&mut self, k: usize) {
        if let Some(c) = self.cases.get(k)
            && !c.solved_as_shown()
        {
            let mut s = Solved::on_part(&self.line, &self.library, c.case.clone(), None, c.start());
            s.inherit(c);
            self.solving.retain(|run| run.case != k);
            self.cases[k] = s.into();
        }
    }

    /// Solves weather case `k` now for the routes worked on if it is not
    /// (a view's list of them; every route: the whole line).
    pub fn ensure_drawn(&mut self, k: usize) {
        let Some(part) = self.worked_part() else {
            return self.ensure_solved(k);
        };
        if let Some(c) = self.cases.get(k)
            && !c.solved_as_shown()
            && !c.drawn_for(Some(&part))
        {
            let mut s = Solved::on_part(
                &part.line,
                &self.library,
                c.case.clone(),
                Some(part.clone()),
                c.start(),
            );
            s.inherit(c);
            self.cases[k] = s.into();
        }
    }

    /// The weather cases section `section` is drawn in: its own display
    /// cases, else the cases shown for the line, else `case`; a check
    /// result's case first while it is selected ([`Model::result_case`]).
    pub fn section_cases(&self, section: &str, case: usize) -> Vec<usize> {
        let mut cases = self.cases_drawn(section, case);
        // A check result's case on its sections: first.
        if let Some(r) = &self.result_case
            && let Some(k) = r.case
            && k < self.cases.len()
            && r.sections.iter().any(|s| s == section)
        {
            cases.retain(|c| *c != k);
            cases.insert(0, k);
        }
        cases
    }

    /// The weather cases section `section` of a line shown beside is drawn
    /// in: as of the line worked on ([`Model::section_cases`]), but for the
    /// case "Each section's own case", which is solved for the line worked on
    /// alone. In its place the cases shown for the whole line, said in the 3D
    /// view ([`crate::own_case::beside_note`]; 2027-01-01: before, nothing was
    /// drawn of such a section).
    pub fn section_cases_beside(&self, section: &str, case: usize) -> Vec<usize> {
        let mut cases = self.section_cases(section, case);
        if let Some(at) = cases.iter().position(|k| *k == crate::own_case::OWN_CASE) {
            let mut shown = self.shown(case);
            shown.retain(|k| !cases.contains(k));
            cases.splice(at..=at, shown);
        }
        cases
    }

    /// [`Model::section_cases`] without a check result's case.
    fn cases_drawn(&self, section: &str, case: usize) -> Vec<usize> {
        let valid = |v: &Vec<usize>| -> Vec<usize> {
            v.iter()
                .copied()
                .filter(|k| *k < self.cases.len())
                .collect()
        };
        // Each section's own: the case "Each section's own case" for a
        // section with conditions of its own (its first display case, or a
        // display temperature), then its further display cases (decided
        // 2026-12-06: the first is no longer asked as a whole-line solve).
        let own = match self.cases_shown {
            CasesShown::AllSections => Vec::new(),
            CasesShown::PerSection => {
                let ks = self
                    .display_cases()
                    .get(section)
                    .map(valid)
                    .unwrap_or_default();
                if self.has_own_conditions(section) {
                    let first_known = self
                        .line
                        .section_by_id(section)
                        .is_some_and(|s| !s.display_cases.is_empty());
                    // Until the case has anything to draw (its first
                    // solve under way, or it failed with none before):
                    // the cases shown for the whole line, as before Apply
                    // (2026-12-09: a long line showed no wires for a
                    // minute), said ([`Model::own_stand_in`]).
                    let own = if self.own_stand_in() {
                        self.shown(case)
                    } else {
                        vec![crate::own_case::OWN_CASE]
                    };
                    let mut v: Vec<usize> = own;
                    for k in ks.into_iter().skip(usize::from(first_known)) {
                        if !v.contains(&k) {
                            v.push(k);
                        }
                    }
                    v
                } else {
                    ks
                }
            }
        };
        if !own.is_empty() {
            return own;
        }
        let shown = valid(&self.shown_cases);
        if shown.is_empty() { vec![case] } else { shown }
    }

    /// The line's case: the first weather case shown for the whole line
    /// (else the first case) — the case the sections without conditions
    /// of their own take in "Each section's own case (Sections table)";
    /// none without weather cases.
    pub fn line_case(&self) -> Option<usize> {
        self.shown_cases
            .iter()
            .copied()
            .find(|k| *k < self.cases.len())
            .or_else(|| (!self.cases.is_empty()).then_some(0))
    }

    /// The weather cases shown for the whole line (at least one).
    pub fn shown(&self, case: usize) -> Vec<usize> {
        let v: Vec<usize> = self
            .shown_cases
            .iter()
            .copied()
            .filter(|k| *k < self.cases.len())
            .collect();
        if v.is_empty() { vec![case] } else { v }
    }

    /// The weather case section `section` is reported and picked in: its
    /// first display case, else `case`.
    pub fn section_case(&self, section: &str, case: usize) -> usize {
        self.section_cases(section, case)[0]
    }

    /// The weather cases every section is drawn in with `case` shown,
    /// kept while nothing [`Model::section_cases`] reads changes (the
    /// pick asks at every move of the pointer).
    pub fn sections_drawn(&self, case: usize) -> std::sync::Arc<SectionsDrawn> {
        let key = SectionsDrawnKey {
            line: self.line_version,
            cases: self.cases.len(),
            case,
            per_section: self.cases_shown == CasesShown::PerSection,
            shown: self.shown_cases.clone(),
            stand_in: self.own_stand_in(),
            result: self
                .result_case
                .as_ref()
                .and_then(|r| Some((r.case?, r.sections.clone()))),
        };
        self.kept.sections_drawn.get(key, || {
            let mut out = SectionsDrawn::default();
            for s in &self.line.sections {
                let cases = self.section_cases(&s.id, case);
                out.first.push(cases.first().copied().unwrap_or(case));
                out.cases.extend(cases);
            }
            std::sync::Arc::new(out)
        })
    }

    /// The check plugins in use are those in `dirs`: their checks read
    /// (each plugin compiled once, a fraction of a second), when they
    /// changed.
    pub fn set_check_plugins(&mut self, dirs: Vec<std::path::PathBuf>) {
        if self.check_plugins == dirs {
            return;
        }
        (self.checks, self.check_problems) = if dirs.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            match ohl_plugins::WasmHost::new() {
                Ok(host) => ohl_io::checks::list(&host, &dirs),
                Err(e) => (Vec::new(), vec![e.to_string()]),
            }
        };
        self.check_plugins = dirs;
    }

    /// Kind of the project's library files of point and spread load
    /// types (`.ohlload`).
    pub const OBJECT_LIBRARY_KIND: &'static str = "objects";

    /// The point and spread load types to choose from: the shipped
    /// templates, then the project's own (an own type of a template's id
    /// replaces it).
    pub fn object_library(&self) -> ohl_line::ObjectLibrary {
        let mut lib = ohl_line::ObjectLibrary::templates();
        // (A viewer's too: their session is kept apart.)
        if let Some(s) = self.session()
            && let Ok(files) = s.library_files(Self::OBJECT_LIBRARY_KIND)
        {
            for (_, text) in files {
                if let Ok(own) = ohl_line::ObjectLibrary::parse(&text) {
                    for t in own.types {
                        lib.types.retain(|x| x.id != t.id);
                        lib.types.push(t);
                    }
                }
            }
        }
        lib
    }

    /// A jumper as solved in weather case `case`.
    pub fn jumper_shape(&self, id: &str, case: usize) -> Option<&ohl_line::jumper::JumperShape> {
        self.cases
            .get(self.shown(case).first().copied().unwrap_or(case))?
            .jumpers
            .iter()
            .find(|j| j.jumper == id)
    }

    /// Section `section` not solved in weather case `k`, drawn where it
    /// was: its
    /// spans' points, where they come from, why it did not solve. The
    /// shape is its last solved one in this case ([`Solved::last_solved`]),
    /// else its shape in another weather case solved, else the straight
    /// chords between its wire points. None: solved (or not a section).
    pub fn unsolved_drawn(&self, section: &str, k: usize) -> Option<UnsolvedDrawn> {
        let solved = self.solved(k)?;
        let reason = solved
            .unsolved
            .iter()
            .find(|(id, _)| id == section)?
            .1
            .clone();
        let spans = |shape: &SectionShape| -> Vec<Vec<[f64; 3]>> {
            shape.spans.iter().map(|s| s.points.clone()).collect()
        };
        if let Some(shape) = solved.last_solved.get(section) {
            return Some(UnsolvedDrawn {
                spans: spans(shape),
                from: "its last solved shape in this case".into(),
                reason,
            });
        }
        for (_, c) in self.cases.iter().enumerate().filter(|(j, _)| *j != k) {
            if let Some(shape) = c
                .shapes
                .iter()
                .chain(c.last_solved.values())
                .find(|s| s.section == section)
            {
                return Some(UnsolvedDrawn {
                    spans: spans(shape),
                    from: format!("its shape in weather case {}", c.case.name),
                    reason,
                });
            }
        }
        let sec = self.line.sections.iter().find(|s| s.id == section)?;
        let at: Vec<Option<[f64; 3]>> = sec
            .points
            .iter()
            .map(|p| self.line.wire_point(p).map(|w| w.position))
            .collect();
        let chords = at
            .windows(2)
            .map(|w| match (w[0], w[1]) {
                (Some(a), Some(b)) => vec![a, b],
                _ => Vec::new(),
            })
            .collect();
        Some(UnsolvedDrawn {
            spans: chords,
            from: "the straight chords between its wire points (never solved)".into(),
            reason,
        })
    }

    /// Section `section` as shown (its display case, else `case`).
    pub fn shape(&self, section: &str, case: usize) -> Option<&SectionShape> {
        self.solved(self.section_case(section, case))?
            .shapes
            .iter()
            .find(|s| s.section == section)
    }

    /// Section `section` as solved in weather case `k`: the solution held,
    /// else solved now, alone with what it reads (nothing kept); none: it
    /// does not solve, or is not there.
    ///
    /// Expected cost: when not held, one section solve and a pass over the
    /// line: for one asked by the user, not for a list.
    pub fn section_solved(&self, section: &str, k: usize) -> Option<SectionShape> {
        let c = self.cases.get(k)?;
        if c.holds(section) {
            return c.shapes.iter().find(|s| s.section == section).cloned();
        }
        self.line.section_by_id(section)?;
        let scope = Scope {
            sections: std::collections::BTreeSet::from([section.to_owned()]),
            ..Scope::default()
        };
        let index = ohl_line::index::LineIndex::of(&self.line);
        let part =
            crate::worked_part::WorkedPart::of(&self.line, &index, &scope.sections, &scope.jumpers)
                .map(std::sync::Arc::new);
        let on = part.as_ref().map_or(&*self.line, |p| &p.line);
        Solved::on_part(on, &self.library, c.case.clone(), part.clone(), None)
            .shapes
            .into_iter()
            .find(|s| s.section == section)
    }

    /// Every section in each weather case it is drawn in, in line order.
    pub fn shapes_shown(&self, case: usize) -> Vec<SectionShape> {
        self.shapes_shown_ref(case).into_iter().cloned().collect()
    }

    /// [`Model::shapes_shown`] without copying them (drawn every frame).
    pub fn shapes_shown_ref(&self, case: usize) -> Vec<&SectionShape> {
        // The shapes of each case drawn by section, found once: looking
        // through a case's shapes for every section took the square of
        // their number (2026-11-10). The first of a section's, as a
        // search from the front finds it.
        let mut by_case: std::collections::HashMap<
            usize,
            std::collections::HashMap<&str, &SectionShape>,
        > = std::collections::HashMap::new();
        let mut out = Vec::new();
        for s in &self.line.sections {
            for k in self.section_cases(&s.id, case) {
                let Some(c) = self.solved(k) else {
                    continue;
                };
                let shapes = by_case.entry(k).or_insert_with(|| {
                    let mut shapes = std::collections::HashMap::new();
                    for x in &c.shapes {
                        shapes.entry(x.section.as_str()).or_insert(x);
                    }
                    shapes
                });
                out.extend(shapes.get(s.id.as_str()).copied());
            }
        }
        out
    }

    /// Every section not solved in a weather case it is drawn in, drawn
    /// in its place ([`Model::unsolved_drawn`]): the
    /// section, the case, the drawing.
    pub fn unsolved_shown(&self, case: usize) -> Vec<(String, usize, UnsolvedDrawn)> {
        let mut out = Vec::new();
        for s in &self.line.sections {
            for k in self.section_cases(&s.id, case) {
                if let Some(d) = self.unsolved_drawn(&s.id, k) {
                    out.push((s.id.clone(), k, d));
                }
            }
        }
        out
    }

    /// The project's session (edited, or read only for a viewer).
    pub fn session(&self) -> Option<&ohl_session::Session> {
        match &self.editing {
            Ok(e) => Some(&e.session),
            Err(_) => self.viewer_session.as_ref(),
        }
    }

    /// The user's name: in the project edited, on the server joined, else
    /// the login name.
    pub fn user_name(&self) -> String {
        if let Some(r) = &self.remote {
            return r.link.user.clone();
        }
        match &self.editing {
            Ok(e) => e.user.clone(),
            Err(_) => self.sources.user.clone().unwrap_or_else(crate::files::user),
        }
    }

    /// The project line worked on (empty: a line file, no project).
    pub fn project_line(&self) -> String {
        self.session()
            .map(|s| s.current_line().to_owned())
            .unwrap_or_default()
    }

    /// Works on project line `name` from now on (this user only; nothing
    /// changes for the others): the line is read, resolved and solved
    /// again; shown next to it, the line left.
    pub fn switch_line(&mut self, name: &str) -> Result<String, String> {
        let from = self.project_line();
        if from == name {
            return Ok(String::new());
        }
        let user = self.editing.as_ref().ok().map(|e| e.user.clone());
        // Each branch keeps its ticks.
        self.keep_ticks();
        let chosen = self.ticks().is_some() || self.branch_ticks.contains_key(name);
        let ticks = self.first_ticks(name);
        let session = match &mut self.editing {
            Ok(e) => &mut e.session,
            Err(why) => self.viewer_session.as_mut().ok_or_else(|| why.clone())?,
        };
        // Each project line has its library files: read again when they
        // differ.
        let files = |s: &ohl_session::Session| {
            PROJECT_LIBRARIES
                .iter()
                .map(|(k, _)| s.library_files(k).unwrap_or_default())
                .collect::<Vec<_>>()
        };
        let before = files(session);
        session.select_line(name).map_err(|e| e.to_string())?;
        // A branch over routes reads the routes it does not cover live
        // when worked on (O17 R3): taken from their mains now.
        let mut live = String::new();
        if let Some(user) = &user
            && self.remote.is_none()
            && session.route_branches().is_ok_and(|b| b.contains_key(name))
        {
            match session.refresh_route_branch(user, name) {
                Ok(l) if !l.live.is_empty() => {
                    live = format!(
                        "; routes {} read live from their mains",
                        l.live.iter().cloned().collect::<Vec<_>>().join(", ")
                    );
                }
                Ok(_) => {}
                Err(e) => live = format!("; the other routes not read live: {e}"),
            }
        }
        let libraries_differ = files(session) != before;
        if let Some(r) = &mut self.remote {
            r.link.line = name.to_owned();
        }
        // Its own routes ticked, before anything of it is solved
        // ([`crate::branch_ticks`]); not a choice of the user's when none
        // was made on the branch left either.
        let routes_before = self.work_routes.clone();
        let said = self.routes_chosen_for_you.take();
        if let Err(e) = self.put_ticks(&ticks) {
            live.push_str(&format!("; the routes you edit not kept: {e}"));
        }
        if !chosen {
            self.every_route = false;
            self.routes_chosen_for_you = said.map(|said| {
                if self.work_routes == routes_before {
                    said
                } else {
                    crate::first_routes::said(
                        &self.work_routes,
                        self.all_routes().len(),
                        &format!(", those branch {name} covers"),
                    )
                }
            });
        }
        self.other_lines.retain(|o| o.name != name);
        let started = Instant::now();
        if libraries_differ {
            self.refresh_project_libraries()?;
        } else {
            self.reread_line()?;
        }
        Ok(format!(
            "working on branch {name} now (read in {:.0?}; weather cases solving){live}",
            started.elapsed()
        ))
    }

    /// Reads the session's line again (another project line chosen, or
    /// renamed or deleted by someone else): its structure types resolved
    /// with the libraries in use (those of a line chosen with other
    /// library files are read again first, [`Model::switch_line`]) and
    /// its weather cases solved in the background, those shown first (as
    /// when the project opens). The project lines shown next to it are
    /// kept as solved. Cost: resolving the line (milliseconds); the views
    /// show it at once, the wires as each case is solved.
    pub fn reread_line(&mut self) -> Result<(), String> {
        let stored = self.session().map(|s| s.export()).ok_or("no project")?;
        let mut line = match &self.types {
            Some((s, i)) => stored
                .resolve_with(s, i, Some(&self.resolve_cache))
                .map_err(|e| e.to_string())?,
            None => stored,
        };
        let cases: Vec<WeatherCase> = self.cases.iter().map(|c| c.case.clone()).collect();
        line.set_weather_cases(&cases);
        crate::structure_reference::check(self, &mut line);
        // Solutions of the line left are dropped, those under way too.
        self.solving.clear();
        self.line_version += 1;
        self.cases = cases
            .into_iter()
            .map(|c| Solved::pending(c).into())
            .collect();
        self.line = line.into();
        self.now_in_step(false);
        Ok(())
    }

    /// Reads project lines `names` again where they are shown (another
    /// user changed them).
    pub fn refresh_lines(&mut self, names: &[String]) {
        for name in names {
            let Some(k) = self.other_lines.iter().position(|o| &o.name == name) else {
                continue;
            };
            let color = self.other_lines.remove(k).color;
            match self.show_line(name) {
                Ok(_) => {
                    if let Some(o) = self.other_lines.last_mut() {
                        o.color = color;
                    }
                    let last = self.other_lines.pop().expect("just shown");
                    self.other_lines.insert(k.min(self.other_lines.len()), last);
                }
                Err(e) => log::warn!("branch {name}: {e}"),
            }
        }
    }

    /// The libraries of project line `name` where its library files
    /// differ from the line worked on's: its wire library, its structure
    /// types and insulators (written to a working folder of its own and
    /// read), and which kinds differ. With its routes' versions of an entry,
    /// which its line names (2026-12-31; before, reading it stopped at them).
    ///
    /// Expected cost: comparing the files' texts; reading the libraries
    /// that differ (milliseconds to a second for many structure types).
    pub fn line_libraries(&self, name: &str) -> Result<LineLibraries, String> {
        let session = self.session().ok_or("open a project to show its lines")?;
        let differ = |kind: &str| -> Result<Option<Vec<(String, String)>>, String> {
            let theirs = session
                .line_engine_library_files(name, kind)
                .map_err(|e| e.to_string())?;
            let ours = (session.engine_library_files(kind)).map_err(|e| e.to_string())?;
            Ok((theirs != ours).then_some(theirs))
        };
        let folder: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let work = library_workdir(&self.sources.file)
            .with_extension("lines")
            .join(folder);
        let write = |kind: &str, files: &[(String, String)]| -> Result<PathBuf, String> {
            let dir = work.join(kind);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            for (n, t) in files {
                // Never a path out of the folder, whatever the session hands.
                if !ohl_session::safe_file_name(n) {
                    return Err(format!("library file \"{n}\": not a plain file name"));
                }
                std::fs::write(dir.join(n), t).map_err(|e| format!("{n}: {e}"))?;
            }
            Ok(dir)
        };
        let mut out = LineLibraries::default();
        if let Some(files) = differ("cables")? {
            let dir = write("cables", &files)?;
            out.cables =
                Some(ohl_cables::Library::load(&dir).map_err(|e| format!("{name}, wires: {e}"))?);
            out.kinds.push("wires");
        }
        let (structures, insulators) = (differ("structures")?, differ("insulators")?);
        let (poles, models, sections) =
            (differ("poles")?, differ("femodels")?, differ("sections")?);
        let beside = poles.is_some() || models.is_some() || sections.is_some();
        let of =
            |kind: &str| (session.line_engine_library_files(name, kind)).map_err(|e| e.to_string());
        if structures.is_some() || insulators.is_some() || beside {
            // (The poles and models beside the types that name them. Types
            // the project does not hold: read where the line's are.)
            let all = of("structures")?;
            let sdir = if structures.is_none() && (!beside || all.is_empty()) {
                structures_dir(&self.sources)
            } else {
                write("structures", &[all, of("poles")?, of("femodels")?].concat())?
            };
            let idir = match &insulators {
                Some(f) => write("insulators", f)?,
                None => insulators_dir(&self.sources),
            };
            let s = ohl_structures::StructureLibrary::load_dir(&sdir)
                .map_err(|e| format!("{name}, structure types: {e}"))?;
            let i = ohl_structures::InsulatorLibrary::load_dir(&idir)
                .map_err(|e| format!("{name}, insulators: {e}"))?;
            if structures.is_some() || beside {
                let ours =
                    (session.engine_library_files("structures")).map_err(|e| e.to_string())?;
                let ours: std::collections::BTreeSet<_> = ours.into_iter().collect();
                out.drawn = Some(crate::own_types::DrawnFrom {
                    types: s.clone(),
                    insulators: i.clone(),
                    sections: match &sections {
                        Some(f) if f.is_empty() => sections_dir(&self.sources),
                        Some(f) => write("sections", f)?,
                        None => self.sections_folder(),
                    },
                    changed: (structures.iter().flatten())
                        .filter(|f| !ours.contains(*f))
                        .map(|(n, _)| n.clone())
                        .collect(),
                    beside,
                });
            }
            for (differs, kind) in [
                (structures.is_some(), "structure types"),
                (insulators.is_some(), "insulators"),
                (poles.is_some(), "poles"),
                (models.is_some(), "structure models"),
                (sections.is_some(), "cross-sections"),
            ] {
                if differs {
                    out.kinds.push(kind);
                }
            }
            if structures.is_some() || insulators.is_some() {
                out.types = Some((s, i));
            }
        }
        Ok(out)
    }

    /// The branch `name` as it is, read with its own library files and its
    /// routes' releases, and those of its libraries that differ from the line
    /// worked on's ([`Model::line_libraries`]).
    pub fn branch_line(&self, name: &str) -> Result<(Line, LineLibraries), String> {
        let session = self.session().ok_or("open a project to show its lines")?;
        let stored = session.line_named(name).map_err(|e| e.to_string())?.clone();
        let own = self.line_libraries(name)?;
        // (The structures that are those of the line worked on taken as
        // merged with their types before.)
        let line = match (&own.types, &self.types) {
            (Some((s, i)), _) => stored.resolve(s, i).map_err(|e| e.to_string())?,
            (None, Some((s, i))) => stored
                .resolve_with(s, i, Some(&self.resolve_cache))
                .map_err(|e| e.to_string())?,
            (None, None) => stored,
        };
        Ok((line, own))
    }

    /// Shows project line `name` next to the line worked on (solved in
    /// every weather case).
    pub fn show_line(&mut self, name: &str) -> Result<String, String> {
        if self.other_lines.iter().any(|o| o.name == name) {
            return Ok(String::new());
        }
        let started = Instant::now();
        // Its own libraries where its library files differ (tracked with
        // it like its objects).
        let (mut line, own) = self.branch_line(name)?;
        let weather: Vec<WeatherCase> = self.cases.iter().map(|c| c.case.clone()).collect();
        line.set_weather_cases(&weather);
        // Solved case by case when wanted, in the background
        // ([`Model::want_others`]).
        let cases: Vec<Solved> = weather.into_iter().map(Solved::pending).collect();
        let cables_changed: std::collections::BTreeSet<String> = match &own.cables {
            Some(lib) => line
                .sections
                .iter()
                .map(|s| s.cable.clone())
                .filter(|c| lib.get(c) != self.library.get(c))
                .collect(),
            None => Default::default(),
        };
        let own_types =
            (own.drawn.as_ref()).and_then(|d| crate::own_types::OwnTypes::of(self, &line, d));
        let differs = crate::own_types::differences(
            &self.line,
            &line,
            &cables_changed,
            own_types.as_ref(),
            self.types.as_ref().map(|t| &t.0),
        );
        // A colour no line shown has yet.
        let color = OTHER_COLORS
            .iter()
            .copied()
            .find(|c| self.other_lines.iter().all(|o| o.color != *c))
            .unwrap_or(OTHER_COLORS[self.other_lines.len() % OTHER_COLORS.len()]);
        let text = format!(
            "branch \"{name}\" shown (read in {:.1?}): {} section(s), {} structure(s) \
             differ from the line worked on{}; solving the cases shown{}{}",
            started.elapsed(),
            differs.sections.len(),
            differs.structures.len(),
            if own.kinds.is_empty() {
                String::new()
            } else {
                format!(" (its own library files: {})", own.kinds.join(", "))
            },
            if self.working_on().is_some() {
                " on the routes worked on (its wires on other routes not calculated, not drawn)"
            } else {
                ""
            },
            if line.reference.is_some() || line.has_foot_movements() {
                format!("; {OTHER_LINE_AS_DRAWN}")
            } else {
                String::new()
            }
        );
        self.other_lines.push(OtherLine {
            name: name.to_owned(),
            line: line.into(),
            cases: cases.into_iter().map(Into::into).collect(),
            color,
            serial: next_serial(),
            differs,
            differs_for: self.line_version,
            solving: Vec::new(),
            library: own.cables,
            cables_changed,
            own_types,
            part: None,
            solved_from: Default::default(),
        });
        self.bodies_with_legs();
        Ok(text)
    }

    /// The project line's library files written again as working copies
    /// and read again (another project line chosen, a library change
    /// undone or redone, a merge).
    pub fn refresh_project_libraries(&mut self) -> Result<String, String> {
        let session = match &mut self.editing {
            Ok(e) => &mut e.session,
            Err(why) => self.viewer_session.as_mut().ok_or_else(|| why.clone())?,
        };
        let (dir, known) = project_libraries(&mut self.sources, session, false, &mut |_| {})?;
        self.library_dir = Some(dir);
        self.library_copy = std::sync::Arc::new(known);
        self.reload_libraries()
    }

    /// Reads the libraries again (wires, structure types, insulators,
    /// weather cases) after one was edited, resolves the line again and
    /// solves the cases shown that were solved (decided 2026-11-18: before,
    /// every case); the others are solved when shown or asked for (a
    /// check: [`Model::ensure_solved`]), the few shown just before in the
    /// background once the edits have settled ([`Model::catch_up`]).
    /// Nothing changes when one does not load.
    pub fn reload_libraries(&mut self) -> Result<String, String> {
        let started = Instant::now();
        // The weather case file may have been written even when the
        // libraries then do not load (the revision stays): its groups
        // are read again in any case.
        self.kept.case_groups.forget();
        self.restore_libraries()?;
        let stored = match self.session() {
            Some(s) => s.export(),
            None => load_line(&self.sources.file, None)?.0,
        };
        let types = Some(load_types(&self.sources, self.session())?);
        // (The structures merged with their types kept for the next edits,
        // as when the project opens.)
        let resolve_cache = ohl_line::library::ResolveCache::default();
        let mut line = match &types {
            Some((s, i)) => stored
                .resolve_with(s, i, Some(&resolve_cache))
                .map_err(|e| e.to_string())?,
            None => stored,
        };
        let library =
            ohl_cables::Library::load(&library_path(&self.sources)).map_err(|e| e.to_string())?;
        let cases = load_cases(&self.sources)?;
        line.set_weather_cases(&cases);
        // The reference state of the structures checked with them.
        let shown: Vec<WeatherCase> = cases.iter().cloned().map(as_shown).collect();
        // Each section's own case: the display cases (by name) as before.
        let own = line
            .reference
            .as_ref()
            .is_some_and(|r| r.each_section)
            .then(|| {
                let line_case = self.line_case().and_then(|k| cases.get(k));
                crate::structure_reference::conditions_of(&line, &cases, line_case)
            });
        crate::structure_reference::check_kept(
            &mut line,
            &library,
            types.as_ref().map(|(t, _)| t),
            &self.sections_folder(),
            &shown,
            &mut Default::default(),
            own.as_ref(),
        );
        // The cases solved before (by name, and the first) and shown
        // (the cases an edit re-solves at once: decided 2026-11-18, a
        // library change re-solved every case before), at once; the others
        // when shown or asked for, the few shown just before in the
        // background once the edits have settled ([`Model::catch_up`]).
        let live = self.live_cases();
        let was: Vec<String> = self
            .cases
            .iter()
            .enumerate()
            .filter(|(k, c)| c.answered() && live.contains(k))
            .map(|(_, c)| c.case.name.clone())
            .collect();
        self.edited_at = Some(Instant::now());
        self.solving.clear();
        self.line_version += 1;
        self.revisions.libraries += 1;
        let old = std::mem::take(&mut self.cases);
        self.line = line.into();
        self.library = library;
        // On the routes worked on, as the display solves them.
        let part = self.worked_part();
        let on = part.as_ref().map_or(&*self.line, |p| &p.line);
        // (On a large line, as the views show it: in the background.)
        let by_view = self.by_view();
        self.cases = cases
            .into_iter()
            .enumerate()
            .map(|(k, c)| {
                let c = as_shown(c);
                if !by_view && (k == 0 || was.contains(&c.name)) {
                    let before = old.iter().find(|o| o.case.name == c.name);
                    let mut s = Solved::on_part(on, &self.library, c, part.clone(), None);
                    // Sections that stop solving keep their last shape.
                    if let Some(o) = before {
                        s.inherit(o);
                    }
                    s.into()
                } else {
                    Solved::pending(c).into()
                }
            })
            .collect();
        // Project lines shown: solved again in the new cases.
        let others: Vec<String> = self.other_lines.drain(..).map(|o| o.name).collect();
        self.model_files = types
            .as_ref()
            .map(|(t, _)| crate::model_files::Stamps::of(t))
            .unwrap_or_default();
        self.bodies = drawn_bodies(types.as_ref(), &self.sections_folder());
        self.set_types(types);
        self.bodies_with_legs();
        self.resolve_cache = resolve_cache;
        self.reference_part().1.forget();
        self.now_in_step(false);
        let failed: usize = self.cases.iter().map(|c| c.failed.len()).sum();
        for name in others {
            if let Err(e) = self.show_line(&name) {
                log::warn!("branch {name}: {e}");
            }
        }
        let solved = self.cases.iter().filter(|c| c.answered()).count();
        Ok(format!(
            "libraries read again, {solved} of {} weather cases solved in {:.1?} (the others \
             when shown, asked for, or once the edits settle){}",
            self.cases.len(),
            started.elapsed(),
            if failed > 0 {
                format!(" — {failed} sections or jumpers failed")
            } else {
                String::new()
            }
        ))
    }
}

/// What [`read_cloud`] read of a point cloud.
#[derive(Debug)]
pub struct CloudRead {
    /// The point cloud read (`FILE.ohl` or `FILE.ohl#name`), none: none.
    pub cloud: Option<String>,
    /// The points shown (thinned by class to the point budget).
    pub points: Vec<LidarPoint>,
    /// Points per class of the whole cloud.
    pub class_counts: Vec<(u8, u64)>,
    /// Withheld points per class (O41: gone for every view and check,
    /// said by each).
    pub withheld_counts: Vec<(u8, u64)>,
    /// The points per class are left to be read after the opening
    /// ([`crate::cloud_counts`]): none of the two above is known.
    pub counts_wait: Option<crate::cloud_counts::CountsWait>,
    /// The points of the whole cloud ([`Model::cloud_points`]).
    pub cloud_points: u64,
    /// The class scheme: this user's, else the cloud's own, else the
    /// standard classes.
    pub scheme: ohl_lidar::ClassScheme,
    /// The one meant could not be read ([`Model::scheme_failed`]).
    pub scheme_failed: Option<String>,
    /// The ground from the cloud's ground classes along the line
    /// (asked for with `need_ground`, and enough of them).
    pub ground: Option<std::sync::Arc<Terrain>>,
    /// The ground asked for is left to be made after the opening
    /// ([`Sources::ground_later`]).
    pub ground_later: bool,
    /// What the project file said of the cloud before it was read.
    pub seen: crate::cloud_watch::Seen,
}

/// A survey file's points and how the class scheme's survey codes sort
/// them ([`ohl_lidar::survey::split`]).
#[derive(Debug, Clone)]
pub struct Survey {
    /// Every point read, with its code and breakline.
    pub points: Vec<ohl_terrain::SurveyPoint>,
    /// Sorted: the targets and the codes not mapped (its ground points
    /// dropped once triangulated: [`Survey::points`] holds them).
    pub split: ohl_lidar::survey::SurveySplit,
    /// The codes of the file (as written, trimmed) with their points.
    pub codes: Vec<(String, usize)>,
    /// The surface of the project the points are kept with (O28, its
    /// question 1) and every point as kept there, those turned off and
    /// filtered out on import too (O37): [`Survey::points`] holds those
    /// on. None: a survey file.
    pub kept: Option<(String, ohl_session::survey::StoredSurvey)>,
}

impl Survey {
    /// Reads the survey file `path`.
    pub fn read(path: &std::path::Path) -> Result<Vec<ohl_terrain::SurveyPoint>, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        ohl_terrain::read_points(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// `points` sorted by `scheme`'s survey codes, and the ground
    /// triangulated from those that stay ground (no maximum side, as a
    /// survey file always was).
    pub fn build(
        points: Vec<ohl_terrain::SurveyPoint>,
        scheme: &ohl_lidar::ClassScheme,
    ) -> Result<(Self, Terrain), String> {
        let mut split = ohl_lidar::survey::split(&points, scheme, "ground");
        let ground = Terrain::from_points(&split.ground, None).map_err(|e| e.to_string())?;
        // Not kept: the points are (no second copy held).
        split.ground = Vec::new();
        Ok((Self::build_codes(points, split), ground))
    }

    /// The survey points kept with surface `name` (O28 question 1): those
    /// on sorted by `scheme`'s survey codes and the ground triangulated
    /// from those that stay ground (with the surface's longest side), as
    /// [`Survey::build`] does a survey file's.
    pub fn from_kept(
        name: &str,
        kept: ohl_session::survey::StoredSurvey,
        scheme: &ohl_lidar::ClassScheme,
    ) -> Result<(Self, Terrain), String> {
        use ohl_session::survey::State;
        let on: Vec<ohl_terrain::SurveyPoint> = kept
            .points
            .iter()
            .filter(|p| p.state == State::On)
            .map(ohl_session::survey::SurveyRow::point)
            .collect();
        let mut split = ohl_lidar::survey::split(&on, scheme, "ground");
        let ground = Terrain::from_points(&split.ground, kept.max_edge).map_err(|e| {
            format!(
                "surface {name}: {} of {} survey points stay ground — no terrain from them: {e}",
                split.ground.len(),
                kept.points.len()
            )
        })?;
        split.ground = Vec::new();
        let mut survey = Self::build_codes(on, split);
        survey.kept = Some((name.to_owned(), kept));
        Ok((survey, ground))
    }

    /// The survey from its points and their sorting (the codes counted).
    fn build_codes(
        points: Vec<ohl_terrain::SurveyPoint>,
        split: ohl_lidar::survey::SurveySplit,
    ) -> Self {
        let mut codes: std::collections::BTreeMap<String, usize> = Default::default();
        for p in &points {
            let c = p.code.trim();
            if !c.is_empty() {
                *codes.entry(c.to_owned()).or_default() += 1;
            }
        }
        Self {
            points,
            split,
            codes: codes.into_iter().collect(),
            kept: None,
        }
    }

    /// The survey points left out of both the terrain and the targets
    /// (turned off, filtered out on import), said wherever a check reads
    /// the survey (O37: never silently gone); none: none left out.
    pub fn left_out_note(&self) -> Option<String> {
        let [_, off, filtered] = self.kept.as_ref()?.1.counts();
        if off + filtered == 0 {
            return None;
        }
        Some(format!(
            "NOT ON THE SAFE SIDE: {off} survey point(s) turned off and {filtered} filtered out \
             on import are in neither the terrain nor the targets — a point left out that is \
             real ground or a real obstacle higher than the terrain kept would be nearer the \
             wires than checked; safe when each was a wrong point (a mis-measurement, a \
             duplicate) or lies away from the line — the list is in Terrain › Survey points"
        ))
    }

    /// Every note of the survey: how its codes sorted it, what was left
    /// out.
    pub fn notes(&self) -> Vec<String> {
        let mut notes = self.split.notes();
        notes.extend(self.left_out_note());
        notes
    }
}

/// That the point cloud's own class scheme does not read, and why.
fn own_failed(e: &str) -> String {
    format!("the point cloud's class scheme is not used ({e})")
}

/// This user's class scheme, if chosen (an empty path: the cloud's own,
/// none here); not read: said, none, and why in `failed`.
fn user_scheme(
    sources: &Sources,
    failed: &mut Option<String>,
    step: &mut dyn FnMut(String),
) -> Option<ohl_lidar::ClassScheme> {
    let p = sources
        .class_scheme
        .as_ref()
        .filter(|p| !p.as_os_str().is_empty())?;
    match ohl_lidar::ClassScheme::load(p) {
        Ok(s) => {
            step(format!("class scheme {}: {}", s.name, p.display()));
            *failed = None;
            Some(s)
        }
        Err(e) => {
            let why = format!("class scheme not read: {e}");
            step(why.clone());
            *failed = Some(why);
            None
        }
    }
}

/// The point cloud of `sources` (given, else the project's own) read for
/// `line` with its `origin`: the points shown, the classes, the scheme,
/// and the ground from the ground classes when `need_ground`. Run when
/// the project opens and again after a LiDAR import (decided 2026-11-14:
/// no longer the whole project opened again); `step` hears what it did.
///
/// Expected cost: ~1 s per 10⁷ points decoded; exit clause 10 min.
pub fn read_cloud(
    sources: &Sources,
    line: &Line,
    origin: [f64; 3],
    mut need_ground: bool,
    step: &mut dyn FnMut(String),
) -> Result<CloudRead, String> {
    let mut ground: Option<std::sync::Arc<Terrain>> = None;
    let mut ground_later = false;
    let cloud = match &sources.pointcloud {
        Some(c) => Some(c.clone()),
        // (Whether it has one is not known: not taken for none.)
        None if ohl_core::files::is_project_file(&sources.file) => {
            let clouds = ohl_pointcloud::of_spec::clouds_of(&sources.file)?;
            let own = sources.file.display().to_string();
            let chosen = sources.cloud.as_ref();
            if let Some(n) = chosen.filter(|n| !clouds.contains(n)) {
                step(format!(
                    "the point cloud \"{n}\", chosen on this computer, is not in the project"
                ));
            }
            match (&clouds[..], chosen.filter(|n| clouds.contains(n))) {
                ([], _) => None,
                ([_], _) => Some(own),
                (_, Some(n)) => Some(format!("{own}#{n}")),
                // (Never one nobody chose, `crate::cloud_choice`.)
                (_, None) => {
                    crate::cloud_choice::words(&clouds)
                        .into_iter()
                        .for_each(&mut *step);
                    None
                }
            }
        }
        None => None,
    };
    let mut seen = crate::cloud_watch::Seen::now(&sources.file, cloud.as_deref())?;
    if cloud.is_none() {
        // (None is read here: one that came just now is another one.)
        seen.mark = None;
    }
    let mut points = Vec::new();
    let mut class_counts: Vec<(u8, u64)> = Vec::new();
    let mut counts_wait = None;
    let mut cloud_points = 0;
    let mut scheme = ohl_lidar::ClassScheme::asprs();
    let mut scheme_failed = None;
    // No point cloud: this user's scheme still sorts a survey's codes (O28).
    if cloud.is_none()
        && let Some(s) = user_scheme(sources, &mut scheme_failed, step)
    {
        scheme = s;
    }
    if let Some(spec) = cloud.clone() {
        let t = Instant::now();
        // A project's cloud or a COPC file.
        let source = ohl_pointcloud::open_source(&spec)?;
        let total = source.points().unwrap_or(0);
        cloud_points = total;
        let (file, _) = ohl_lidar::cloud_spec(&spec);
        let of_project = !ohl_pointcloud::copc::is_copc(file);
        // A large cloud of a project: none of its points is read here
        // (the sample of the whole cloud grew with it: 15 million points
        // decoded of 945 million, 10 to 20 s; some 4 minutes for a country
        // of 15 billion). What is drawn and worked out reads it by place.
        // Nor are its blocks looked over: its index and its points per
        // class come after the opening (`crate::cloud_counts`).
        let streamed = of_project && sources.streamed_above.is_some_and(|most| total > most);
        // A project's cloud of an earlier build: the index of its blocks
        // made once, so that what follows looks up its blocks from it.
        let without_index = of_project
            && ohl_pointcloud::Store::open(file)
                .and_then(|s| s.has_index())
                .is_ok_and(|has| !has);
        if streamed {
            counts_wait = Some(if without_index {
                crate::cloud_counts::CountsWait::Indexing
            } else {
                crate::cloud_counts::CountsWait::Counting
            });
        } else if without_index && let Ok(store) = ohl_pointcloud::Store::open(file) {
            let t = Instant::now();
            match store.index_blocks() {
                Ok(_) => step(format!(
                    "the point cloud's index of blocks made in {:.1?} (once)",
                    t.elapsed()
                )),
                Err(e) => step(format!(
                    "the point cloud's blocks are looked up without their index ({e}): \
                     slower on a large cloud"
                )),
            }
        }
        // The cloud's own: one that no longer reads (e.g. an old format
        // kept with the points) never stops the project opening.
        if let Some(text) = source.class_scheme() {
            match ohl_lidar::ClassScheme::parse(&text) {
                Ok(s) => scheme = s,
                Err(e) => {
                    let why = own_failed(&e);
                    step(format!(
                        "{why}: the standard classes; choose one in Class colours"
                    ));
                    scheme_failed = Some(why);
                }
            }
        }
        // This user's scheme (names, roles, colours), if chosen (an empty
        // path: the cloud's own).
        if let Some(s) = user_scheme(sources, &mut scheme_failed, step) {
            scheme = s;
        }
        let ground_classes = scheme.codes_with_role("ground");
        let mut is_ground = [false; 256];
        for &c in &ground_classes {
            is_ground[c as usize] = true;
        }
        // Corridor along the spans' chords.
        let corridor = ohl_lidar::Corridor::along_spans(line, sources.corridor);
        // Every class shown, of the whole cloud: a class of up to
        // SMALL_CLASS points whole, the others every n-th point, n from
        // the cloud's size. (Thinning every class alike and leaving out the
        // ground classes, as before, lost whole classes of a real survey:
        // roads, water, bridges, and classes of 6 to 500 points.)
        let stride = (total as usize / sources.point_budget.max(1)).max(1);
        let known = if streamed {
            None
        } else {
            source.class_counts()
        };
        class_counts = known.clone().unwrap_or_default();
        let mut thinning = Thinning::new(&class_counts, stride);
        // The ground as the surface window builds it from LiDAR.
        let build = crate::surfaces::LidarBuild::default();
        let mut ground_points = ohl_lidar::LowestPerCell::new(Some(build.cell));
        if need_ground
            && sources.ground_later.is_some_and(|most| total > most)
            && if known.is_some() {
                class_counts
                    .iter()
                    .any(|(c, n)| *n > 0 && is_ground[*c as usize])
            } else {
                // (Not counted yet: whether there is a ground point is
                // found when the ground is made.)
                !ground_classes.is_empty()
            }
        {
            step("ground: made from the LiDAR points after the opening, in the background".into());
            ground_later = true;
            need_ground = false;
        }
        let mm = |v: f64, i: usize| ((v - origin[i]) * 1000.0).round() as i32;
        // Exit clause: decoding is ~1 s per 10⁷ points; 10 min is far beyond.
        let budget =
            ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(600));
        let stats = if streamed {
            if need_ground && !ground_classes.is_empty() {
                ground = crate::lidar_edit::ground_of(
                    source.as_ref(),
                    &ground_classes,
                    &corridor,
                    ohl_io::ground_file::in_use(),
                    step,
                )?;
            }
            need_ground = false;
            step(format!(
                "points: {total} in the cloud, read by place as they are drawn or worked out"
            ));
            ohl_pointcloud::Stats::default()
        } else if total <= SAMPLED_ABOVE && known.is_some() {
            // One pass over every point.
            source.visit(None, None, &budget, &mut |x, y, z, c| {
                if thinning.keep(c) {
                    points.push(([mm(x, 0), mm(y, 1), mm(z, 2)], c));
                }
                // The ground surface: ground classes in the corridor.
                if need_ground && is_ground[c as usize] && corridor.contains(x, y) {
                    ground_points.add(x, y, z);
                }
            })?
        } else {
            // A large cloud (or a COPC file): the ground classes in the
            // corridor, then the points shown from the levels of detail —
            // a small part of the data, not every point.
            if need_ground && !ground_classes.is_empty() {
                ground = crate::lidar_edit::ground_of(
                    source.as_ref(),
                    &ground_classes,
                    &corridor,
                    ohl_io::ground_file::in_use(),
                    step,
                )?;
            }
            // (Not from this pass.)
            need_ground = false;
            let whole: Vec<u8> = class_counts
                .iter()
                .filter(|(_, n)| *n <= SMALL_CLASS)
                .map(|(c, _)| *c)
                .collect();
            let mut seen = [0u64; 256];
            let sample =
                source.visit_sample(1.0 / stride as f64, &whole, &budget, &mut |x, y, z, c| {
                    seen[c as usize] += 1;
                    points.push(([mm(x, 0), mm(y, 1), mm(z, 2)], c));
                })?;
            if known.is_none() {
                // Counts estimated from the sample.
                class_counts = (0..=255u8)
                    .filter(|c| seen[*c as usize] > 0)
                    .map(|c| (c, seen[c as usize] * stride as u64))
                    .collect();
            }
            sample
        };
        if !streamed {
            step(format!(
                "points: {} decoded of {} in {:.1?}; {} shown",
                stats.points_read,
                total,
                t.elapsed(),
                points.len(),
            ));
        }
        if need_ground && ground_points.points().len() >= 3 {
            let t = Instant::now();
            let g = ground_points
                .terrain(Some(build.max_edge))
                .map_err(|e| e.to_string())?;
            step(format!(
                "ground: {} triangles from LiDAR in {:.1?}",
                g.num_triangles(),
                t.elapsed()
            ));
            ground = Some(std::sync::Arc::new(g));
        }
    }
    let withheld_counts = match cloud.as_deref().filter(|_| counts_wait.is_none()) {
        Some(spec) => crate::lidar_edit::withheld_of(spec).unwrap_or_else(|e| {
            // (No check runs until they are read, [`Model::checks_wait`].)
            step(format!("point cloud: {e}"));
            counts_wait = Some(crate::cloud_counts::CountsWait::Failed(e));
            Vec::new()
        }),
        None => Vec::new(),
    };
    Ok(CloudRead {
        cloud,
        points,
        class_counts,
        withheld_counts,
        counts_wait,
        cloud_points,
        scheme,
        scheme_failed,
        ground,
        ground_later,
        seen,
    })
}

/// Loads and solves everything; `progress` gets a line per step.
pub fn load(mut sources: Sources, progress: &dyn Fn(String)) -> Result<Model, String> {
    let mut log = Vec::new();
    let step = |m: String, log: &mut Vec<String>| {
        progress(m.clone());
        log.push(m);
    };
    let started = Instant::now();
    let wanted = sources.view.as_ref().and_then(|v| v.line.clone());
    if sources.cloud.is_none() {
        sources.cloud = sources.view.as_ref().and_then(|v| v.cloud.clone());
    }
    let (mut line, mut session) = load_line(&sources.file, wanted.as_deref())?;
    step(
        format!(
            "{}: {} structures, {} sections, {} jumpers",
            line.name,
            line.structures.len(),
            line.sections.len(),
            line.jumpers.len()
        ),
        &mut log,
    );
    // The weather case file: given by the user, else the one the project
    // used last (looked at below).
    if let Some(w) = &sources.weather {
        crate::named_files::give(w);
    }
    let named_weather = match (&sources.weather, &session) {
        (None, Some(s)) => s.setting(WEATHER_SETTING).ok().flatten(),
        _ => None,
    };
    // The project's own libraries.
    let (library_dir, library_copy) = match &mut session {
        Some(s) => {
            let (dir, known) =
                project_libraries(&mut sources, s, true, &mut |m| step(m, &mut log))?;
            (Some(dir), known)
        }
        None => Default::default(),
    };
    let types = Some(std::sync::Arc::new(load_types(&sources, session.as_ref())?));
    // The types' bodies as drawn, their profiles from the section library
    // the structure models read ([`Model::sections_folder`]), made on a
    // thread meanwhile (2026-12-19: 3.9 s after the rest on a country
    // network with the masts' outlines), those of the structures choosing
    // their legs one by one with them ([`Model::bodies_with_legs`]).
    let bodies_job = types.clone().map(|types| {
        let folder = library_dir
            .as_ref()
            .map(|w| w.join(library_folder("sections")))
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| sections_dir(&sources));
        let wanted = leg_keys(&line);
        std::thread::spawn(move || bodies_made(&types, &folder, &wanted))
    });
    // The structures merged with their types kept for the first edits.
    let resolve_cache = ohl_line::library::ResolveCache::default();
    if let Some((structures, insulators)) = types.as_deref() {
        line = line
            .resolve_with(structures, insulators, Some(&resolve_cache))
            .map_err(|e| e.to_string())?;
        let dir = structures_dir(&sources);
        step(
            match &library_dir {
                _ if !dir.is_dir() => format!(
                    "no structure library; the insulators from {}",
                    insulators_dir(&sources).display()
                ),
                Some(w) if dir.starts_with(w) => {
                    "the structure library from the project".to_owned()
                }
                _ => format!("the structure library from {}", dir.display()),
            },
            &mut log,
        );
    }
    let lib_path = library_path(&sources);
    let library = ohl_cables::Library::load(&lib_path).map_err(|e| e.to_string())?;
    for w in ohl_cables::mechanics::library_warnings(&library) {
        log.push(format!("wire library: {w}"));
    }
    step(
        match &library_dir {
            Some(w) if lib_path.starts_with(w) => "wire library from the project".to_owned(),
            _ => format!("wire library {}", lib_path.display()),
        },
        &mut log,
    );
    // The weather case file the project used last, when none is given.
    if sources.weather.is_none()
        && let Some(named) = &named_weather
        && let Ok(p) = remembered_weather(&sources.file, named)
    {
        step(
            format!("weather cases from {} (used last)", p.display()),
            &mut log,
        );
        sources.weather = Some(p);
    }
    // Another than the project names: said, as the results are others.
    let not_read =
        named_weather.and_then(|n| weather_not_read(&sources.file, &n, sources.weather.as_deref()));
    if let Some(said) = &not_read {
        step(said.clone(), &mut log);
    }
    let cases = load_cases(&sources)?;
    // The creep-stretch weather cases, for sections after creep or load.
    line.set_weather_cases(&cases);
    // The reference state of the structures checked before anything is
    // solved (the cases as shown, as the reference solve takes them).
    if line.reference.is_some() || line.has_foot_movements() {
        let shown: Vec<WeatherCase> = cases.iter().cloned().map(as_shown).collect();
        let folder = library_dir
            .as_ref()
            .map(|w| w.join(library_folder("sections")))
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| sections_dir(&sources));
        crate::structure_reference::check_with(
            &mut line,
            &library,
            types.as_deref().map(|(t, _)| t),
            &folder,
            &shown,
        );
        if let Some(n) = line.reference_note() {
            step(n, &mut log);
        }
    }
    let missing = line.missing_condition_cases();
    if !missing.is_empty() {
        step(
            format!(
                "creep-stretch weather cases not in the weather case file: {}",
                missing.join(", ")
            ),
            &mut log,
        );
    }
    // The routes worked on, chosen before anything is solved: only what
    // they need is.
    let opening = {
        let user = sources.user.clone().unwrap_or_else(crate::files::user);
        let set = session.as_ref().and_then(|s| s.working_set(&user).cloned());
        let branch = session.as_ref().map(|s| crate::first_routes::OnBranch {
            name: s.current_line().to_owned(),
            over_routes: s
                .route_branches()
                .unwrap_or_default()
                .into_iter()
                .map(|(name, b)| (name, b.covered))
                .collect(),
        });
        crate::first_routes::opening(
            &line,
            branch.as_ref(),
            sources.view.as_ref(),
            set.as_ref(),
            sources.first_routes,
        )
    };
    if let Some(said) = &opening.said {
        step(said.clone(), &mut log);
    }
    let ground_lines = sources
        .view
        .as_ref()
        .map(|v| v.ground_lines.clone())
        .unwrap_or_default();
    // (What is solved together kept with it for the next routes ticked:
    // 2026-12-19, 101 ms of the first tick on a country network.)
    let (part, joined) = if !opening.routes.is_empty() && !ground_lines.reads_wires() {
        let scope = RoutesOf::of(&line).scope(&opening.routes);
        let index = ohl_line::index::LineIndex::of(&line);
        let joined = std::sync::Arc::new(crate::worked_part::Joined::of(&line, &index));
        let part = crate::worked_part::WorkedPart::of_joined(
            &line,
            &index,
            &scope.sections,
            &scope.jumpers,
            &joined,
        )
        .map(std::sync::Arc::new);
        (part, Some(joined))
    } else {
        (None, None)
    };
    let view_above = sources.first_routes.then_some(crate::view_solves::ABOVE);
    // Only the weather case shown first is solved now; the others when
    // they are shown or a check needs them (Model::want).
    let mut solved = Vec::new();
    let others = cases.len().saturating_sub(1);
    // A case without a direction from the right (the file's side is not
    // used), one with its own direction as given.
    for (k, case) in cases.into_iter().enumerate() {
        let case = as_shown(case);
        if k > 0 {
            solved.push(Solved::pending(case));
            continue;
        }
        // A large line in the window: solved for the views, as they show it
        // ([`crate::view_solves`]).
        if view_above.is_some_and(|n| {
            line.sections.len() > n
                && !ground_lines.reads_wires()
                && part.as_ref().is_none_or(|p| p.sections.len() > n)
        }) {
            step(
                format!("case \"{}\": solved where the views show it", case.name),
                &mut log,
            );
            solved.push(Solved::pending(case));
            continue;
        }
        let t = Instant::now();
        let name = case.name.clone();
        // As it is drawn (as it is given, 2026-12-15).
        let on = part.as_ref().map_or(&line, |p| &p.line);
        let one = Solved::on_part(on, &library, case, part.clone(), None);
        step(
            format!(
                "case \"{name}\" solved{} in {:.0?}{}",
                match &part {
                    Some(p) => format!(
                        " on the routes worked on ({} of {} sections)",
                        p.sections.len(),
                        line.sections.len()
                    ),
                    None => String::new(),
                },
                t.elapsed(),
                if one.failed.is_empty() {
                    String::new()
                } else {
                    format!(" — {} failed", one.failed.len())
                }
            ),
            &mut log,
        );
        solved.push(one);
    }
    if others > 0 {
        step(
            format!("{others} other weather case(s): solved when shown"),
            &mut log,
        );
    }
    let origin = line.structures.first().map_or([0.0; 3], |s| s.position);
    let mut ground_source = String::new();
    // The survey file's points: triangulated once the class scheme (its
    // survey codes) is known, below.
    let by_survey = sources.terrain.is_some() && !sources.ground_of_view;
    let survey_points = match &sources.terrain {
        Some(p) => {
            if by_survey {
                ground_source = format!("survey file {}", p.display());
            }
            Some(Survey::read(p)?)
        }
        None => None,
    };
    let mut ground: Option<std::sync::Arc<Terrain>> = None;
    // The project's terrain surfaces: the one this user uses is the ground
    // (no ground built from LiDAR then); those shown are read too. This
    // user's choice, else (projects from earlier builds) the project's.
    let mut surface_settings = match &sources.view {
        Some(v) => v.surfaces.clone(),
        None => session
            .as_ref()
            .map(crate::surfaces::SurfaceSettings::read)
            .unwrap_or_default(),
    };
    // Never opened on this computer (a project file, or a copy joined, whose
    // host chose their ground for themselves): the project's. Where settings
    // are kept, nothing is chosen for the user.
    if sources.view.is_none()
        && !by_survey
        && let Some(s) = &session
        && crate::surfaces::of_the_project(&mut surface_settings, s)
        && let Some(n) = &surface_settings.active
    {
        step(
            format!("no ground was chosen on this computer yet: the project's, surface {n}"),
            &mut log,
        );
    }
    let mut other_surfaces = Vec::new();
    // The ground surface's survey points (O28 question 1): sorted once the
    // class scheme is known, below.
    let mut kept_survey = None;
    if let Some(s) = &session
        && !by_survey
        && let Some(name) = &surface_settings.active
    {
        match s.surface_survey(name) {
            Ok(Some(kept)) => {
                ground_source = format!("surface {name}");
                kept_survey = Some((name.clone(), kept));
            }
            Ok(None) => {}
            Err(e) => step(
                format!("surface {name}: survey points not read: {e}"),
                &mut log,
            ),
        }
    }
    // (The ground's own survey points stand before a file's.)
    let survey_points = survey_points.filter(|_| kept_survey.is_none());
    if session.is_some() {
        if !by_survey
            && kept_survey.is_none()
            && let Some(name) = &surface_settings.active
        {
            let t = Instant::now();
            match crate::surfaces::load(&sources.file, name) {
                Ok(g) => {
                    step(
                        format!(
                            "ground: surface {name}, {} triangles, read in {:.1?}",
                            g.num_triangles(),
                            t.elapsed()
                        ),
                        &mut log,
                    );
                    ground_source = format!("surface {name}");
                    ground = Some(std::sync::Arc::new(g));
                }
                Err(e) => step(format!("surface {name} not read: {e}"), &mut log),
            }
        }
        for (name, color) in &surface_settings.shown {
            match crate::surfaces::load(&sources.file, name) {
                Ok(g) => other_surfaces.push(crate::surfaces::OtherSurface {
                    name: name.clone(),
                    terrain: std::sync::Arc::new(g),
                    color: *color,
                }),
                Err(e) => step(format!("surface {name} not read: {e}"), &mut log),
            }
        }
    }
    // Point cloud: given, else the project's own (read again after a
    // LiDAR import, `crate::cloud_reload`).
    let CloudRead {
        cloud,
        points,
        class_counts,
        withheld_counts,
        counts_wait,
        cloud_points,
        scheme,
        scheme_failed,
        ground: lidar_ground,
        ground_later,
        seen: points_seen,
    } = read_cloud(
        &sources,
        &line,
        origin,
        ground.is_none() && !by_survey && kept_survey.is_none(),
        &mut |m| step(m, &mut log),
    )?;
    // The survey file's ground: its points sorted by the scheme's survey
    // codes (O28), those that stay ground triangulated.
    let survey = match survey_points {
        Some(points) => {
            let t = Instant::now();
            let (survey, g) = Survey::build(points, &scheme)?;
            step(
                format!(
                    "{}: {} triangles from {} survey points in {:.1?}",
                    if by_survey { "ground" } else { "survey file" },
                    g.num_triangles(),
                    g.num_points(),
                    t.elapsed()
                ),
                &mut log,
            );
            for n in survey.split.notes() {
                step(n, &mut log);
            }
            if by_survey {
                ground = Some(std::sync::Arc::new(g));
            }
            Some(std::sync::Arc::new(survey))
        }
        None => match kept_survey {
            Some((name, kept)) => {
                let t = Instant::now();
                match Survey::from_kept(&name, kept, &scheme) {
                    Ok((survey, g)) => {
                        step(
                            format!(
                                "ground: surface {name}, {} triangles from {} of its survey \
                                 points in {:.1?}",
                                g.num_triangles(),
                                g.num_points(),
                                t.elapsed()
                            ),
                            &mut log,
                        );
                        for n in survey.notes() {
                            step(n, &mut log);
                        }
                        ground = Some(std::sync::Arc::new(g));
                        Some(std::sync::Arc::new(survey))
                    }
                    Err(e) => {
                        step(format!("surface {name} not read: {e}"), &mut log);
                        ground_source.clear();
                        None
                    }
                }
            }
            None => None,
        },
    };
    let mut ground_from_lidar = false;
    if ground.is_none()
        && let Some(g) = lidar_ground
    {
        ground = Some(g);
        ground_from_lidar = true;
    }
    if ground_source.starts_with("surface ") {
        surface_settings.lidar = false;
    }
    // The surface of the checks (the project's choice).
    let check_surface = session.as_ref().and_then(crate::surfaces::check_surface);
    let mut check_ground_failed = None;
    let check_ground = match &check_surface {
        None => None,
        Some(n) if Some(n) == surface_settings.active.as_ref() && ground.is_some() => None,
        Some(n) => match crate::surfaces::load(&sources.file, n) {
            Ok(g) => Some(std::sync::Arc::new(g)),
            Err(e) => {
                step(format!("surface of the checks {n} not read: {e}"), &mut log);
                check_ground_failed = Some((n.clone(), e));
                None
            }
        },
    };
    let (editing, viewer_session) = editing(session, sources.user.as_deref());
    let points_percent = sources
        .view
        .as_ref()
        .and_then(|v| v.lidar_percent)
        .or_else(|| {
            editing
                .as_ref()
                .ok()
                .and_then(|e| e.session.setting(LIDAR_PERCENT_SETTING).ok().flatten())
                .and_then(|v| v.parse::<f64>().ok())
        })
        .filter(|v| *v > 0.0 && *v <= 100.0)
        .unwrap_or(DEFAULT_LIDAR_PERCENT);
    // Remember the weather case file with the project.
    if let (Ok(e), Some(p)) = (&editing, &sources.weather) {
        remember_weather(&e.session, p);
    }
    match &editing {
        Ok(e) => step(format!("editing as {}", e.user), &mut log),
        Err(why) => step(format!("read-only: {why}"), &mut log),
    }
    step(format!("ready in {:.1?}", started.elapsed()), &mut log);
    let hidden_classes = sources
        .view
        .as_ref()
        .map(|v| v.hidden_classes.clone())
        .unwrap_or_default();
    let cases_shown = sources
        .view
        .as_ref()
        .map_or_else(CasesShown::default, |v| v.cases_shown);
    let section_display = sources
        .view
        .as_ref()
        .map(|v| v.section_display.clone())
        .unwrap_or_default();
    let backgrounds = crate::backgrounds::load(&sources.file, &mut log);
    let hidden_backgrounds = sources
        .view
        .as_ref()
        .map(|v| v.hidden_backgrounds.clone())
        .unwrap_or_default();
    let profile_ratio = sources
        .view
        .as_ref()
        .and_then(|v| v.profile_ratio)
        .filter(|k| k.is_finite() && *k > 0.0);
    let vegetation_colors = sources
        .view
        .as_ref()
        .and_then(|v| v.vegetation_colors)
        .unwrap_or([crate::scene::GROW_IN, crate::scene::FALL_IN]);
    let hide_other_routes = sources.view.as_ref().is_some_and(|v| v.hide_other_routes);
    let shown_lines = sources
        .view
        .as_ref()
        .map(|v| v.shown_lines.clone())
        .unwrap_or_default();
    // The types' bodies as drawn (made on their thread).
    let (model_files, bodies, type_index) = match bodies_job {
        Some(job) => job.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
        None => Default::default(),
    };
    // (Every structure is placed, every body and every row of the lists
    // made: the types let go, each read again when asked for.)
    let types = types
        .map(|t| std::sync::Arc::try_unwrap(t).unwrap_or_else(|t| (*t).clone()))
        .map(light_types);
    let mut model = Model {
        foundations_copied: None,
        plugin_columns: Vec::new(),
        check_plugins: Vec::new(),
        checks: Vec::new(),
        check_problems: Vec::new(),
        sources,
        line: line.into(),
        cases: solved.into_iter().map(Into::into).collect(),
        ground,
        check_surface,
        scan_times: Default::default(),
        check_ground,
        check_ground_failed,
        ground_source,
        surface_settings,
        other_surfaces,
        cloud,
        backgrounds,
        server_tiles: Default::default(),
        hidden_backgrounds,
        profile_ratio,
        vegetation_colors,
        ground_lines,
        drawings_setting_changed: false,
        work_routes: opening.routes,
        every_route: opening.every,
        ticks_edit: opening.edit,
        branch_ticks: opening.branches,
        route_asked: None,
        routes_chosen_for_you: opening.said,
        hide_other_routes,
        points: points.into(),
        origin,
        scheme,
        survey,
        log,
        not_read,
        library,
        bodies,
        model_files,
        types,
        type_index,
        resolve_cache,
        routes_cache: Default::default(),
        kept: Default::default(),
        editing,
        shown_cases: vec![0],
        own: Default::default(),
        selection_case: None,
        result_case: None,
        selected_also: Vec::new(),
        recently_wanted: Default::default(),
        edited_at: None,
        catch_up_armed: None,
        catch_up_after: (!cfg!(test)).then_some(SETTLE),
        previewing: false,
        whole_wanted: Default::default(),
        in_step: None,
        session_index: None,
        whole_line_edits: false,
        last_edit: Default::default(),
        usage_marks: Default::default(),
        usage_out_of_date: false,
        lost_entries: Default::default(),
        reference_drawn: None,
        other_lines: Vec::new(),
        other_lines_whole: false,
        lines_changed: Vec::new(),
        hidden_classes,
        class_counts,
        withheld_counts,
        counts_wait,
        scheme_failed,
        cloud_points,
        point_entries: Default::default(),
        points_changed: None,
        ground_from_lidar,
        ground_wait: None,
        points_written: None,
        points_seen: Some(points_seen),
        imports: 0,
        surface_read: None,
        ground_not_chosen: false,
        ground_tiles: None,
        revisions: Default::default(),
        points_percent,
        library_dir,
        library_copy: std::sync::Arc::new(library_copy),
        store_owed: false,
        section_display,
        cases_shown,
        viewer_session,
        remote: None,
        solving: Vec::new(),
        view: crate::view_solves::ViewSolves::above(view_above),
        line_version: 0,
        project_version: 0,
    };
    // The line is the session's resolved: in step (O42).
    model.now_in_step(false);
    let lost = model.read_lost_entries();
    model.log.extend(lost);
    // The part solved above is the routes' part at this version.
    model
        .kept
        .worked_part
        .get((model.line_version, model.work_routes.clone()), || part);
    if let Some(joined) = joined {
        model.kept.worked_joined.get(model.line_version, || joined);
    }
    // The sections' display cases of a reference state of each section's
    // own case kept by a project of before 2026-12-06 (not saved with the
    // line then): written into the sections once (one logged command).
    if let Some(said) = crate::structure_reference::restore_own_cases(&mut model) {
        model.log.push(said);
    }
    // The project lines this user showed (those that still exist).
    for name in shown_lines {
        if model
            .session()
            .is_some_and(|s| s.is_line(&name) && s.current_line() != name)
            && let Err(e) = model.show_line(&name)
        {
            log::warn!("branch {name}: {e}");
        }
    }
    // The structures choosing their legs one by one: drawn with them.
    model.bodies_with_legs();
    // (Last: what the opening itself writes does not need the ground.)
    if ground_later {
        model.ground_wait = Some(GroundWait::Making);
    }
    Ok(model)
}

/// The terrain surfaces a check needs by name: those held already, and
/// the project file and the names of those to read on the check's thread
/// ([`Model::held_surfaces`], [`surfaces_read`]).
#[derive(Debug, Clone, Default)]
pub struct NamedSurfaces {
    /// Held: (name, surface).
    pub held: Vec<(String, std::sync::Arc<Terrain>)>,
    /// The project file.
    pub file: std::path::PathBuf,
    /// The names to read from it.
    pub missing: Vec<String>,
}

impl NamedSurfaces {
    /// Those of `model` that `names` call.
    pub fn of(model: &Model, names: impl IntoIterator<Item = String>) -> Self {
        let mut names: Vec<String> = names.into_iter().collect();
        names.sort();
        names.dedup();
        let (held, missing) = model.held_surfaces(&names);
        Self {
            held,
            file: model.sources.file.clone(),
            missing,
        }
    }

    /// All of them, the missing ones read ([`surfaces_read`]).
    pub fn read(&self) -> Vec<(String, std::sync::Arc<Terrain>)> {
        surfaces_read(&self.file, self.held.clone(), &self.missing)
    }
}

/// The surfaces `held` and those called `missing` read from project
/// `file` (one not read is left out: the check notes it as missing).
///
/// Expected cost: reading each missing surface from the project file
/// (about a second per million triangles); run on a check's own thread.
pub fn surfaces_read(
    file: &std::path::Path,
    mut held: Vec<(String, std::sync::Arc<Terrain>)>,
    missing: &[String],
) -> Vec<(String, std::sync::Arc<Terrain>)> {
    for n in missing {
        match crate::surfaces::load(file, n) {
            Ok(t) => held.push((n.clone(), std::sync::Arc::new(t))),
            Err(e) => log::warn!("terrain surface {n}: {e}"),
        }
    }
    held
}
