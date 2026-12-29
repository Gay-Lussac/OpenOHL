// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The load cases of a design code at many placed structures** (2026-12-23;
//! built, in active development, not approved yet): what the application
//! does for one placed structure (Loads › Make the load cases…, Results ›
//! Run) for all of a line's, side by side.
//!
//! Every step is the application's own function — what the plugin is sent
//! ([`made_cases::sent`]), its answer ([`made_cases::ask`]), the loads
//! ([`PlacedLoads`]), the run ([`placed_run::run`]) — on the line's values as
//! the application reads them from their file: the cases made and the
//! results are the same, whatever the order and however many structures are
//! worked on at once.
//!
//! A structure that cannot be worked out is an [`Outcome::Failed`] of its
//! own with the reason; it never stops the others. **Stop**
//! ([`ManyProgress::stop`]) keeps what is done; the structures not finished
//! are [`Outcome::Stopped`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ohl_core::budget::{Budget, CancelToken};
use ohl_plugins::WasmHost;
use ohl_plugins::structure_load_cases::{PlacedStructure, Proposal};
use ohl_structure_edit::StructureFile;
use ohl_structure_loads::{LoadCaseRecipe, LoadTable, Override, PlacedValues};
use ohl_structures::StructureType;
use ohl_structures::bolts::BoltLibrary;

use crate::line_cases::BodyKind;
use crate::made_cases::{self, Answer, MadeCases, MadeEntries, Offer};
use crate::placed_loads::{LoadsFrom, PlacedLoads, typed_values};
use crate::placed_run;
use crate::{CaseToRun, RunInput, SectionLibrary, StructureRun, cases_to_run};

/// A placed structure of the line.
#[derive(Debug, Clone)]
pub struct Place {
    /// Its structure file.
    pub file: PathBuf,
    /// The line's values at it, as the application reads them.
    values: PlacedValues,
    /// What the user typed over its load table.
    typed: Result<Vec<Override>, String>,
}

impl Place {
    /// The place of `values` with structure file `file`. The values go
    /// through their file's text, as they do to the application; what is
    /// typed over the load table is read from beside the file.
    pub fn new(file: &Path, values: PlacedValues) -> Result<Self, String> {
        let values = PlacedValues::parse(&values.at_needed_version().to_json())?;
        Ok(Self {
            file: file.to_path_buf(),
            typed: typed_values(file, Some(&values.structure), Some(&values.named_alike)),
            values,
        })
    }

    /// The placed structure's id.
    pub fn structure(&self) -> &str {
        &self.values.structure
    }

    /// The line's values at it.
    pub fn values(&self) -> &PlacedValues {
        &self.values
    }
}

/// A structure file as read once for every place that uses it.
struct OpenFile {
    structure: StructureType,
    text: String,
    dir: PathBuf,
    bolts: BoltLibrary,
    /// Why some of its bolt libraries were not read.
    problems: Vec<String>,
}

impl OpenFile {
    fn read(path: &Path) -> Result<Self, String> {
        let f = StructureFile::open(path)?;
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let (bolts, problems) = BoltLibrary::load_all(&[dir.join("Bolts")]);
        Ok(Self {
            structure: f.structure().clone(),
            text: f.text(),
            bolts,
            problems,
            dir,
        })
    }
}

/// Many placed structures and what they share: each structure file read
/// once, the sections, the plugin.
pub struct ManyPlaced<'a> {
    places: Vec<Place>,
    files: BTreeMap<PathBuf, Result<OpenFile, String>>,
    sections: &'a SectionLibrary,
    host: &'a WasmHost,
    offer: &'a Offer,
}

/// How one structure's work ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome<T> {
    /// Worked out.
    Done(T),
    /// It could not be: why. It counts as not checked.
    Failed(String),
    /// Stopped before it was done.
    Stopped,
}

impl<T> Outcome<T> {
    /// What was worked out.
    pub fn done(&self) -> Option<&T> {
        match self {
            Self::Done(t) => Some(t),
            _ => None,
        }
    }
}

/// A run over many structures, watched and stopped from another thread.
#[derive(Debug)]
pub struct ManyProgress {
    started: Instant,
    of: usize,
    /// What each structure is worth in the whole (its estimated seconds).
    work: Vec<f64>,
    done: AtomicUsize,
    work_done: Mutex<f64>,
    token: CancelToken,
}

