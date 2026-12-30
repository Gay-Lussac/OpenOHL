// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A run: the structure solved, the foundation calculated, the norm asked,
//! on a thread of its own, with progress and Stop.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_core::budget::{Budget, CancelToken};
use ohl_document::{Document, Typed};
use ohl_foundation_calc::giving::with_law;
use ohl_foundation_calc::report::LoadCases;
use ohl_foundation_calc::{Input, Results, calculate, slope, within};
use ohl_foundation_link::check::{Checked, Inside, Norm, check, parameters_file};
use ohl_foundation_link::check_report::{Head, report_headed, typed};
use ohl_foundation_link::stands::strength_known;
use ohl_foundation_link::{
    Ask, Behind, FootMovements, Giving, JointOptions, LoadCaseRecipe, LoadTable, Made, MadeCases,
    OnGiving, PlacedValues, SectionLibrary, Stands, Structure as Solvable, default_budget,
    loads_and_giving,
};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{
    FailedCase, Foot, LOADS_FILE_FORMAT, LOADS_FILE_VERSION, SupportLoads,
};

use crate::notes::Words;

/// The program's name in files and reports.
const SOFTWARE: &str = concat!("ohl-foundation-ui ", env!("CARGO_PKG_VERSION"));

/// A structure as it is now, with all a run needs: a copy of its own, so
/// that it can go on being edited.
pub struct Structure {
    /// Its file's text (`.ohls`).
    pub text: String,
    /// Its folder (a pole or model file it names, its bolts).
    pub dir: Option<PathBuf>,
    /// The cross-section library.
    pub sections: SectionLibrary,
    /// Its load cases.
    pub loads: Loads,
    /// The extension it stands on (none: as written).
    pub extension: Option<String>,
    /// The joint options.
    pub options: JointOptions,
}

/// The load cases of a structure.
pub enum Loads {
    /// Those a design code's plugin made for it at its place in the line.
    Made {
        /// The cases.
        cases: Box<MadeCases>,
        /// The line's values there.
        line: Box<PlacedValues>,
    },
    /// A load table, as its program solves it.
    Table {
        /// The loads.
        table: LoadTable,
        /// The recipes of its cases.
        recipes: Vec<LoadCaseRecipe>,
        /// The line's values at its place (none: on its own).
        line: Option<Box<PlacedValues>>,
    },
}

impl Structure {
    fn solvable<'a>(&'a self, stands: Stands<'a>, cancel: &CancelToken) -> Solvable<'a> {
        let (made, table, behind) = match &self.loads {
            Loads::Made { cases, line } => (
                Some(Made {
                    cases,
                    line,
                    loads_at: &[],
                }),
                None,
                None,
            ),
            Loads::Table {
                table,
                recipes,
                line,
            } => (
                None,
                Some(table),
                Some(Behind {
                    recipes,
                    line: line.as_deref(),
                }),
            ),
        };
        Solvable {
            ask: Ask {
                text: &self.text,
                dir: self.dir.as_deref(),
                sections: &self.sections,
                table,
                behind,
                made,
                extension: self.extension.as_deref(),
                case: None,
                options: self.options,
                stands,
                software: SOFTWARE,
            },
            budget: default_budget().cancel_token(cancel.clone()),
        }
    }
}

/// What a run is asked.
pub struct Question {
    /// The structure under its loads.
    pub structure: Structure,
    /// What it stands on.
    pub foundation: FoundationType,
    /// The ground there.
    pub ground: GroundProfile,
    /// The profiles its stubs and cleats are cut from.
    pub profiles: Profiles,
    /// How far its feet were measured to have moved (a structure in no
    /// line).
    pub feet: Option<FootMovements>,
    /// The feet give under the loads.
    pub feet_give: bool,
    /// The slope as a whole is calculated too, and how long each search for
    /// its worst body may take (none: it is not).
    pub slope: Option<Longest>,
    /// The norm, as [`Norm::find_in`] takes it.
    pub norm: Option<String>,
    /// Where its plugin and its parameter file are looked for.
    pub folders: Vec<PathBuf>,
}

/// How long a search for the worst body of the slope may take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Longest {
    /// So long.
    Given(Duration),
    /// As the estimate of what it searches says, on a computer so many times
    /// as slow as the one measured ([`slope::allowed`]).
    Estimated(f64),
}

