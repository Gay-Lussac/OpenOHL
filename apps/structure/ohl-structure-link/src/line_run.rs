// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The table of the load cases by a design code without a window**
//! (2026-12-23; built, in active development, not approved yet): what the
//! command line asks for ([`LineRequest`]) and gets ([`LineAnswer`]). The
//! command line does not depend on the structure application's crates: it
//! starts the headless tool `ohl-structure-report`, which answers with
//! [`answer`]. The line is read, the plugin asked, the cases made and run
//! with the functions of OHL-Design's window ([`crate::line_cases`]).
//!
//! **The made cases are handed back, not written**: into a project they go
//! as one command, which only the asking program can give.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ohl_structure_loads::made_cases_path;
use serde::{Deserialize, Serialize};

use crate::line_cases::{Estimate, LineRow, places_of, read_rows, run_rows};
use crate::line_inputs::{LineFiles, LineInputs, structure_file};
use crate::line_kinds::KindsFile;
use crate::line_report::LineReport;
use crate::made_cases::{Offer, offers};
use crate::many_placed::{ManyPlaced, ManyProgress};

/// `format` of a request.
pub const REQUEST_FORMAT: &str = "ohl-structure-line-request";
/// `format` of an answer.
pub const REPLY_FORMAT: &str = "ohl-structure-line-reply";
/// Version of both.
pub const PROTOCOL_VERSION: u32 = 1;

/// What is asked. Relative paths are taken from the tool's working folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineRequest {
    /// [`REQUEST_FORMAT`].
    pub format: String,
    /// [`PROTOCOL_VERSION`].
    pub version: u32,
    /// The line's files.
    pub line: LineFiles,
    /// The design code's plugin (its folder).
    pub plugin: PathBuf,
    /// The structures (none: every one).
    #[serde(default)]
    pub structures: Vec<String>,
    /// The kinds the user looked through ([`KindsFile`]).
    #[serde(default)]
    pub kinds: Option<PathBuf>,
    /// Write the kinds proposed there ([`KindsFile`]).
    #[serde(default)]
    pub propose: Option<PathBuf>,
    /// Hand back the made cases of the confirmed structures that do not
    /// have them.
    #[serde(default)]
    pub create: bool,
    /// Run the confirmed structures.
    #[serde(default)]
    pub run: bool,
    /// Write the table there (CSV).
    #[serde(default)]
    pub csv: Option<PathBuf>,
    /// Write the report there (HTML).
    #[serde(default)]
    pub report: Option<PathBuf>,
    /// The day written into the report (none: none).
    #[serde(default)]
    pub date: Option<String>,
}

/// One structure of the answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowAnswer {
    /// The structure.
    pub structure: String,
    /// Its type.
    pub structure_type: String,
    /// Its kind, as the plugin names it.
    pub kind: String,
    /// Why, or why its confirmation is gone.
    pub why: String,
    /// The user confirmed it.
    pub confirmed: bool,
    /// Load cases the plugin makes (none: why is in `open`).
    pub cases: Option<usize>,
    /// Where they stand.
    pub cases_state: String,
    /// What its run came to.
    pub result: String,
    /// The largest usage (1: 100 %; none: none, or no limit).
    pub usage: Option<f64>,
    /// The usage has no limit.
    #[serde(default)]
    pub no_limit: bool,
    /// Where it is: load case, clause, what governs.
    pub governing: [String; 3],
    /// What is not on the safe side or not checked.
    pub open: Vec<String>,
}

/// A made-cases file to be written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MadeFile {
    /// The placed structure.
    pub structure: String,
    /// Where it belongs: beside the structure file.
    pub path: PathBuf,
    /// Its text.
    pub text: String,
}

/// How long the run was thought to take, and took.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RunTime {
    /// Structures run.
    pub structures: usize,
    /// Their load cases by the design code.
    pub cases: usize,
    /// Estimated before it, s.
    pub estimated: f64,
    /// Memory estimated for it, bytes.
    pub bytes: f64,
    /// Taken, s.
    pub took: f64,
}

