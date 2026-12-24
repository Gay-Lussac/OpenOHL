// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The table of the load cases by a design code at every structure of a
//! line** (2026-12-23; built, in active development, not approved yet): what
//! OHL-Design's window, its report and the command line show and do, without
//! any drawing. A [`LineRow`] per structure: the kind the plugin proposes and
//! why, the kind taken, whether the user confirmed it, the cases kept beside
//! the structure file and those the plugin makes now, the result of the run.
//!
//! **A confirmation is the user's** and is never set here: a row starts
//! confirmed only when the file kept says so and the plugin still proposes
//! what it did then, over the same wires ([`Confirmation::lapsed`]). A file
//! from before confirmations were kept counts as confirmed while its kind is
//! the one proposed.
//!
//! **Never a pass by silence** ([`LineSummary`]): a structure not confirmed,
//! without its cases or with those of an older line, without a design to
//! check, that failed, was not run or was run before a change is counted as
//! not checked.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ohl_plugins::structure_load_cases as plugin;
use ohl_structure_loads::{PlacedValues, made_cases_path};
use ohl_structures_fe::check::usage_order;

use crate::StructureCaseLoads;
use crate::line_inputs::LineInputs;
use crate::made_cases::{Confirmation, MadeCases, MadeEntries, kind_name};
use crate::many_placed::{CaseTime, ManyPlaced, ManyProgress, NO_DESIGN, Outcome, Place};
use crate::run::StructureRun;
use crate::state::{Standing, run_state};

/// What a structure's design is built of, for the estimate of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BodyKind {
    /// A pole.
    Pole,
    /// Members with cross-sections, or a model of its own file.
    Lattice,
}

/// The result of one structure's run, as the table keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct RowResult {
    /// The largest usage over its checks (none: nothing gives one).
    pub usage: Option<f64>,
    /// The load case it is in.
    pub case: String,
    /// The clause of that case (empty: not one of the design code).
    pub clause: String,
    /// What governs there, in words.
    pub governs: String,
    /// What the whole run comes to.
    pub standing: Standing,
    /// What is over, not on the safe side or not checked, the worst first.
    pub open: Vec<String>,
    /// Load cases solved.
    pub cases: usize,
}

impl RowResult {
    /// The result of `run` of the structure with its made cases `made`.
    pub fn of(run: &StructureRun, made: &MadeCases) -> Self {
        let state = run_state(run);
        let mut out = Self {
            usage: state.usage,
            case: String::new(),
            clause: String::new(),
            governs: String::new(),
            standing: state.standing(),
            open: state.lines(),
            cases: run.cases.len(),
        };
        let worst = run
            .checks()
            .into_iter()
            .filter(|c| c.usage.is_some())
            .max_by(|a, b| usage_order(a.usage.unwrap_or(0.0), b.usage.unwrap_or(0.0)));
        if let Some(w) = worst {
            out.clause = (made.case(&w.case)).map_or_else(String::new, |c| c.clause.clone());
            (out.case, out.governs) = (w.case, w.governs);
        }
        // A case without a result is the worst there is.
        for c in &run.cases {
            let failed = [
                c.fe.as_ref().and_then(|r| r.as_ref().err()),
                c.pole.as_ref().and_then(|r| r.as_ref().err()),
            ];
            if let Some(e) = failed.into_iter().flatten().next() {
                out.clause = made
                    .case(&c.name)
                    .map_or_else(String::new, |m| m.clause.clone());
                out.case = c.name.clone();
                out.governs = format!("no result: {e}");
                break;
            }
        }
        out
    }
}

/// How the run of a row ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Ran {
    /// Not run (or stopped before it was done).
    No,
    /// Its result.
    Done(RowResult),
    /// No result: why.
    Failed(String),
}

/// One structure of the table.
#[derive(Debug, Clone)]
pub struct LineRow {
    /// The placed structure.
    pub structure: String,
    /// Its structure type.
    pub structure_type: String,
    /// Its structure file.
    pub file: PathBuf,
    /// What there is to check (none: no design, its cases only).
    pub body: Option<BodyKind>,
    /// Members of its body, for the memory of a run.
    pub members: usize,
    /// The plugin's proposal, or why there is none.
    pub proposal: Result<plugin::Proposal, String>,
    /// What a confirmation given now holds.
    pub now: Confirmation,
    /// The entries the cases are made with; their kind is the one taken.
    pub entries: MadeEntries,
    /// The user confirmed the kind.
    pub confirmed: bool,
    /// Why an earlier confirmation is gone, in words.
    pub lapsed: Option<String>,
    /// The cases kept beside the structure file.
    pub kept: Option<MadeCases>,
    /// Why the file kept could not be read.
    pub kept_problem: Option<String>,
    /// The cases the plugin makes now with [`LineRow::entries`].
    pub made: Result<MadeCases, String>,
    /// Wires at it the line did not solve: their forces are left out.
    pub missing: Option<String>,
    /// Its run.
    pub ran: Ran,
}