/// What it gave.
pub(crate) struct Answer {
    pub foundation: FoundationType,
    pub ground: GroundProfile,
    pub loads: SupportLoads,
    /// What came of it on giving feet, where that was asked.
    pub giving: Option<OnGiving>,
    pub results: Results,
    /// How long the search for the worst body of the slope took, without the
    /// design code's own.
    pub slope_took: Duration,
    pub checked: Option<Checked>,
    /// The parameter file the norm read.
    pub parameters: Option<PathBuf>,
    /// What somebody typed of all it is made from: as typed in its report.
    pub typed: Typed,
}

impl Question {
    /// How a refusal of the calculation is shown: before there are loads.
    fn words(&self) -> Words {
        let mut typed = Typed::default();
        typed.add(&self.foundation);
        typed.add(&self.ground);
        typed.add_file(&self.structure.text);
        match &self.structure.loads {
            Loads::Made { cases, line } => typed.add(&(cases, line)),
            Loads::Table {
                table,
                recipes,
                line,
            } => typed.add(&(table, recipes, line)),
        }
        Words::typed(typed)
    }
}

impl Answer {
    /// The report, the command line's; `first`: what stands at its head;
    /// `not_confirmed`: its ground, where nobody confirmed it.
    pub fn report(
        &self,
        date: &str,
        first: &[String],
        not_confirmed: Option<&str>,
        cases: LoadCases,
    ) -> Document {
        let input = Input {
            foundation: &self.foundation,
            ground: &self.ground,
            loads: &self.loads,
            rotation_limit: None,
            software: SOFTWARE,
        };
        let checks = self.checked.as_slice();
        let head = Head {
            first,
            giving: self.giving.as_ref(),
            not_confirmed,
            cases,
        };
        report_headed(&input, &self.results, checks, date, &head)
    }
}

/// Why the calculation cannot take `foundation` and `ground` under a
/// structure on `feet` (none: it can), without a load: its own words;
/// `give`: nor the feet giving.
pub(crate) fn refused(
    foundation: &FoundationType,
    ground: &GroundProfile,
    feet: &[[f64; 3]],
    pole: Option<f64>,
    give: bool,
) -> Option<String> {
    if feet.is_empty() {
        return None;
    }
    let loads = SupportLoads {
        format: LOADS_FILE_FORMAT.into(),
        version: LOADS_FILE_VERSION,
        software: SOFTWARE.into(),
        structure: HERE.into(),
        feet: (feet.iter().enumerate())
            .map(|(k, position)| Foot {
                id: (k + 1).to_string(),
                position: *position,
                diameter: pole,
                bending_stiffness: None,
            })
            .collect(),
        cases: Vec::new(),
        failed: vec![FailedCase {
            case: "none".into(),
            why: "only looked at".into(),
        }],
        notes: Vec::new(),
    };
    let done = calculate(&Input {
        foundation,
        ground,
        loads: &loads,
        rotation_limit: None,
        software: SOFTWARE,
    });
    let gives = || with_law(foundation, ground, &loads.feet, |_| ());
    (done.map(|_| ()))
        .and_then(|()| if give { gives() } else { Ok(()) })
        .err()
        .map(|e| {
            let mut typed = Typed::default();
            typed.add(foundation);
            typed.add(ground);
            Words::typed(typed).of(&e)
        })
        .map(|e| match e.strip_prefix(&format!("structure {HERE}: ")) {
            Some(words) => words.to_owned(),
            None => e,
        })
}

/// The structure looked at, where the calculation names one.
const HERE: &str = "open here";

/// What a run does, in its order; the last two only where they are asked for.
const STRUCTURE: &str = "the structure under its load cases";
const FOUNDATION: &str = "the foundation";
const SLOPE: &str = "the slope as a whole";
const CHECK: &str = "the check: the structure and the foundation under the norm's factors";

/// Where a run is.
#[derive(Default)]
pub struct At {
    stage: AtomicUsize,
    /// On giving feet: so many of so many runs of the structure are done.
    done: AtomicUsize,
    of: AtomicUsize,
    /// The slope is searched: `done` of `of` searches are done.
    searching: AtomicBool,
    /// Ends the search for the worst body of the slope, and only that.
    no_slope: CancelToken,
}

impl At {
    fn go_to(&self, stage: usize) {
        self.of.store(0, Ordering::Relaxed);
        self.searching.store(false, Ordering::Relaxed);
        self.stage.store(stage, Ordering::Relaxed);
    }