/// How far a run over many structures is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManyNow {
    /// Structures done (failed ones too).
    pub done: usize,
    /// Of how many.
    pub of: usize,
    /// The share of the work done, 0 to 1.
    pub share: f64,
    /// Seconds since it started.
    pub seconds: f64,
    /// Seconds left, by what the work done took (none: nothing done yet).
    pub left: Option<f64>,
}

impl ManyProgress {
    /// The progress of a run over `work.len()` structures, each worth its
    /// `work` (the estimated time, or 1 each).
    pub fn new(work: Vec<f64>) -> Self {
        Self {
            started: Instant::now(),
            of: work.len(),
            work,
            done: AtomicUsize::new(0),
            work_done: Mutex::new(0.0),
            token: CancelToken::new(),
        }
    }

    /// Asks the run to stop: no structure is started any more, those going
    /// on end at their next iteration and count as not done.
    pub fn stop(&self) {
        self.token.cancel();
    }

    /// Whether it was asked to stop.
    pub fn stopped(&self) -> bool {
        self.token.is_cancelled()
    }

    /// How far it is.
    pub fn now(&self) -> ManyNow {
        let seconds = self.started.elapsed().as_secs_f64();
        let all: f64 = self.work.iter().sum();
        let done = *self.work_done.lock().expect("not poisoned");
        let share = if all > 0.0 {
            (done / all).min(1.0)
        } else {
            0.0
        };
        ManyNow {
            done: self.done.load(Ordering::Relaxed),
            of: self.of,
            share,
            seconds,
            left: (share > 0.0).then(|| seconds * (1.0 - share) / share),
        }
    }

    /// What stops the run, for a solve's budget.
    pub fn token(&self) -> &CancelToken {
        &self.token
    }

    fn one_done(&self, k: usize) {
        self.done.fetch_add(1, Ordering::Relaxed);
        *self.work_done.lock().expect("not poisoned") += self.work.get(k).unwrap_or(&0.0);
    }
}

/// How long a structure's cases take, measured ([`ManyPlaced::measure`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaseTime {
    /// The first case with what is done once (the loads, the model).
    pub first: Duration,
    /// Each further case.
    pub each: Duration,
}

impl CaseTime {
    /// The time of `n` cases.
    pub fn of(self, n: usize) -> Duration {
        self.first + self.each.mul_f64(n.saturating_sub(1) as f64)
    }
}

/// A structure ready to be solved.
struct Ready<'a> {
    file: &'a OpenFile,
    place: &'a Place,
    /// The structure as the line links its points (none: as in its file).
    linked: Option<(StructureType, String)>,
    table: LoadTable,
    recipes: Vec<LoadCaseRecipe>,
    cases: Vec<CaseToRun>,
    extension: Option<&'a str>,
    /// Why the made cases are not the line's of now.
    problem: Option<String>,
}

/// Said for a structure without a design to check.
pub const NO_DESIGN: &str = "its file has no members with cross-sections and no pole to check \
     (level 1 or 2): its load cases can be made, its strength is not checked";

impl<'a> ManyPlaced<'a> {
    /// `places` with the sections of `sections`, the cases of `offer`'s
    /// plugin; each structure file is read once.
    pub fn new(
        places: Vec<Place>,
        sections: &'a SectionLibrary,
        host: &'a WasmHost,
        offer: &'a Offer,
    ) -> Self {
        let mut files = BTreeMap::new();
        for p in &places {
            files
                .entry(p.file.clone())
                .or_insert_with(|| OpenFile::read(&p.file));
        }
        Self {
            places,
            files,
            sections,
            host,
            offer,
        }
    }

    /// The places.
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// The plugin they are asked of.
    pub fn offer(&self) -> &Offer {
        self.offer
    }

    /// What there is to check at place `k` (none: no design) and how many
    /// members its body has.
    pub fn design(&self, k: usize) -> Result<(Option<BodyKind>, usize), String> {
        let t = &self.file(k)?.structure;
        let kind = t.detail().is_design().then(|| {
            if crate::run::has_model(t) {
                BodyKind::Lattice
            } else {
                BodyKind::Pole
            }
        });
        Ok((kind, t.members.len()))
    }