/// What the user set in a row.
#[derive(Debug, Clone, PartialEq)]
pub struct Chosen {
    /// The kind taken.
    pub kind: String,
    /// Whether it is confirmed.
    pub confirmed: bool,
    /// What the plugin proposed when it was set.
    pub now: Confirmation,
}

/// The wires the line did not solve at the structure of `v` (none: all
/// solved), as a note of its result.
fn missing_words(v: &PlacedValues) -> Option<String> {
    let mut wires: Vec<String> = Vec::new();
    let mut cases: Vec<&str> = Vec::new();
    for m in &v.missing {
        let w = format!("{} {}", m.kind, m.id);
        if !wires.contains(&w) {
            wires.push(w);
        }
        if !cases.contains(&m.case.as_str()) {
            cases.push(&m.case);
        }
    }
    (!wires.is_empty()).then(|| {
        format!(
            "{}: the line did not solve {} (in {}): its forces are left out here, so the \
             results can be too low. Correct it in the line (Checks \u{203a} Structure loads \
             says why)",
            crate::state::NOT_SAFE_NOTE,
            wires.join(", "),
            cases.join(", ")
        )
    })
}

impl LineRow {
    /// The row of place `k`: the plugin asked, the file kept read. `chosen`:
    /// what the user set in the table before (it stays while the plugin
    /// proposes the same over the same wires).
    pub fn read(many: &ManyPlaced, k: usize, chosen: Option<&Chosen>) -> Self {
        let place = &many.places()[k];
        let name = |id: &str| kind_name(&many.offer().offered, id).to_owned();
        let (kept, kept_problem) =
            match MadeCases::load(&made_cases_path(&place.file, place.structure())) {
                Ok(m) => (m, None),
                Err(e) => (None, Some(e)),
            };
        // Cases of another plugin are not this one's entries.
        let mine = (kept.as_ref()).filter(|m| m.made_by.plugin == many.offer().by.plugin);
        let mut row = Self {
            structure: place.structure().to_owned(),
            structure_type: place.values().structure_type.clone(),
            file: place.file.clone(),
            body: None,
            members: 0,
            proposal: Err(String::new()),
            now: Confirmation::default(),
            entries: MadeEntries::default(),
            confirmed: false,
            lapsed: None,
            kept_problem,
            made: Err(String::new()),
            missing: missing_words(place.values()),
            ran: Ran::No,
            kept: kept.clone(),
        };
        let asked = many.design(k).and_then(|(body, members)| {
            (row.body, row.members) = (body, members);
            let s = many.sent(k)?;
            Ok((many.propose(&s), s))
        });
        let (proposal, sent) = match asked {
            Ok(x) => x,
            Err(e) => {
                row.proposal = Err(e.clone());
                row.made = Err(e);
                row.lapsed =
                    mine.map(|_| "confirmed before; the plugin cannot be asked now".into());
                return row;
            }
        };
        row.now = Confirmation::of(&proposal, &sent);
        // The entries: those kept, else the proposal's; the kind: the one
        // chosen here, the one kept, each while its proposal holds.
        if let Some(m) = mine {
            row.entries = m.entries.clone();
        } else if let Ok(p) = &proposal {
            row.entries.top_earth_sets.clone_from(&p.top_earth_sets);
        }
        let proposed = proposal.as_ref().map_or("", |p| p.kind.as_str());
        let held = match (chosen, mine) {
            (Some(c), _) => Some((c.kind.clone(), c.confirmed, c.now.lapsed(&row.now, name))),
            (None, Some(m)) => Some((m.entries.kind.clone(), true, m.lapsed_by(&row.now, name))),
            (None, None) => None,
        };
        match held {
            Some((kind, confirmed, None)) => (row.entries.kind, row.confirmed) = (kind, confirmed),
            Some((_, was, Some(why))) => {
                row.entries.kind = proposed.to_owned();
                if let Ok(p) = &proposal {
                    row.entries.top_earth_sets.clone_from(&p.top_earth_sets);
                }
                row.lapsed = was.then_some(why);
            }
            None => row.entries.kind = proposed.to_owned(),
        }
        row.made = match &proposal {
            // (Nothing proposed and nothing chosen: nothing to make.)
            Err(e) if row.entries.kind.is_empty() => Err(e.clone()),
            _ => many.make(&sent, &row.entries),
        };
        if row.confirmed
            && let Ok(m) = &mut row.made
        {
            m.confirmed = Some(row.now.clone());
        }
        row.proposal = proposal;
        row
    }