/// The answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LineAnswer {
    /// [`REPLY_FORMAT`].
    pub format: String,
    /// [`PROTOCOL_VERSION`].
    pub version: u32,
    /// It went through (else `error` says why).
    pub ok: bool,
    /// Why it did not.
    pub error: Option<String>,
    /// The tool and its version.
    pub software: String,
    /// The plugin and its version.
    #[serde(default)]
    pub plugin: String,
    /// The table in one line.
    #[serde(default)]
    pub verdict: String,
    /// Every structure was checked, none over, nothing marked.
    #[serde(default)]
    pub passes: bool,
    /// The structures.
    #[serde(default)]
    pub rows: Vec<RowAnswer>,
    /// What applies to all of them.
    #[serde(default)]
    pub notes: Vec<String>,
    /// The made cases to be written.
    #[serde(default)]
    pub files: Vec<MadeFile>,
    /// The files written.
    #[serde(default)]
    pub written: Vec<PathBuf>,
    /// The run (none: none).
    #[serde(default)]
    pub time: Option<RunTime>,
}

impl LineAnswer {
    /// An answer saying why there is none.
    pub fn failed(software: &str, error: String) -> Self {
        Self {
            format: REPLY_FORMAT.into(),
            version: PROTOCOL_VERSION,
            error: Some(error),
            software: software.into(),
            ..Self::default()
        }
    }
}

/// Whether `text` asks for this (another request of the tool otherwise).
pub fn is_line_request(text: &str) -> bool {
    #[derive(Deserialize)]
    struct Head {
        format: String,
    }
    serde_json::from_str::<Head>(text).is_ok_and(|h| h.format == REQUEST_FORMAT)
}

/// Answers request `text`; `say`: how far it is, in words, while it works.
///
/// Expected cost: the line's load cases solved once (seconds for a long
/// line), milliseconds a structure for the plugin; with `run` that of the
/// run, said before it.
pub fn answer(text: &str, software: &str, say: &(dyn Fn(&str) + Sync)) -> LineAnswer {
    let r: Result<LineRequest, _> = serde_json::from_str(text);
    let asked = r.map_err(|e| format!("request: {e}")).and_then(|r| {
        if r.version > PROTOCOL_VERSION {
            return Err(format!(
                "request: version {} is newer than this tool reads ({PROTOCOL_VERSION}): build \
                 ohl-structure-report from the same code as ohl",
                r.version
            ));
        }
        work(&r, software, say)
    });
    asked.unwrap_or_else(|e| LineAnswer::failed(software, e))
}

fn work(
    r: &LineRequest,
    software: &str,
    say: &(dyn Fn(&str) + Sync),
) -> Result<LineAnswer, String> {
    let host = crate::plugin_check::host()?;
    let name = (r.plugin.file_name()).map_or_else(String::new, |n| n.to_string_lossy().into());
    let (found, problems) = offers(host, &[(name, r.plugin.clone())]);
    let offer = found.into_iter().next().ok_or_else(|| {
        let none = format!("{}: makes no load cases of structures", r.plugin.display());
        problems.into_iter().next().unwrap_or(none)
    })?;
    let line = LineInputs::load(&r.line)?;
    let ids: Vec<String> = if r.structures.is_empty() {
        line.inputs
            .line
            .structures
            .iter()
            .map(|s| s.id.clone())
            .collect()
    } else {
        r.structures.clone()
    };
    if let Some(id) = (ids.iter()).find(|id| line.inputs.line.structure(id).is_none()) {
        return Err(format!("no structure {id} in the line"));
    }
    let named: Vec<&str> = ids.iter().map(String::as_str).collect();
    let chosen = match &r.kinds {
        Some(p) => std::fs::read_to_string(p)
            .map_err(|e| e.to_string())
            .and_then(|t| KindsFile::parse(&t)?.chosen(&offer, &named))
            .map_err(|e| format!("{}: {e}", p.display()))?,
        None => Default::default(),
    };
    let structures = (ids.iter())
        .map(|id| {
            let (t, file) = structure_file(&line.inputs.line, Some(&line.types), id);
            (id.clone(), t, file)
        })
        .collect();
    say("The line's load cases are solved");
    let loads = line.inputs.compute()?;
    let (places, without) = places_of(&line.inputs, &loads, &r.line.name, structures);
    let many = ManyPlaced::new(places, &line.sections, host, &offer);
    let mut rows = read_rows(&many, &chosen);
    let mut files = Vec::new();
    if r.create {
        for row in rows.iter_mut().filter(|r| r.to_create()) {
            let Ok(m) = &row.made else { continue };
            files.push(MadeFile {
                structure: row.structure.clone(),
                path: made_cases_path(&row.file, &row.structure),
                text: m.to_toml()?,
            });
            (row.kept, row.kept_problem) = (Some(m.clone()), None);
        }
    }
    let time = (r.run).then(|| run(&many, &mut rows, say));
    // (As the window lists them: those without a structure file last.)
    rows.extend(without);
    let report = LineReport {
        rows: &rows,
        offer: &offer,
        outdated: None,
        notes: &line.notes,
    };
    let mut written = Vec::new();
    let mut write = |to: &Option<PathBuf>, text: &dyn Fn() -> Result<String, String>| {
        let Some(to) = to else { return Ok(()) };
        std::fs::write(to, text()?).map_err(|e| format!("{}: {e}", to.display()))?;
        written.push(to.clone());
        Ok::<_, String>(())
    };
    write(&r.propose, &|| KindsFile::of(&rows, &offer).to_toml(&offer))?;
    write(&r.csv, &|| Ok(report.table().csv()))?;
    write(&r.report, &|| {
        let date = r.date.as_deref().unwrap_or_default();
        Ok(report.document(&r.line.name, date).html())
    })?;
    Ok(LineAnswer {
        ok: true,
        error: None,
        plugin: format!("{} ({})", offer.by.words(), offer.by.code),
        verdict: report.verdict(),
        passes: report.passes(),
        notes: report.definitions(),
        rows: rows.iter().map(|r| row_answer(r, &offer)).collect(),
        files,
        written,
        time,
        ..LineAnswer::failed(software, String::new())
    })
}