    /// What the plugin proposes for `s`, what it is [`sent`](Self::sent).
    pub fn propose(&self, s: &PlacedStructure) -> Result<Proposal, String> {
        made_cases::propose(self.host, self.offer, s)
    }

    /// The cases the plugin makes for `s` with `entries`.
    pub fn make(&self, s: &PlacedStructure, entries: &MadeEntries) -> Result<MadeCases, String> {
        made_cases::make(self.host, self.offer, s, entries)
    }

    /// Why some bolt libraries beside place `k`'s file were not read (its
    /// results say what they lack).
    pub fn library_problems(&self, k: usize) -> &[String] {
        self.file(k).map_or(&[], |f| &f.problems)
    }

    fn file(&self, k: usize) -> Result<&OpenFile, String> {
        self.files[&self.places[k].file]
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The extension place `k` stands on. One its file does not have: an
    /// error, never the structure without it.
    fn extension(&self, k: usize) -> Result<Option<&str>, String> {
        let t = &self.file(k)?.structure;
        match self.places[k].values.extension.as_deref() {
            Some(e) if t.extension(e).is_none() => {
                Err(format!("its file has no extension \"{e}\""))
            }
            e => Ok(e),
        }
    }

    /// What the plugin is sent of place `k`.
    pub fn sent(&self, k: usize) -> Result<PlacedStructure, String> {
        let (f, v) = (self.file(k)?, &self.places[k].values);
        if v.wire_ends.is_empty()
            && let Some(n) = &v.note
        {
            return Err(n.clone());
        }
        let s = made_cases::sent(&f.structure, &f.dir, self.sections, v, self.extension(k)?)?;
        made_cases::with_parameters(s, Some(&f.dir), &self.offer.by.plugin)
    }

    /// The plugin's proposal for place `k` and the cases with `entries`
    /// (none: the proposal's own). Err: nothing could be sent.
    pub fn ask(&self, k: usize, entries: Option<&MadeEntries>) -> Result<Answer, String> {
        Ok(made_cases::ask(
            self.host,
            self.offer,
            &self.sent(k)?,
            entries,
        ))
    }

    /// Place `k` with its made cases `made` ready to be solved.
    fn ready(&self, k: usize, made: &MadeCases) -> Result<Ready<'_>, String> {
        let (file, place) = (self.file(k)?, &self.places[k]);
        if !file.structure.detail().is_design() {
            return Err(NO_DESIGN.into());
        }
        if made.structure != place.structure() {
            return Err(format!(
                "the load cases are those of {}, not of {}",
                made.structure,
                place.structure()
            ));
        }
        let extension = self.extension(k)?;
        let problem = match self.sent(k) {
            Ok(s) => made.stand(&s, Ok(&self.offer.by)).why(),
            Err(e) => Some(e),
        };
        let loads = PlacedLoads::of(&LoadsFrom {
            structure: &file.structure,
            text: &file.text,
            dir: Some(&file.dir),
            sections: self.sections,
            line: &place.values.values,
            info: Some(&place.values),
            made: Some(made),
            made_is_current: problem.is_none(),
            typed: place.typed.as_ref().map_err(Clone::clone)?,
        });
        // (Its own load cases that do not read would be left out.)
        loads.recipes.map_err(|e| format!("its load cases: {e}"))?;
        let linked =
            placed_run::with_placed_links(&file.structure, &file.text, &place.values.links)?;
        Ok(Ready {
            file,
            place,
            linked,
            cases: cases_to_run(&loads.table, &loads.run_recipes, None),
            table: loads.table,
            recipes: loads.run_recipes,
            extension,
            problem,
        })
    }