    /// The row of a structure without a structure file to ask or check
    /// (`why`).
    pub fn without_file(structure: &str, structure_type: &str, why: String) -> Self {
        Self {
            structure: structure.to_owned(),
            structure_type: structure_type.to_owned(),
            file: PathBuf::new(),
            body: None,
            members: 0,
            proposal: Err(why.clone()),
            now: Confirmation::default(),
            entries: MadeEntries::default(),
            confirmed: false,
            lapsed: None,
            kept: None,
            kept_problem: None,
            made: Err(why),
            missing: None,
            ran: Ran::No,
        }
    }

    /// Whether the plugin could be asked: its kind can be chosen, even when
    /// none was proposed.
    pub fn can_choose(&self) -> bool {
        self.proposal.is_ok() || self.made.is_ok() || self.now != Confirmation::default()
    }

    /// Why it has its kind: the confirmation gone, else the plugin's words.
    pub fn why(&self) -> String {
        match (&self.lapsed, &self.proposal) {
            (Some(l), _) => format!("Not confirmed any more: {l}"),
            (None, Ok(p)) => p.reason.clone(),
            (None, Err(e)) => e.clone(),
        }
    }

    /// Where its load cases stand, in words.
    pub fn cases_state(&self) -> String {
        match (&self.made, &self.kept, self.older()) {
            (Err(e), ..) => format!("none: {e}"),
            (Ok(_), None, _) => "not created".into(),
            (Ok(_), Some(_), Some(why)) => why,
            (Ok(_), Some(_), None) => "created".into(),
        }
    }

    /// What its run came to, in words.
    pub fn result_words(&self) -> &str {
        match &self.ran {
            Ran::No => "not run",
            Ran::Failed(_) => "failed",
            // (Something of the cases themselves left open.)
            Ran::Done(r) if r.standing == Standing::Passes && !self.open().is_empty() => {
                Standing::NotSafe.as_str()
            }
            Ran::Done(r) => r.standing.as_str(),
        }
    }

    /// What the user set in it.
    pub fn chosen(&self) -> Chosen {
        Chosen {
            kind: self.entries.kind.clone(),
            confirmed: self.confirmed,
            now: self.now.clone(),
        }
    }

    /// Confirms its kind, or takes the confirmation back.
    pub fn confirm(&mut self, on: bool) {
        let on = on && self.made.is_ok();
        self.confirmed = on;
        if on {
            self.lapsed = None;
        }
        if let Ok(m) = &mut self.made {
            m.confirmed = on.then(|| self.now.clone());
        }
    }

    /// Why the cases kept are not those the plugin makes now, in words
    /// (none: they are, or none are kept).
    pub fn older(&self) -> Option<String> {
        let kept = self.kept.as_ref()?;
        let Ok(made) = &self.made else {
            return Some("made before; they cannot be made again now".into());
        };
        if kept.made_by != made.made_by {
            Some(format!(
                "made by {}, now {}{}",
                kept.made_by.words(),
                made.made_by.words(),
                if kept.made_by.words() == made.made_by.words() {
                    ", another build of it"
                } else {
                    ""
                }
            ))
        } else if kept.entries != made.entries {
            Some("made with other entries".into())
        } else if kept.sent != made.sent {
            Some("made for an older line".into())
        } else if kept.cases != made.cases || kept.notes != made.notes {
            Some("not what the plugin makes now".into())
        } else {
            None
        }
    }

    /// Whether the cases kept are those the plugin makes now.
    pub fn is_current(&self) -> bool {
        self.kept.is_some() && self.older().is_none()
    }