/// Runs the rows that can be, saying what it takes before and how far it is.
fn run(many: &ManyPlaced, rows: &mut [LineRow], say: &(dyn Fn(&str) + Sync)) -> RunTime {
    let which: Vec<usize> = (0..rows.len())
        .filter(|&k| rows[k].not_runnable().is_none())
        .collect();
    let estimate = Estimate::measure(many, rows);
    let of = || which.iter().map(|&k| &rows[k]);
    let cases = of()
        .map(|r| r.kept.as_ref().map_or(0, |m| m.cases.len()))
        .sum();
    let mut time = RunTime {
        structures: which.len(),
        cases,
        estimated: estimate.seconds(of()),
        bytes: Estimate::bytes(of()),
        took: 0.0,
    };
    say(&format!(
        "{} structures, {cases} load cases: about {:.0} s{}, {:.1} GB of memory",
        which.len(),
        time.estimated.max(1.0),
        estimate.guess_words(of()),
        time.bytes / 1e9
    ));
    let progress = ManyProgress::new(of().map(|r| estimate.of(r)).collect());
    let started = Instant::now();
    std::thread::scope(|s| {
        let (done, wait) = std::sync::mpsc::channel::<()>();
        s.spawn(|| {
            let wait = wait;
            while wait.recv_timeout(Duration::from_secs(5))
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                let now = progress.now();
                say(&format!(
                    "{} of {} structures, {:.0} s",
                    now.done, now.of, now.seconds
                ));
            }
        });
        run_rows(many, rows, &which, &progress);
        drop(done);
    });
    time.took = started.elapsed().as_secs_f64();
    time
}

fn row_answer(r: &LineRow, offer: &Offer) -> RowAnswer {
    let usage = r.result().and_then(|x| x.usage);
    RowAnswer {
        structure: r.structure.clone(),
        structure_type: r.structure_type.clone(),
        kind: crate::made_cases::kind_name(&offer.offered, &r.entries.kind).to_owned(),
        why: r.why(),
        confirmed: r.confirmed,
        cases: r.made.as_ref().ok().map(|m| m.cases.len()),
        cases_state: r.cases_state(),
        result: r.result_words().to_owned(),
        usage: usage.filter(|u| u.is_finite()),
        no_limit: usage.is_some_and(|u| !u.is_finite()),
        governing: (r.result()).map_or_else(Default::default, |x| {
            [x.case.clone(), x.clause.clone(), x.governs.clone()]
        }),
        open: r.open(),
    }
}
