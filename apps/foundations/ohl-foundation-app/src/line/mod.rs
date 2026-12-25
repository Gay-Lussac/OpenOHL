// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The foundations of every structure of a line** (2026-12-24; built, in
//! active development, not approved yet): a row per structure of the file
//! OHL-Design wrote ([`ohl_structure_link::line_file`]), what it stands on,
//! how that came out last ([`kept`]) and whether that still counts ([`look`]).
//!
//! - **An old result is never shown as one of now**: whatever it was worked
//!   out from changed, the row says what, and neither an outcome nor a ratio.
//! - **Run** works the ticked rows out as the Foundation panel does, a few side
//!   by side, each dropped but for its brief ([`ohl_foundation_ui::Brief`]).
//! - **Nothing of a structure is held** but its row: its values stay in the
//!   file until it is run or opened. Files are looked at on a thread.
//! - What a structure stands on is the line's word. Chosen here for the ticked
//!   ones ([`mod@choose`]), it is OHL-Design that takes it.

mod choose;
pub mod kept;
pub mod look;
pub mod report;
mod table;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_core::budget::CancelToken;
use ohl_document::Document;
use ohl_foundation_link::check::Offered;
use ohl_foundation_link::check_report::today;
use ohl_foundation_link::library;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::library::Named;
use ohl_foundation_ui::{
    At, Brief, LoadCases, Longest, OfLine, Question, Times, in_brief_and_full,
};
use ohl_structure_link::JointOptions;
use ohl_structure_link::line_cases::{SIDE_BY_SIDE, bytes_of};
use ohl_structure_link::line_file::{LineFile, older_path, stand_on_path, written_since};
use ohl_structure_link::many_placed::{ManyProgress, Outcome, run_side_by_side};

use self::choose::ForTicked;
use self::kept::{Asked, CameTo, Kept};
use self::look::{Looker, Now, place_of, plugin_folders};
use self::report::Report;
#[cfg(test)]
pub use self::table::GUIDE;
pub use self::table::Show;
use self::table::{Shown, Sort};
use crate::opened::{Libraries, Place, read_once};

/// How often the files are looked at.
const LOOK: Duration = Duration::from_secs(2);
/// How often the results of a run going on are written.
const WRITE: Duration = Duration::from_secs(10);

/// Seconds before the first of several structures is worked on: what they
/// share is read.
const START: f64 = 1.0;

/// The longest the window waits for a run to stop when it closes.
const LEAVE: Duration = Duration::from_secs(3);

/// Where a structure's foundation stands.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Worked out, and it counts.
    Current(CameTo),
    /// Worked out before one of these changed: it counts no more.
    Changed(Vec<String>),
    /// Never worked out.
    NotRun,
}

/// What a round of looking gave.
struct Looked {
    file: Result<Arc<LineFile>, String>,
    stamp: FileStamp,
    /// The foundations and the grounds offered.
    offered: [Vec<Named>; 2],
    /// Why the line is another one by now.
    older: Option<String>,
    /// (None: as before.)
    kept: Option<Result<BTreeMap<String, Kept>, String>>,
    kept_stamp: Option<Stamp>,
    now: Vec<Now>,
    asked: Asked,
    norms: Option<(Vec<Offered>, Vec<String>)>,
    looker: Looker,
}

/// How long OHL-Design has to say that the line is the same after it wrote it.
const SAID_BY_THEN: Duration = Duration::from_secs(3);

/// Why the line can be another one than when `file` was written from it (none:
/// OHL-Design would have said so).
fn why_older(file: &Path, source: &Path) -> Option<String> {
    let said = std::fs::read_to_string(older_path(file)).ok();
    said.map(|s| s.trim().to_owned()).or_else(|| {
        let at = written_since(file, source)?;
        (at.elapsed().is_ok_and(|t| t > SAID_BY_THEN)).then(|| {
            "its file was written since, and OHL-Design did not say that the line is the same"
                .to_owned()
        })
    })
}

type Stamp = (SystemTime, u64);
/// Of a line file and of what its structures stand on by now.
type FileStamp = Option<(Stamp, Option<Stamp>)>;