    /// Whether **Create** writes its file: confirmed, and not kept as it is
    /// made now.
    pub fn to_create(&self) -> bool {
        self.confirmed
            && self.made.as_ref().is_ok_and(|m| {
                !self.is_current()
                    || self.kept.as_ref().and_then(|k| k.confirmed.as_ref()) != m.confirmed.as_ref()
            })
    }

    /// Why it cannot be run (none: it can).
    pub fn not_runnable(&self) -> Option<&'static str> {
        if self.body.is_none() {
            Some(NO_DESIGN)
        } else if !self.confirmed {
            Some("its kind is not confirmed")
        } else if self.kept.is_none() {
            Some("its load cases are not created")
        } else if !self.is_current() {
            Some("its load cases are those of an older line, plugin or entry: create them again")
        } else {
            None
        }
    }

    /// Its result, when it has one.
    pub fn result(&self) -> Option<&RowResult> {
        match &self.ran {
            Ran::Done(r) => Some(r),
            _ => None,
        }
    }

    /// Everything said of what is not checked in it, the worst first (empty:
    /// all checked).
    pub fn open(&self) -> Vec<String> {
        let mut out: Vec<String> = self.missing.iter().cloned().collect();
        if let Err(e) = &self.made {
            out.push(format!("no load cases: {e}"));
        }
        if let Some(e) = &self.kept_problem {
            out.push(format!("the file of its load cases is not read: {e}"));
        }
        if let Some(l) = &self.lapsed {
            out.push(format!("not confirmed any more: {l}"));
        } else if !self.confirmed && self.made.is_ok() {
            out.push("its kind is not confirmed".into());
        }
        if let Some(o) = self.older() {
            out.push(format!("its load cases: {o}"));
        } else if self.kept.is_none() && self.made.is_ok() {
            out.push("its load cases are not created".into());
        }
        if self.body.is_none() {
            out.push(NO_DESIGN.into());
        }
        match &self.ran {
            Ran::No if self.not_runnable().is_none() => out.push("not run".into()),
            Ran::No => {}
            Ran::Failed(e) => out.push(format!("the run failed: {e}")),
            Ran::Done(r) => out.extend(r.open.iter().cloned()),
        }
        // What the plugin says of the cases themselves.
        if let Ok(m) = &self.made {
            let notes = (m.notes.iter()).chain(m.cases.iter().flat_map(|c| &c.notes));
            for n in notes.filter(|n| n.contains(crate::state::NOT_SAFE_NOTE)) {
                if !out.iter().any(|o| o.contains(n.as_str())) {
                    out.push(n.clone());
                }
            }
        }
        out.sort_by_key(|o| !o.contains(crate::state::NOT_SAFE_NOTE));
        out
    }

    /// Checked and nothing left open.
    pub fn passes(&self) -> bool {
        self.confirmed && self.result().is_some() && self.open().is_empty()
    }
}

/// The places of `structures` (id, type, structure file or why there is
/// none) with the values `loads` gives them, and a row for each without one.
pub fn places_of(
    line: &LineInputs,
    loads: &StructureCaseLoads,
    line_name: &str,
    structures: Vec<(String, String, Result<PathBuf, String>)>,
) -> (Vec<Place>, Vec<LineRow>) {
    let (mut places, mut without) = (Vec::new(), Vec::new());
    for (id, structure_type, file) in structures {
        match file.and_then(|f| Place::new(&f, line.placed_values(loads, &id, line_name))) {
            Ok(p) => places.push(p),
            Err(why) => without.push(LineRow::without_file(&id, &structure_type, why)),
        }
    }
    (places, without)
}

/// The rows of every place of `many` ([`LineRow::read`]), in their order;
/// `chosen`: what the user set in the table before, by structure.
///
/// Expected cost: a few milliseconds a structure (the plugin's answers),
/// shared by the cores.
pub fn read_rows(many: &ManyPlaced, chosen: &BTreeMap<String, Chosen>) -> Vec<LineRow> {
    let n = many.places().len();
    crate::in_case_order(n, crate::threads(n), |k| {
        LineRow::read(many, k, chosen.get(many.places()[k].structure()))
    })
}