    /// For a run that `cancel` alone stops, the search too.
    pub fn stopped_by(cancel: &CancelToken) -> Self {
        Self {
            no_slope: cancel.clone(),
            ..Self::default()
        }
    }

    /// How many of the searches for the worst body of the slope are done, of how
    /// many (none: it is not searched now).
    pub fn searched(&self) -> Option<[usize; 2]> {
        let of = self.of.load(Ordering::Relaxed);
        let going = self.searching.load(Ordering::Relaxed) && of > 0;
        going.then(|| [self.done.load(Ordering::Relaxed).min(of), of])
    }

    /// So much of it is done.
    fn tell(&self, done: usize, of: usize) {
        self.done.store(done, Ordering::Relaxed);
        self.of.store(of, Ordering::Relaxed);
    }
}

/// Answers `q`; `at`: where it is. None: stopped.
pub(crate) fn answer(q: Question, cancel: &CancelToken, at: &At) -> Option<Result<Answer, String>> {
    // (A solve stopped in the middle gives fewer load cases, not none: what
    // comes after a stop is never taken.)
    let going = || !cancel.is_cancelled();
    let work = || -> Result<Answer, String> {
        let folders: Vec<&Path> = q.folders.iter().map(PathBuf::as_path).collect();
        // (A plugin that is not there is said before anything is solved.)
        let norm = (q.norm.as_deref())
            .map(|n| Norm::find_in(n, &folders))
            .transpose()?;
        let plugin = q.norm.as_deref().map(|n| n.split('/').next().unwrap_or(n));
        let progress = |done: usize, of: usize| at.tell(done, of);
        let stands = Stands {
            moved: q.feet.as_ref(),
            giving: q.feet_give.then_some(Giving {
                foundation: &q.foundation,
                ground: &q.ground,
                progress: Some(&progress),
            }),
        };
        let structure = q.structure.solvable(stands, cancel);
        // (What comes before is said of a file, in the file's keys.)
        let shown = |e: String| q.words().of(&e);
        let (mut loads, giving) =
            loads_and_giving(&structure.ask, &structure.budget).map_err(shown)?;
        strength_known(&mut loads, &q.ground);
        if !going() {
            return Err(String::new());
        }
        at.go_to(1);
        let input = Input {
            foundation: &q.foundation,
            ground: &q.ground,
            loads: &loads,
            rotation_limit: None,
            software: SOFTWARE,
        };
        let mut results = calculate(&input).map_err(shown)?;
        let at_limit = giving.as_ref().map_or(&[][..], |g| &g.at_limit);
        within::add(&mut results, &input, &q.profiles, at_limit);
        // (Told from many threads, not always in order.)
        let told = |done: usize, of: usize| {
            if done == 0 {
                at.done.store(0, Ordering::Relaxed);
            }
            let most = at.done.fetch_max(done, Ordering::Relaxed).max(done);
            at.of.store(of, Ordering::Relaxed);
            at.searching.store(most < of, Ordering::Relaxed);
        };
        let mut budget = Budget::new().cancel_token(at.no_slope.clone());
        let mut slower = None;
        match q.slope {
            Some(Longest::Given(limit)) => budget = budget.time_limit(limit),
            Some(Longest::Estimated(times)) => slower = Some(times),
            None => {}
        }
        let run = q.slope.map(|_| slope::Run {
            budget: &budget,
            slower,
            progress: &told,
        });
        let mut slope_took = Duration::ZERO;
        if let Some(run) = run {
            at.go_to(2);
            let start = Instant::now();
            (results.with_slope(slope::calculate(&input, run), &input)).map_err(shown)?;
            slope_took = start.elapsed();
        }
        at.go_to(2 + usize::from(run.is_some()));
        let checked = (norm.as_ref()).filter(|_| going()).map(|n| {
            let inside = Inside {
                profiles: &q.profiles,
                at_limit,
                slope: run,
            };
            check(n, &input, &results, Some(&structure), inside)
        });
        Ok(Answer {
            typed: typed(&input, Some(&structure), &norm),
            results,
            slope_took,
            checked,
            parameters: plugin.and_then(|p| parameters_file(p, &folders)),
            loads,
            giving,
            foundation: q.foundation.clone(),
            ground: q.ground.clone(),
        })
    };
    let done = work();
    going().then_some(done)
}