fn stamp(path: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// A run going on.
struct Running {
    rx: Receiver<Ran>,
    progress: Arc<ManyProgress>,
    searches: Arc<Searches>,
}

impl Running {
    /// What of the whole run is done, 0 to 1, never less than was said
    /// before, and in words which slopes are searched.
    fn how_far(&self) -> (f64, Vec<String>) {
        let (more, words) = self.searches.now();
        let mut said = self.searches.said.lock().expect("not poisoned");
        *said = said.max(self.progress.now().share + more).min(1.0);
        (*said, words)
    }
}

/// The searches for the worst body of a slope in a run over many structures:
/// one can take longer than all else, so how far it is counts before the
/// structure is done.
#[derive(Default)]
struct Searches {
    /// The seconds estimated of all structures, and of each one's search.
    whole: f64,
    each: Vec<f64>,
    /// How many times as long as measured one takes on this computer, alone.
    slower: f64,
    /// Those worked on, by their place in the run.
    now: Mutex<BTreeMap<usize, Going>>,
    /// The largest share of the run said (a structure that is done leaves
    /// `now` a moment before it counts as done).
    said: Mutex<f64>,
}

/// A structure whose slope is searched.
struct Going {
    name: String,
    at: Arc<At>,
    /// The largest share of its search seen (a design code has it searched
    /// again, from the beginning).
    most: f64,
}

impl Searches {
    /// What of the whole run they have done, 0 to 1, and in words which
    /// slopes are searched.
    fn now(&self) -> (f64, Vec<String>) {
        let mut now = self.now.lock().expect("not poisoned");
        let mut share = 0.0;
        let mut words = Vec::new();
        for (n, g) in &mut *now {
            if let Some([done, of]) = g.at.searched() {
                g.most = g.most.max(done as f64 / of as f64);
                let name = &g.name;
                words.push(format!("{name}: {done} of {of} searches along its slope"));
            }
            share += self.each[*n] * g.most / self.whole.max(1e-9);
        }
        (share, words)
    }
}

/// What comes of it, one after the other.
enum Ran {
    /// With its full report, where that was asked.
    One(String, Box<Kept>, Option<Box<Document>>),
    /// Done or stopped: why results could not be kept, or what was put aside.
    End(Result<Option<PathBuf>, String>),
}

/// The table of a line.
pub struct LineTable {
    /// The file of its structures.
    pub path: PathBuf,
    /// It as read (none: not yet).
    pub file: Option<Result<Arc<LineFile>, String>>,
    file_stamp: FileStamp,
    /// Why the line is another one since the file was written (none: nobody
    /// said so).
    pub older: Option<String>,
    /// The last results.
    pub kept: BTreeMap<String, Kept>,
    kept_stamp: Option<Stamp>,
    /// Why the results kept are not taken.
    pub kept_problem: Option<String>,
    /// Each structure as its files are.
    pub now: Vec<Now>,
    /// What a run is asked.
    pub asked: Asked,
    /// What `now` was looked at for.
    looked_for: Option<Asked>,
    pub norms: Vec<Offered>,
    norm_problems: Vec<String>,
    looker: Option<Looker>,
    looking: Option<Receiver<Looked>>,
    looked: Option<Instant>,
    running: Option<Running>,
    /// What is chosen for the ticked ones.
    pub choose: ForTicked,
    /// The report of it all.
    pub report: Report,
    /// The structures ticked.
    pub ticked: BTreeSet<String>,
    /// The structure clicked.
    pub picked: Option<String>,
    pub search: String,
    pub show: Show,
    sort: Sort,
    /// Counts the changes of what the rows say.
    changes: u64,
    shown: Shown,
    pub status: Option<(String, bool)>,
}

/// What the table asks of the program around it.
#[derive(Debug, Clone, PartialEq)]
pub enum Wants {
    /// This structure opened.
    Open(Place),
}

impl LineTable {
    /// The table of the file `path`; `asked`: as the last one was.
    pub fn new(path: PathBuf, asked: Asked) -> Self {
        Self {
            path,
            file: None,
            file_stamp: None,
            older: None,
            kept: BTreeMap::new(),
            kept_stamp: None,
            kept_problem: None,
            now: Vec::new(),
            asked,
            looked_for: None,
            norms: Vec::new(),
            norm_problems: Vec::new(),
            looker: Some(Looker::default()),
            looking: None,
            looked: None,
            running: None,
            choose: ForTicked::default(),
            report: Report::default(),
            ticked: BTreeSet::new(),
            picked: None,
            search: String::new(),
            show: Show::default(),
            sort: Sort::default(),
            changes: 1,
            shown: Shown::default(),
            status: None,
        }
    }

    /// The line it is of (none: not read).
    pub fn line(&self) -> Option<&Arc<LineFile>> {
        self.file.as_ref()?.as_ref().ok()
    }

    /// Whether the rows are as the files are and as a run would be asked.
    pub fn is_looked(&self) -> bool {
        self.looked_for.as_ref() == Some(&self.asked)
            && self
                .line()
                .is_some_and(|f| f.places.len() == self.now.len())
    }

    /// How far the run going on is, and which slopes are searched.
    #[cfg(test)]
    pub fn searched(&self) -> Option<(f64, Vec<String>)> {
        Some(self.running.as_ref()?.how_far())
    }

    /// Whether a run is going on.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// Where structure `k` stands.
    pub fn state(&self, k: usize) -> State {
        let (Some(f), Some(now)) = (self.line(), self.now.get(k)) else {
            return State::NotRun;
        };
        let Some(kept) = self.kept.get(&f.places[k].structure) else {
            return State::NotRun;
        };
        let mut changed = kept.changed(&now.prints, &self.asked);
        if self.older.is_some() {
            changed.insert(0, "the line in OHL-Design".to_owned());
        }
        if changed.is_empty() {
            State::Current(kept.came_to)
        } else {
            State::Changed(changed)
        }
    }

    /// Why structure `k` cannot be run (none: it can).
    pub fn not_ready(&self, k: usize) -> Option<&str> {
        self.now.get(k)?.not_ready.as_deref()
    }

    /// Each frame: what came is taken, the files looked at now and then.
    pub fn follow(&mut self, ctx: &egui::Context) {
        self.take_results();
        self.follow_choices();
        self.follow_report();
        if let Some(rx) = &self.looking {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.looking = None;
                    self.looker = Some(Looker::default());
                    self.report.give_up();
                    self.status = Some(("looking at the files broke off".into(), true));
                }
                Ok(l) => {
                    self.looking = None;
                    self.take_look(l);
                    self.write_looked(ctx);
                }
            }
        }
        ctx.request_repaint_after(match self.running {
            Some(_) => Duration::from_millis(200),
            None if self.is_handed() => LOOK / 4,
            None => LOOK,
        });
        let other = self.looked_for.as_ref() != Some(&self.asked);
        let every = if self.is_handed() { LOOK / 4 } else { LOOK };
        let due = self.looked.is_none_or(|t| t.elapsed() >= every)
            || other
            || self.report.waits_for_a_look();
        // (Not while a run goes on: its results are of the rows as they were
        // when it began.)
        if due && self.running.is_none() && self.looking.is_none() {
            self.start_look(ctx);
        }
    }

    fn start_look(&mut self, ctx: &egui::Context) {
        let Some(mut looker) = self.looker.take() else {
            return;
        };
        self.looked = Some(Instant::now());
        self.report.look_begins();
        let path = self.path.clone();
        let before = self.line().cloned().zip(self.file_stamp);
        let (kept_stamp, asked) = (self.kept_stamp, self.asked.clone());
        let ctx = ctx.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let at = stamp(&path).map(|s| (s, stamp(&stand_on_path(&path))));
            let of = |s: &(Stamp, Option<Stamp>)| Some(s.0) == at.map(|a| a.0);
            let fresh = before.as_ref().is_none_or(|(_, s)| !of(s));
            let known = before.filter(|(_, s)| Some(*s) == at).map(|(f, _)| f);
            let file = known.map_or_else(|| LineFile::open(&path).map(Arc::new), Ok);
            let mut l = Looked {
                stamp: at,
                older: None,
                kept: None,
                kept_stamp,
                offered: Default::default(),
                now: Vec::new(),
                norms: None,
                asked,
                file,
                looker: Looker::default(),
            };
            if let Ok(f) = &l.file {
                l.older = why_older(&path, &f.head.source);
                let results = &f.head.results;
                let at = stamp(results);
                if fresh || at != kept_stamp {
                    (l.kept, l.kept_stamp) = (Some(kept::read(results)), at);
                }
                if fresh {
                    l.norms = Some(looker.norms(f));
                }
                l.offered = looker.offered(f);
                l.now = looker.look(f, &l.asked);
            }
            l.looker = looker;
            let _ = tx.send(l);
            ctx.request_repaint();
        });
        self.looking = Some(rx);
    }

    fn take_look(&mut self, l: Looked) {
        self.looker = Some(l.looker);
        let before = (self.line().map(|f| f.head.clone()), self.kept.len());
        self.file_stamp = l.stamp;
        let mut changed = self.older != l.older || self.now != l.now;
        self.older = l.older;
        self.now = l.now;
        self.looked_for = Some(l.asked);
        self.choose.offered = l.offered;
        if let Some(n) = l.norms {
            (self.norms, self.norm_problems) = n;
        }
        self.file = Some(l.file);
        if let Some(kept) = l.kept {
            self.kept_stamp = l.kept_stamp;
            (self.kept, self.kept_problem) = match kept {
                Ok(k) => (k, None),
                Err(e) => (BTreeMap::new(), Some(e)),
            };
            changed = true;
        }
        let after = (self.line().map(|f| f.head.clone()), self.kept.len());
        if changed || before != after {
            self.changes += 1;
        }
        if let Some(f) = self.line() {
            let here: BTreeSet<&str> = f.places.iter().map(|p| p.structure.as_str()).collect();
            let gone = |id: &String| !here.contains(id.as_str());
            let gone: Vec<String> = self.ticked.iter().filter(|t| gone(t)).cloned().collect();
            gone.iter().for_each(|g| {
                self.ticked.remove(g);
            });
        }
    }

    /// The ticked structures that can be run, and those that cannot.
    pub fn to_run(&self) -> (Vec<usize>, usize) {
        let Some(f) = self.line() else {
            return (Vec::new(), 0);
        };
        let ticked = (0..f.places.len()).filter(|k| {
            self.ticked.contains(&f.places[*k].structure) && self.now.get(*k).is_some()
        });
        let (run, not): (Vec<usize>, Vec<usize>) =
            ticked.partition(|k| self.not_ready(*k).is_none());
        (run, not.len())
    }

    /// Seconds a run of structures `which` takes, and about its memory, bytes.
    pub fn estimate(&self, which: &[usize], times: &Times) -> (f64, f64) {
        // (A search for the worst body of a slope has all cores already.)
        let search: f64 = (which.iter())
            .map(|k| times.search(self.now[*k].size))
            .sum();
        let sum: f64 = which.iter().map(|k| self.seconds(*k, times)).sum();
        let sum = sum - search;
        // (Measured, 2026-12-24: 15.1 s for 1014 structures of 38 s one after
        // the other, 2.6 s for 91 of 3.4 s.)
        let seconds = if which.len() > 1 {
            START + sum / 2.0 + search
        } else {
            sum + search
        };
        let lattice = (which.iter().map(|k| self.now[*k].size.members)).filter(|m| *m > 0);
        (seconds, bytes_of(lattice))
    }

    fn seconds(&self, k: usize, times: &Times) -> f64 {
        let n = &self.now[k];
        times.seconds(n.size, n.frame, self.asked.norm.is_some())
    }

    /// Runs structures `which` as the panel would run each.
    pub fn run(&mut self, which: &[usize], times: &Times, ctx: &egui::Context) {
        self.start(which, None, times, ctx);
    }

    /// The same; `full`: the full report of each made with it, with these load
    /// cases.
    fn start(
        &mut self,
        which: &[usize],
        full: Option<LoadCases>,
        times: &Times,
        ctx: &egui::Context,
    ) {
        let Some(file) = self.line().cloned() else {
            return;
        };
        if which.is_empty() || self.running.is_some() || !self.is_looked() {
            return;
        }
        let work: Vec<f64> = which.iter().map(|k| self.seconds(*k, times)).collect();
        let searches = Arc::new(Searches {
            whole: work.iter().sum(),
            each: (which.iter().map(|k| times.search(self.now[*k].size))).collect(),
            slower: times.slower(),
            now: Mutex::default(),
            said: Mutex::default(),
        });
        let progress = Arc::new(ManyProgress::new(work));
        let rows: Vec<(usize, Now)> = which.iter().map(|k| (*k, self.now[*k].clone())).collect();
        let (tx, rx) = channel();
        let (p, asked, ctx) = (progress.clone(), self.asked.clone(), ctx.clone());
        let of_slopes = searches.clone();
        std::thread::spawn(move || {
            let end = run_all(
                &file,
                &rows,
                &asked,
                full,
                (&p, &of_slopes),
                |id, k, full| {
                    let _ = tx.send(Ran::One(id, Box::new(k), full.map(Box::new)));
                    ctx.request_repaint();
                },
            );
            let _ = tx.send(Ran::End(end));
            ctx.request_repaint();
        });
        self.running = Some(Running {
            rx,
            progress,
            searches,
        });
        self.status = None;
        // (What is being looked at was looked at before it.)
        self.looked = Some(Instant::now());
    }

    /// Stops the run, or the report being written; what is run stays.
    pub fn stop(&self) {
        self.report.stop();
        if let Some(r) = &self.running {
            r.progress.stop();
        }
    }

    /// Before the window closes: the run stopped, what it has done written.
    pub fn leave(&mut self) {
        self.stop();
        let until = Instant::now() + LEAVE;
        while self.running.is_some() && Instant::now() < until {
            self.take_results();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// What came of the run going on.
    fn take_results(&mut self) {
        let Some(r) = self.running.take() else {
            return;
        };
        loop {
            match r.rx.try_recv() {
                Ok(Ran::One(id, k, full)) => {
                    if let Some(d) = full {
                        self.report.take(&id, *d);
                    }
                    self.kept.insert(id, *k);
                    self.changes += 1;
                }
                Ok(Ran::End(end)) => {
                    let now = r.progress.now();
                    let mut said = format!(
                        "{} of {} structures run in {:.0} s{}",
                        now.done,
                        now.of,
                        now.seconds.ceil(),
                        match r.progress.stopped() {
                            true => ": stopped, the others stay as they were",
                            false => "",
                        }
                    );
                    let error = end.is_err();
                    match end {
                        Ok(None) => {}
                        Ok(Some(aside)) => {
                            said += &format!(
                                "; the results file that did not read is kept as {}",
                                aside.display()
                            );
                            self.kept_problem = None;
                        }
                        Err(e) => {
                            said += &format!(
                                "; the results are not written, they are gone with this window: \
                                 {e}"
                            );
                        }
                    }
                    if !error && let Some(f) = self.line() {
                        self.kept_stamp = stamp(&f.head.results);
                    }
                    if self.report.ran(r.progress.stopped()) {
                        said += "; no report is written";
                    }
                    self.status = Some((said, error));
                    self.changes += 1;
                    return;
                }
                Err(TryRecvError::Empty) => {
                    self.running = Some(r);
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.report.give_up();
                    self.status = Some(("the run broke off".into(), true));
                    return;
                }
            }
        }
    }
}

/// Runs `rows` of `file`, each as it was looked at; `one` hears of each result,
/// with its report where they are asked in `full`. The results are written now
/// and then and at the end: why not, or the file put aside for them.
fn run_all(
    file: &LineFile,
    rows: &[(usize, Now)],
    asked: &Asked,
    full: Option<LoadCases>,
    (progress, searches): (&ManyProgress, &Searches),
    one: impl Fn(String, Kept, Option<Document>) + Send,
) -> Result<Option<PathBuf>, String> {
    // (Read once for all that stand beside the same ones.)
    let mut with: HashMap<PathBuf, Libraries> = HashMap::new();
    for (k, _) in rows {
        if let Some(p) = place_of(file, &file.places[*k]) {
            let dir = p.dir().to_path_buf();
            with.entry(dir).or_insert_with(|| Libraries::of(&p));
        }
    }
    struct Out<F> {
        one: F,
        new: BTreeMap<String, Kept>,
        written: Instant,
        end: Result<Option<PathBuf>, String>,
    }
    let out = Mutex::new(Out {
        one,
        new: BTreeMap::new(),
        written: Instant::now(),
        end: Ok(None),
    });
    let write = |o: &mut Out<_>| {
        if o.new.is_empty() {
            return;
        }
        match kept::put(&file.head.results, &file.head.line, &o.new) {
            Ok(aside) => {
                o.new.clear();
                let before = std::mem::replace(&mut o.end, Ok(None)).unwrap_or(None);
                o.end = Ok(before.or(aside));
            }
            Err(e) => o.end = Err(e),
        }
        o.written = Instant::now();
    };
    // (A result is of the files as they were when it was worked out: one
    // written meanwhile, and nobody knows of which.)
    let looker = Mutex::new(Looker::default());
    let same = |k: usize, now: &Now| {
        let mut looker = looker.lock().expect("not poisoned");
        looker.look_at(file, k..k + 1, asked)[0].prints == now.prints
    };
    let keep = |n: usize, done: Result<(Brief, Option<Document>), String>| {
        let (k, now) = &rows[n];
        let id = &file.places[*k].structure;
        let (done, report) = match done {
            Ok((b, d)) => (Ok(b), d),
            Err(e) => (Err(e), None),
        };
        let kept = Kept::of(done, asked, now.prints.clone(), &today());
        let mut o = out.lock().expect("not poisoned");
        (o.one)(id.clone(), kept.clone(), report);
        o.new.insert(id.clone(), kept);
        if o.written.elapsed() >= WRITE {
            write(&mut o);
        }
    };
    let work = |n: usize| {
        let (k, now) = &rows[n];
        // (Side by side they share the cores: each may take as many times as
        // long.)
        let beside = rows.len().min(SIDE_BY_SIDE) as f64;
        let longest = Longest::Estimated(searches.slower * beside);
        let at = Arc::new(At::stopped_by(progress.token()));
        let g = Going {
            name: file.places[*k].structure.clone(),
            at: at.clone(),
            most: 0.0,
        };
        let going = || searches.now.lock().expect("not poisoned");
        going().insert(n, g);
        let how = How {
            asked,
            full,
            longest,
            cancel: progress.token(),
            at: &at,
        };
        let done = worked_out(file, *k, now, &with, &how);
        going().remove(&n);
        Ok(match same(*k, now) {
            true => done,
            false => Err("one of its files was written while it was run: run it again".into()),
        })
    };
    let done = run_side_by_side(rows.len(), SIDE_BY_SIDE, progress, work, keep);
    for (n, d) in done.into_iter().enumerate() {
        if let Outcome::Failed(e) = d {
            keep(n, Err(e));
        }
    }
    let mut o = out.into_inner().expect("not poisoned");
    write(&mut o);
    o.end
}

/// How a structure is worked out.
struct How<'a> {
    asked: &'a Asked,
    /// With its full report, with these load cases.
    full: Option<LoadCases>,
    /// How long one search along its slope may take.
    longest: Longest,
    cancel: &'a CancelToken,
    /// Where it is.
    at: &'a At,
}