/// Runs the rows `which` of `rows` (places of `many`) with the cases kept,
/// their earlier results taken away first; a row that cannot be run stays
/// without one ([`LineRow::not_runnable`]). One stopped has none either.
pub fn run_rows(many: &ManyPlaced, rows: &mut [LineRow], which: &[usize], progress: &ManyProgress) {
    let mut runs = Vec::new();
    for &k in which {
        rows[k].ran = Ran::No;
        if rows[k].not_runnable().is_none()
            && let Some(m) = rows[k].kept.clone()
        {
            runs.push((k, m));
        }
    }
    let asked: Vec<(usize, &MadeCases)> = runs.iter().map(|(k, m)| (*k, m)).collect();
    let out = many.run(&asked, SIDE_BY_SIDE, progress, |k, run| {
        let made = asked.iter().find(|(j, _)| *j == k).map(|(_, m)| *m);
        made.map(|m| RowResult::of(&run, m))
    });
    for ((k, _), o) in runs.iter().zip(out) {
        rows[*k].ran = match o {
            Outcome::Done(Some(r)) => Ran::Done(r),
            Outcome::Done(None) | Outcome::Stopped => Ran::No,
            Outcome::Failed(e) => Ran::Failed(e),
        };
    }
}

/// The table in one line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LineSummary {
    /// Structures.
    pub of: usize,
    /// Not confirmed (a confirmation lapsed among them).
    pub not_confirmed: usize,
    /// No load cases could be made.
    pub no_cases: usize,
    /// Confirmed, their cases not created or of an older line.
    pub not_current: usize,
    /// Without a design to check.
    pub no_body: usize,
    /// Confirmed and current, not run.
    pub not_run: usize,
    /// The run failed.
    pub failed: usize,
    /// Over their capacity, or a case without a result.
    pub over: usize,
    /// Run, within their capacity, with something not on the safe side.
    pub not_safe: usize,
    /// Run, with a part not checked.
    pub not_all: usize,
    /// Run and nothing left open.
    pub pass: usize,
    /// The largest usage and its structure.
    pub largest: Option<(String, f64)>,
}

impl LineSummary {
    /// The summary of `rows`; `outdated`: the line changed since they were
    /// read, so no result counts.
    pub fn of(rows: &[LineRow], outdated: bool) -> Self {
        let mut s = Self {
            of: rows.len(),
            ..Self::default()
        };
        for r in rows {
            if r.made.is_err() {
                s.no_cases += 1;
            } else if !r.confirmed {
                s.not_confirmed += 1;
            } else if !r.is_current() {
                s.not_current += 1;
            } else if r.body.is_none() {
                s.no_body += 1;
            } else {
                match &r.ran {
                    Ran::No => s.not_run += 1,
                    Ran::Failed(_) => s.failed += 1,
                    Ran::Done(_) if outdated => s.not_run += 1,
                    Ran::Done(x) => match x.standing {
                        Standing::Fails => s.over += 1,
                        Standing::NotSafe => s.not_safe += 1,
                        Standing::NotAllChecked => s.not_all += 1,
                        Standing::Passes if r.open().is_empty() => s.pass += 1,
                        Standing::Passes => s.not_safe += 1,
                    },
                }
            }
            if !outdated
                && let Some(u) = r.result().and_then(|x| x.usage)
                && (s.largest.as_ref()).is_none_or(|(_, w)| usage_order(u, *w).is_gt())
            {
                s.largest = Some((r.structure.clone(), u));
            }
        }
        s
    }

    /// Every structure was checked (whatever came out).
    pub fn all_checked(&self) -> bool {
        self.of > 0
            && self.not_confirmed
                + self.no_cases
                + self.not_current
                + self.no_body
                + self.not_run
                + self.failed
                + self.not_safe
                + self.not_all
                == 0
    }

    /// The head line: "3 of 72 not confirmed, 1 without a body: NOT ALL
    /// CHECKED".
    pub fn words(&self) -> String {
        let counts: Vec<String> = [
            (self.not_confirmed, "not confirmed"),
            (self.no_cases, "without load cases"),
            (
                self.not_current,
                "with load cases not created or of an older line",
            ),
            (self.no_body, "without a body to check"),
            (self.failed, "failed"),
            (self.not_run, "not run"),
            (self.not_safe, "NOT ON THE SAFE SIDE"),
            (self.not_all, "with a part not checked"),
            (self.over, "over 100 %"),
        ]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, w)| format!("{n} {w}"))
        .collect();
        let head = if counts.is_empty() {
            format!("all {} structures checked, none over 100 %", self.of)
        } else {
            format!("Of {} structures: {}", self.of, counts.join(", "))
        };
        if self.of == 0 {
            "no structure".into()
        } else if self.all_checked() {
            head
        } else {
            format!("{head}: {}", crate::state::NOT_ALL_CHECKED_NOTE)
        }
    }

    /// The largest usage in words, always with what it does not cover.
    pub fn largest_words(&self) -> Option<String> {
        let (id, u) = self.largest.as_ref()?;
        Some(format!(
            "Largest usage {} at {id}{}",
            crate::percent(Some(*u)),
            if self.all_checked() {
                String::new()
            } else {
                format!(", of the {} structures run", self.run())
            }
        ))
    }

    /// Structures with a result.
    pub fn run(&self) -> usize {
        self.over + self.not_safe + self.not_all + self.pass
    }
}