    fn solve(
        &self,
        r: &Ready,
        made: &MadeCases,
        cases: &[CaseToRun],
        budget: &Budget,
    ) -> Result<StructureRun, String> {
        let (structure, text) = match &r.linked {
            Some((t, text)) => (t, text),
            None => (&r.file.structure, &r.file.text),
        };
        placed_run::run(
            &RunInput {
                structure,
                text,
                dir: Some(&r.file.dir),
                sections: self.sections,
                table: &r.table,
                recipes: &r.recipes,
                cases,
                extension: r.extension,
                bolts: Some(&r.file.bolts),
                feet: r.place.values.feet.as_ref(),
                legs: Some(&r.place.values.legs),
            },
            budget,
            Default::default(),
            Some(made),
            r.problem.as_deref(),
            &r.place.values.library_cases,
        )
    }

    /// Place `k` with its made cases solved, as the application's Results ›
    /// Run does.
    pub fn run_one(
        &self,
        k: usize,
        made: &MadeCases,
        budget: &Budget,
    ) -> Result<StructureRun, String> {
        let r = self.ready(k, made)?;
        self.solve(&r, made, &r.cases, budget)
    }

    /// How long the cases of place `k` take: its loads and first case, and
    /// each case of its first `few`. Solved once before the clock starts, as
    /// the plugins are loaded once for every structure.
    ///
    /// Expected cost: what `few` cases take, and three times the first.
    pub fn measure(&self, k: usize, made: &MadeCases, few: usize) -> Result<CaseTime, String> {
        let budget = budget_of(1);
        let timed = |n: Option<usize>| {
            let start = Instant::now();
            let r = self.ready(k, made)?;
            let n = n.unwrap_or(1).min(r.cases.len());
            self.solve(&r, made, &r.cases[..n], &budget)?;
            Ok::<_, String>((start.elapsed(), n))
        };
        timed(None)?;
        let (first, _) = timed(None)?;
        let (more, n) = timed(Some(few))?;
        let each = match n {
            0 | 1 => Duration::ZERO,
            n => more.saturating_sub(first) / (n - 1) as u32,
        };
        Ok(CaseTime { first, each })
    }

    /// The structures of `rows` (each a place and its made cases) solved,
    /// `side_by_side` at a time; `keep` takes what is wanted of each run (a
    /// run of a large tower is some tens of MB: it is dropped after). The
    /// outcomes in the order of `rows`.
    ///
    /// Cost: the cases' solves; each structure's cases already share the
    /// cores.
    pub fn run<T: Send>(
        &self,
        rows: &[(usize, &MadeCases)],
        side_by_side: usize,
        progress: &ManyProgress,
        keep: impl Fn(usize, StructureRun) -> T + Sync,
    ) -> Vec<Outcome<T>> {
        let side = side_by_side.max(1);
        let budget = budget_of(side).cancel_token(progress.token.clone());
        let one = |n: usize| {
            let (k, made) = rows[n];
            self.run_one(k, made, &budget)
        };
        run_side_by_side(rows.len(), side, progress, one, |n, run| {
            keep(rows[n].0, run)
        })
    }
}

/// `one` of each of `n` structures, `side_by_side` at a time, stopped and
/// watched by `progress`; `keep` takes what is wanted of each result, which is
/// dropped after. The outcomes in their order; a fault in the program at one
/// structure is that one's.
pub fn run_side_by_side<R, T: Send>(
    n: usize,
    side_by_side: usize,
    progress: &ManyProgress,
    one: impl Fn(usize) -> Result<R, String> + Sync,
    keep: impl Fn(usize, R) -> T + Sync,
) -> Vec<Outcome<T>> {
    crate::in_case_order(n, side_by_side.max(1).min(n), |k| {
        if progress.stopped() {
            return Outcome::Stopped;
        }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(k)))
            .unwrap_or_else(|_| Err("the calculation broke off (a fault in the program)".into()));
        // (Stopped on the way: some of its cases have no result.)
        if progress.stopped() {
            return Outcome::Stopped;
        }
        let out = match r {
            Ok(r) => Outcome::Done(keep(k, r)),
            Err(e) => Outcome::Failed(e),
        };
        progress.one_done(k);
        out
    })
}

/// The budget of a case with `side` structures worked on at once: the
/// application's iterations; its time as many times, so that a case does
/// not end sooner for sharing the cores.
fn budget_of(side: usize) -> Budget {
    Budget::new()
        .max_iterations(placed_run::ITERATIONS)
        .time_limit(placed_run::CASE_TIME * u32::try_from(side).unwrap_or(u32::MAX))
}