/// Structure `k` of `file` worked out as the panel does it.
fn worked_out(
    file: &LineFile,
    k: usize,
    now: &Now,
    with: &HashMap<PathBuf, Libraries>,
    how: &How,
) -> Result<(Brief, Option<Document>), String> {
    let p = &file.places[k];
    let place = place_of(file, p).ok_or("it has no structure file")?;
    let values = file.values(k)?;
    let of_line = values.foundation.as_ref().map(OfLine::from);
    let read = read_once(&place, &with[place.dir()], values)?;
    if let Some(why) = read.not_ready() {
        return Err(why.to_owned());
    }
    let found = |f: &Option<Result<PathBuf, String>>| -> Result<PathBuf, String> {
        f.clone().ok_or("the line does not say what it stands on")?
    };
    let at = found(&now.foundation)?;
    let foundation = library::read(&at).map_err(|e| format!("foundation {}: {e}", at.display()))?;
    let ground = found(&now.ground)?;
    let ground =
        std::fs::read_to_string(&ground).map_err(|e| format!("{}: {e}", ground.display()))?;
    let ground = GroundProfile::parse(&ground).map_err(|e| format!("ground: {e}"))?;
    let q = Question {
        structure: read.taken(place.dir(), JointOptions::default()),
        foundation,
        ground: OfLine::on_terrain(of_line.as_ref(), &ground).into_owned(),
        profiles: read.profiles().clone(),
        feet: None,
        feet_give: how.asked.feet_give,
        slope: how.asked.slope.then_some(how.longest),
        norm: how.asked.norm.clone(),
        folders: plugin_folders(&at, &place),
    };
    // (Stopped: nothing of it is kept.)
    let stands = p.foundation.as_ref();
    let not_confirmed = stands.and_then(|s| s.ground.as_deref().filter(|_| !s.confirmed));
    in_brief_and_full(q, how.cancel, how.at, how.full, not_confirmed)
        .unwrap_or_else(|| Err("stopped".into()))
}