/// How long a run over structures takes, and its memory.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Estimate {
    /// Per kind of body the structure measured and its times.
    pub measured: Vec<(BodyKind, String, CaseTime)>,
}

/// Structures worked on at once: each one's cases share the cores already,
/// so more is not faster (measured, `docs/development/structure-app.md`).
pub const SIDE_BY_SIDE: usize = 4;

/// The memory of one lattice model of [`MEMBERS_MEASURED`] members being
/// solved in all its cases, bytes (measured, 2026-12-23: 0.90 to 0.97 GB for
/// four at once on a line of 78 with 4617 cases, the program itself, the line
/// and the results with it; rounded up).
const LATTICE_BYTES: f64 = 0.25e9;
const MEMBERS_MEASURED: f64 = 312.0;

/// About the memory of a run over lattice bodies of so many members each,
/// bytes: the largest ones at once.
pub fn bytes_of(members: impl Iterator<Item = usize>) -> f64 {
    let mut each: Vec<f64> = members
        .map(|m| LATTICE_BYTES * (m as f64 / MEMBERS_MEASURED).max(1.0))
        .collect();
    each.sort_by(|a, b| b.total_cmp(a));
    each.iter().take(SIDE_BY_SIDE).sum()
}

impl Estimate {
    /// Measures, for each kind of body among `rows`, the structure with the
    /// most members (its time is taken for every one of the kind: too long
    /// rather than too short).
    pub fn measure(many: &ManyPlaced, rows: &[LineRow]) -> Self {
        let mut measured = Vec::new();
        for kind in [BodyKind::Pole, BodyKind::Lattice] {
            let of = (rows.iter().enumerate())
                .filter(|(_, r)| r.body == Some(kind))
                .filter_map(|(k, r)| Some((k, r, r.made.as_ref().ok()?)))
                .max_by_key(|(_, r, m)| (r.members, m.cases.len()));
            if let Some((k, r, made)) = of
                && let Ok(t) = many.measure(k, made, 8)
            {
                measured.push((kind, r.structure.clone(), t));
            }
        }
        Self { measured }
    }

    /// The work of `row`, s: 1 when its kind was not measured.
    pub fn of(&self, row: &LineRow) -> f64 {
        let n = row.made.as_ref().map_or(0, |m| m.cases.len());
        (self.measured.iter())
            .find(|(k, ..)| Some(*k) == row.body)
            .map_or(1.0, |(.., t)| t.of(n).as_secs_f64())
    }

    /// The time of a run over `rows`, s: their work, half of it saved by
    /// working on several at once (measured: a third to a half of the time
    /// is left).
    pub fn seconds<'a>(&self, rows: impl Iterator<Item = &'a LineRow>) -> f64 {
        let (mut sum, mut n) = (0.0, 0);
        for r in rows {
            sum += self.of(r);
            n += 1;
        }
        if n > 1 { sum / 2.0 } else { sum }
    }

    /// Said after the time where it is no measured one (empty: it is): a
    /// structure of a kind whose first cases did not solve.
    pub fn guess_words<'a>(&self, mut rows: impl Iterator<Item = &'a LineRow>) -> &'static str {
        let measured = |r: &LineRow| self.measured.iter().any(|(k, ..)| Some(*k) == r.body);
        if rows.any(|r| !measured(r)) {
            " (a guess: the first cases did not solve)"
        } else {
            ""
        }
    }

    /// About the memory of a run over `rows`, bytes: the largest ones at
    /// once.
    pub fn bytes<'a>(rows: impl Iterator<Item = &'a LineRow>) -> f64 {
        bytes_of(
            rows.filter(|r| r.body == Some(BodyKind::Lattice))
                .map(|r| r.members),
        )
    }
}