/// A run going on.
pub(crate) struct Run {
    rx: Receiver<Option<Result<Answer, String>>>,
    cancel: CancelToken,
    at: Arc<At>,
    pub since: Instant,
    /// What it does, in its order.
    stages: Vec<&'static str>,
}

/// How a run ended.
pub(crate) enum Ended {
    /// With an answer, or why there is none.
    Answered(Box<Result<Answer, String>>, Duration),
    /// Stopped by the user.
    Stopped,
}

impl Run {
    pub fn start(q: Question, ctx: &egui::Context) -> Self {
        let (tx, rx) = channel();
        let cancel = CancelToken::new();
        let at = Arc::new(At::default());
        let mut stages = vec![STRUCTURE, FOUNDATION];
        stages.extend(q.slope.map(|_| SLOPE));
        stages.extend(q.norm.as_ref().map(|_| CHECK));
        let (c, a, ctx) = (cancel.clone(), at.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(answer(q, &c, &a));
            ctx.request_repaint();
        });
        Self {
            rx,
            cancel,
            at,
            since: Instant::now(),
            stages,
        }
    }

    /// Asks it to stop; it ends within a moment. While the slope is searched
    /// only that search ends: all else is worked out, and of the slope what was
    /// found so far is said.
    pub fn stop(&self) {
        if self.searches() && !self.at.no_slope.is_cancelled() {
            self.at.no_slope.cancel();
        } else {
            self.cancel_all();
        }
    }

    /// Asks it to stop whatever it does; nothing of it is kept.
    pub fn cancel_all(&self) {
        self.at.no_slope.cancel();
        self.cancel.cancel();
    }

    /// Whether the worst body of the slope is searched.
    pub fn searches(&self) -> bool {
        self.at.searching.load(Ordering::Relaxed)
    }

    pub fn stopping(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Where it is, in words.
    pub fn stage(&self) -> String {
        let k = (self.at.stage.load(Ordering::Relaxed)).min(self.stages.len() - 1);
        let (done, of) = (&self.at.done, &self.at.of);
        let state = match (done.load(Ordering::Relaxed), of.load(Ordering::Relaxed)) {
            _ if let Some([done, of]) = self.at.searched() => {
                format!(", {done} of {of} searches for its worst body")
            }
            (_, 0) => String::new(),
            (done, of) => format!(", on giving feet {} of {of}", (done + 1).min(of)),
        };
        format!(
            "{} of {}: {}{state}",
            k + 1,
            self.stages.len(),
            self.stages[k]
        )
    }

    /// How it ended, once it did.
    pub fn ended(&self) -> Option<Ended> {
        match self.rx.try_recv() {
            Ok(Some(r)) if !self.stopping() => {
                Some(Ended::Answered(Box::new(r), self.since.elapsed()))
            }
            Ok(_) => Some(Ended::Stopped),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Ended::Answered(
                Box::new(Err("the calculation stopped without an answer".into())),
                self.since.elapsed(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use ohl_structure_link::SectionAreas;
    use ohl_structure_loads::{LineValues, StructureLoadCases, evaluate_with_areas};
    use ohl_structures::{LibraryItem as _, StructureType};

    use super::*;

    fn examples() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples")
    }

    /// An example structure with its load cases `times` over.
    fn structure(file: &str, times: usize) -> Structure {
        let file = examples().join(file);
        let dir = file.parent().unwrap();
        let mut doc: toml::Table =
            toml::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let cases = doc["load_case"].as_array().unwrap().clone();
        let more = (0..times).flat_map(|k| {
            cases.iter().cloned().map(move |mut c| {
                let name = format!("{} {k}", c["name"].as_str().unwrap());
                c.as_table_mut().unwrap().insert("name".into(), name.into());
                c
            })
        });
        doc.insert("load_case".into(), more.collect::<Vec<_>>().into());
        let text = toml::to_string(&doc).unwrap();
        let sections = SectionLibrary::load(&dir.join("Sections")).unwrap_or_default();
        let t = StructureType::parse(&file, &text).unwrap();
        let recipes = StructureLoadCases::from_structure(&t).unwrap();
        let table = {
            let areas = SectionAreas::new(&t, &text, Some(dir), &sections);
            evaluate_with_areas(&recipes, &t, &LineValues::default(), &areas)
        };
        Structure {
            text,
            dir: Some(dir.to_owned()),
            sections,
            loads: Loads::Table {
                table,
                recipes,
                line: None,
            },
            extension: None,
            options: JointOptions::default(),
        }
    }

    fn question(structure: Structure, foundation: &str) -> Question {
        let read = |f: &str| std::fs::read_to_string(examples().join("foundations").join(f));
        Question {
            structure,
            foundation: FoundationType::parse(&read(foundation).unwrap()).unwrap(),
            ground: GroundProfile::parse(&read("gravel.ohlgr").unwrap()).unwrap(),
            profiles: Profiles::default(),
            feet: None,
            feet_give: false,
            slope: None,
            norm: None,
            folders: Vec::new(),
        }
    }

    /// Stopped before it starts or in the middle: no answer at all, not one
    /// of the load cases solved so far.
    #[test]
    fn a_run_stopped_has_no_answer() {
        let of = || {
            question(
                structure("tutorial-structures/tutorial-pylon.ohls", 1),
                "pad-footing.ohlfo",
            )
        };
        let (cancel, at) = (CancelToken::new(), At::default());
        assert!(answer(of(), &cancel, &at).unwrap().is_ok());
        assert_eq!(at.stage.load(Ordering::Relaxed), 2);
        cancel.cancel();
        assert!(answer(of(), &cancel, &at).is_none());
    }

    /// The search for the worst body of the slope stopped, or out of time: all
    /// else is there, and of the slope no F as a result.
    #[test]
    fn a_slope_stopped_leaves_the_rest() {
        let of = |limit| Question {
            slope: Some(Longest::Given(Duration::from_secs(limit))),
            ..question(
                structure("tutorial-structures/tutorial-pylon.ohls", 1),
                "pad-footing.ohlfo",
            )
        };
        let cancel = CancelToken::new();
        let stopped = At::default();
        stopped.no_slope.cancel();
        for (limit, at) in [(60, stopped), (0, At::default())] {
            let a = answer(of(limit), &cancel, &at).unwrap().unwrap();
            let s = a.results.slope.as_ref().unwrap();
            assert!(s.stopped.is_some() && !s.finished());
            let shown = crate::results::Shown::new(a);
            let said = shown.slope.as_ref().unwrap();
            assert!(said.0.contains("not finished") && said.1, "{}", said.0);
            let r = &shown.answer.results.feet[0];
            assert!(r.governing.is_some(), "the other methods are there");
            let m = r.methods.iter().find(|m| m.id == slope::ID).unwrap();
            assert!(m.cases.is_empty() && m.missing[0].contains("not finished"));
            assert!((shown.open.gaps.iter()).any(|p| p.text.contains("not finished")));
        }
    }

    /// The notes name fields between marks; none of the words shown has one,
    /// and the feet of a state are said with where they stand.
    #[test]
    fn an_answer_is_shown_without_marks_and_with_places() {
        let q = |foundation: &str| {
            let mut q = question(
                structure("tutorial-structures/tutorial-pylon.ohls", 1),
                foundation,
            );
            q.feet_give = true;
            q
        };
        let (cancel, at) = (CancelToken::new(), At::default());
        let mut bare = q("pad-with-tie-beams.ohlfo");
        let frame = bare.foundation.frame.as_mut().unwrap();
        frame.cracked_share = None;
        let mut in_files = 0;
        for q in [bare, q("pad-footing.ohlfo")] {
            let s = crate::results::Shown::new(answer(q, &cancel, &at).unwrap().unwrap());
            let r = &s.answer.results;
            in_files += r.notes.iter().filter(|n| n.contains('`')).count();
            let g = s.answer.giving.as_ref().unwrap();
            let states: Vec<String> = (g.members.iter())
                .map(|m| {
                    s.words
                        .of(ohl_foundation_link::stands::short_state(&m.state))
                })
                .collect();
            let mut all = states.clone();
            all.extend((s.rows.iter()).flat_map(|r| {
                [&r.place, &r.what, &r.case_said, &r.words]
                    .map(Clone::clone)
                    .into_iter()
            }));
            all.extend(
                [&s.notes, &s.confirm, &s.lines, &s.disagree]
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
            all.extend(s.open.lists(true).into_iter().flat_map(|l| l.1));
            all.extend(g.short().iter().map(|t| s.words.of(t)));
            for t in &all {
                let shown = ohl_document::without_marks(t, &Typed::default());
                assert_eq!(shown, t.as_str());
                assert!(!t.contains('`'), "{t}");
            }
            let one = (states.iter()).find(|s| s.starts_with("soft") && s.contains(" ("));
            assert!(one.is_some(), "{states:?}");
        }
        assert!(in_files > 0, "the notes name no field");
    }

    /// How a slab bends and how its bars are held stand in the table of what the
    /// concrete takes, a row each for the whole slab.
    #[test]
    fn a_slab_has_its_rows() {
        const SLAB: &str = r#"
format = "ohl-foundation"
version = 4
id = "slab"

[slab]
length = "9 m"
width = "9 m"
pad_height = "0.9 m"
chimney_width = "1 m"
depth = "2 m"
above_ground = "0.3 m"
contact = "cast_against_ground"

[slab.pad_bars]
cover = "50 mm"
piece = "6 m"
piece_lap = "900 mm"
below_along = { diameter = "20 mm", spacing = "150 mm" }
below_across = { diameter = "20 mm", spacing = "150 mm" }
above_along = { diameter = "16 mm", spacing = "150 mm" }
above_across = { diameter = "16 mm", spacing = "150 mm" }

[concrete]
density = "2500 kg/m3"
elasticity = "32 GPa"

[steel]
elasticity = "200 GPa"
"#;
        let mut q = question(
            structure("tutorial-structures/tutorial-pylon.ohls", 1),
            "pad-footing.ohlfo",
        );
        q.foundation = FoundationType::parse(SLAB).unwrap();
        let (cancel, at) = (CancelToken::new(), At::default());
        let s = crate::results::Shown::new(answer(q, &cancel, &at).unwrap().unwrap());
        let of_slab: Vec<[&str; 2]> = (s.rows.iter())
            .filter(|r| r.place == "the slab")
            .map(|r| [r.what.as_str(), r.inside.as_deref().unwrap()])
            .collect();
        assert_eq!(
            of_slab,
            [
                [
                    "Inside the concrete, slab: how it bends on the ground",
                    "moment for the lower bars across the line, per metre"
                ],
                [
                    "Inside the concrete, slab: its bars at their ends",
                    "bond needed along the straight part beyond"
                ],
                [
                    "Inside the concrete, slab: its bars along their laps",
                    "bond needed along the lap"
                ],
            ]
        );
    }

    /// Where a leg pulls nearly as much as its footing weighs, the box under the
    /// answer says why the ratio is so large, for which feet, on a line of its
    /// own, and not where nothing presses at all.
    #[test]
    fn a_ratio_large_for_little_pressing_is_said() {
        // (Pads 2.6 and 2 m wide.)
        let mut said = [2.6, 2.0].map(|wide| {
            let mut q = question(
                structure("tutorial-structures/tutorial-pylon.ohls", 1),
                "pad-footing.ohlfo",
            );
            let pad = q.foundation.footing.as_mut().unwrap();
            for side in [&mut pad.width, &mut pad.length] {
                *side = toml::Value::from(format!("{wide} m")).try_into().unwrap();
            }
            let a = answer(q, &CancelToken::new(), &At::default());
            let s = crate::results::Shown::new(a.unwrap().unwrap());
            s.said(&s.open)
                .into_iter()
                .map(|n| n.text)
                .collect::<Vec<_>>()
        });
        let of = |all: &mut Vec<String>| {
            all.retain(|t| t.contains("leaves too little to press on the base"));
            all.clone()
        };
        let [wide, narrow] = &mut said;
        let one = of(wide);
        assert!(one.len() == 1 && one[0].contains("What helps: "), "{one:?}");
        assert!(one[0].contains("(ahead, left)"), "{one:?}");
        assert_eq!(of(narrow), [""; 0]);
    }

    /// The parts of a run timed: what [`crate::times`] is made of. Run it on
    /// a quiet computer with `--release --ignored --nocapture`; with the
    /// example plugin built, checked by it too (its code compiled before).
    #[test]
    #[ignore = "a measurement"]
    fn how_long_a_run_takes() {
        let (cancel, at) = (CancelToken::new(), At::default());
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-foundation-ui-{}", std::process::id())),
        );
        let example = examples().join("../plugins/examples/foundation-check-example");
        std::fs::create_dir_all(dir.join("Plugins")).unwrap();
        if let Err(e) = ohl_plugins::install(&example, &dir.join("Plugins"), false) {
            println!("without a norm: {e}");
        }
        let (norms, _) = ohl_foundation_link::check::offered(&[&dir]);
        let norms: Vec<Option<String>> = (std::iter::once(None))
            .chain(norms.into_iter().map(|n| Some(n.asked)))
            .collect();
        for file in [
            "synthetic-line/Structures/type-02.ohls",
            "tutorial-structures/tutorial-pylon.ohls",
            "tutorial-structures/tutorial-pole.ohls",
        ] {
            let all = if file.contains("pole") {
                &["pole-in-ground.ohlfo", "block.ohlfo"][..]
            } else {
                &[
                    "pad-footing.ohlfo",
                    "pad-with-tie-beams.ohlfo",
                    "pad-with-stub.ohlfo",
                    "tie-beams-with-bars.ohlfo",
                ][..]
            };
            for times in [1, 5, 25] {
                for foundation in all {
                    for (norm, feet_give) in
                        (norms.iter()).flat_map(|n| [false, true].map(|g| (n, g)))
                    {
                        let q = Question {
                            feet_give,
                            norm: norm.clone(),
                            folders: vec![dir.clone()],
                            ..question(structure(file, times), foundation)
                        };
                        let start = Instant::now();
                        let a = answer(q, &cancel, &at).unwrap().unwrap();
                        println!(
                            "{file} {foundation} {}: {} cases, {:.1?}{}",
                            norm.as_deref().unwrap_or("no norm"),
                            a.loads.cases.len(),
                            start.elapsed(),
                            a.giving.map_or(String::new(), |g| format!(
                                ", giving: {} states, {} rounds, {:.1?}",
                                g.states.len(),
                                g.most_rounds,
                                g.took
                            )),
                        );
                    }
                }
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// How long reports get, for the estimate of the table of a line
    /// (`--ignored`): written into `OHL_RENDER_PNG`.
    #[test]
    #[ignore = "a measurement"]
    fn how_long_a_report_is() {
        let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG").map(PathBuf::from) else {
            return;
        };
        for (body, name, foundation) in [
            ("pylon", "pads", "pad-footing.ohlfo"),
            ("pylon", "tied", "tie-beams-with-bars.ohlfo"),
            ("pole", "pole", "block.ohlfo"),
        ] {
            for times in [1, 5, 25] {
                let file = format!("tutorial-structures/tutorial-{body}.ohls");
                let q = question(structure(&file, times), foundation);
                let a = answer(q, &CancelToken::new(), &At::default())
                    .unwrap()
                    .unwrap();
                let (cases, feet) = (a.loads.cases.len(), a.loads.feet.len());
                let html = crate::results::Shown::new(a)
                    .report(&[], None, &Profiles::default(), LoadCases::All)
                    .html();
                let name = format!("length-{name}-{cases}-cases-{feet}-feet.html");
                std::fs::write(dir.join(name), html).unwrap();
            }
        }
    }

    /// One key pressed in a field: the text changed, read and looked at, and
    /// what the calculation would refuse (`--release --ignored --nocapture`).
    #[test]
    #[ignore = "a measurement"]
    fn how_long_an_edit_takes() {
        use crate::picked::Picked;
        let feet = [
            [3.0, 3.0, 0.0],
            [-3.0, 3.0, 0.0],
            [-3.0, -3.0, 0.0],
            [3.0, -3.0, 0.0],
        ];
        let dir = examples().join("foundations");
        for name in ["pad-footing", "pad-with-tie-beams", "pad-on-micropiles"] {
            let mut f: Picked<FoundationType> = Picked::open(dir.join(format!("{name}.ohlfo")));
            let g: Picked<GroundProfile> = Picked::open(dir.join("clay-over-gravel.ohlgr"));
            let start = Instant::now();
            for k in 0..100 {
                let depth = toml_edit::Value::from(format!("2.{k:02} m"));
                let set =
                    |d: &mut toml_edit::DocumentMut| crate::tree::set(d, "footing.depth", depth);
                f.doc.edit("Depth", None, set).unwrap();
                f.follow();
            }
            let edit = start.elapsed() / 100;
            let start = Instant::now();
            let why = refused(
                f.read.as_ref().unwrap(),
                g.read.as_ref().unwrap(),
                &feet,
                None,
                false,
            );
            println!(
                "{name}: {edit:.1?} a key, {:.1?} to try it, {why:?}",
                start.elapsed()
            );
        }
    }
}
