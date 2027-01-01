// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl structure made-cases`: the load cases by a design code at every
//! structure of a line (Project › Structures › Load cases of every structure
//! by a design code… of OHL-Design), from the command line. The structure
//! side's headless tool does the work ([`crate::structure_app_run`]: `ohl`
//! does not depend on its crates); this program reads the project, hands the
//! line and its libraries over as files and writes what comes back: into a
//! project as one command, else beside the structure files.
//!
//! No kind is confirmed here: `--propose` writes them to a file, the user
//! sets `confirmed = true` there, `--confirm` hands it back.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::project::{self, GivenLibraries, Libraries};
use crate::structure_app_run as tool;

/// `format` of the request.
const REQUEST_FORMAT: &str = "ohl-structure-line-request";
/// `format` of the answer.
const REPLY_FORMAT: &str = "ohl-structure-line-reply";
/// The protocol's version.
const PROTOCOL_VERSION: u32 = 1;

/// `ohl structure made-cases`.
#[derive(clap::Args)]
pub struct MadeCasesArgs {
    /// Line file (.ohl.json) or project (.ohl).
    file: PathBuf,
    /// The design code's plugin (its folder).
    #[arg(long)]
    plugin: PathBuf,
    /// Write the kind the plugin proposes for each structure, with its
    /// reason, to this file (.toml), to look through and confirm.
    #[arg(long, value_name = "FILE")]
    propose: Option<PathBuf>,
    /// The file of --propose with `confirmed = true` where the kind is
    /// right: makes the load cases of those structures (into the project,
    /// one Undo; else beside the structure files).
    #[arg(long, value_name = "FILE")]
    confirm: Option<PathBuf>,
    /// Run the confirmed structures with their load cases. The end code is
    /// 0 only when every structure was checked and none is over.
    #[arg(long)]
    run: bool,
    /// Write the table (CSV).
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write the printable report (.html).
    #[arg(long)]
    report: Option<PathBuf>,
    /// Only this structure (repeatable; default: every one).
    #[arg(long = "structure", value_name = "ID")]
    structures: Vec<String>,
    /// Weather case file (default: the project's, else the one next to the
    /// file).
    #[arg(long)]
    weather: Option<PathBuf>,
    /// Load case file (default: the project's, else the one next to the
    /// file).
    #[arg(long)]
    load_cases: Option<PathBuf>,
    /// With the structures' local conditions (wind, ice and snow factors).
    #[arg(long)]
    local: bool,
    /// Wire library (default: the project's own, else the shipped one).
    #[arg(long)]
    library: Option<PathBuf>,
    /// Structure type folder (default: the project's own, else the
    /// `Structures` folder next to the file).
    #[arg(long = "structure-types")]
    structure_types: Option<PathBuf>,
    /// Insulator folder (default: the project's own, else the shipped one).
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// Cross-sections (default: the project's own, else the `Sections`
    /// folder next to the file).
    #[arg(long)]
    sections: Option<PathBuf>,
    /// User name (needed to write into a project).
    #[arg(long)]
    user: Option<String>,
    /// Print the tool's JSON answer as it is.
    #[arg(long)]
    json: bool,
    /// Seconds the tool may take before it is stopped.
    #[arg(long, default_value_t = 3600)]
    timeout: u64,
}

#[derive(Serialize)]
struct LineFiles<'a> {
    line: &'a Path,
    name: &'a str,
    cables: &'a Path,
    structures: &'a Path,
    insulators: &'a Path,
    sections: Option<&'a Path>,
    weather: &'a Path,
    load_cases: &'a Path,
    local: bool,
}

#[derive(Serialize)]
struct Request<'a> {
    format: &'a str,
    version: u32,
    line: LineFiles<'a>,
    plugin: &'a Path,
    structures: &'a [String],
    kinds: Option<&'a Path>,
    propose: Option<&'a Path>,
    create: bool,
    run: bool,
    csv: Option<&'a Path>,
    report: Option<&'a Path>,
    date: Option<String>,
}

#[derive(Deserialize)]
struct Row {
    structure: String,
    structure_type: String,
    kind: String,
    confirmed: bool,
    cases: Option<usize>,
    cases_state: String,
    result: String,
    usage: Option<f64>,
    #[serde(default)]
    no_limit: bool,
    governing: [String; 3],
    open: Vec<String>,
}

#[derive(Deserialize)]
struct MadeFile {
    path: PathBuf,
    text: String,
}

#[derive(Deserialize)]
struct RunTime {
    estimated: f64,
    took: f64,
}

/// The answer (`ohl-structure-line-reply`, version 1); keys this program
/// does not know are passed over.
#[derive(Deserialize)]
struct Answer {
    format: String,
    version: u32,
    ok: bool,
    error: Option<String>,
    #[serde(default)]
    plugin: String,
    #[serde(default)]
    verdict: String,
    #[serde(default)]
    passes: bool,
    #[serde(default)]
    rows: Vec<Row>,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(default)]
    files: Vec<MadeFile>,
    #[serde(default)]
    written: Vec<PathBuf>,
    time: Option<RunTime>,
}

/// The file given, else the project's own of library `kind`, else the only
/// one of extension `ext` next to the file.
fn cases_file(
    given: Option<&Path>,
    libs: &Libraries,
    kind: &str,
    ext: &str,
    file: &Path,
    flag: &str,
) -> Result<PathBuf, String> {
    if let Some(p) = given {
        return Ok(libs.named(kind, p).0);
    }
    if let Some(p) = libs.first(kind) {
        return Ok(p);
    }
    let dir = (file.parent().filter(|d| !d.as_os_str().is_empty())).unwrap_or(Path::new("."));
    let mut beside: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == ext))
        .collect();
    match (beside.pop(), beside.len()) {
        (Some(p), 0) => Ok(p),
        (None, _) => Err(format!("no .{ext} file next to the line: give {flag}")),
        (Some(_), n) => Err(format!(
            "{} .{ext} files next to the line: give {flag}",
            n + 1
        )),
    }
}

/// The line written out for the tool, removed with it.
struct Handed(PathBuf);

impl Drop for Handed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `ohl structure made-cases`.
pub fn made_cases(args: &MadeCasesArgs) -> ExitCode {
    match work(args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn work(args: &MadeCasesArgs) -> Result<ExitCode, String> {
    let program = tool::find()?;
    let in_project = project::is_project(&args.file);
    // (Said before anything is worked out.)
    let user = match (&args.user, in_project && args.confirm.is_some()) {
        (None, true) => return Err("--confirm writes into the project: give --user".into()),
        (u, _) => u.clone().unwrap_or_default(),
    };
    let libs = Libraries::resolve(
        &args.file,
        GivenLibraries {
            cables: args.library.as_deref(),
            structures: args.structure_types.as_deref(),
            insulators: args.insulators.as_deref(),
            sections: args.sections.as_deref(),
        },
    )?;
    if !args.json {
        libs.print(&["cables", "structures", "insulators", "sections"]);
    }
    let weather = cases_file(
        args.weather.as_deref(),
        &libs,
        "weather",
        ohl_weather::WEATHER_FILE_EXTENSION,
        &args.file,
        "--weather",
    )?;
    let load_cases = cases_file(
        args.load_cases.as_deref(),
        &libs,
        "loadcases",
        ohl_loads::LOAD_CASE_FILE_EXTENSION,
        &args.file,
        "--load-cases",
    )?;
    let name = line_name(&args.file)?;
    let handed =
        Handed(std::env::temp_dir().join(format!("ohl-made-cases-{}", std::process::id())));
    let line = if in_project {
        std::fs::create_dir_all(&handed.0).map_err(|e| format!("{}: {e}", handed.0.display()))?;
        let at = handed.0.join("line.ohl.json");
        let line = project::load_line(&args.file)?;
        // (The file handed over holds no routes' library sets.)
        if !line.route_libraries.is_empty() {
            eprintln!(
                "NOT ON THE SAFE SIDE: routes of this line are pinned to releases of their own of \
                 wires, structure types or insulator assemblies, and these load cases read the \
                 model's for every route. A route's own may be heavier or weaker. Safe: OHL-Design \
                 (Structures \u{203a} Load cases of every structure by a design code), whose \
                 loads are the releases', and the structure's usage there; or the routes pinned \
                 to the model's releases"
            );
        }
        std::fs::write(&at, line.to_json()).map_err(|e| format!("{}: {e}", at.display()))?;
        at
    } else {
        args.file.clone()
    };
    let request = Request {
        format: REQUEST_FORMAT,
        version: PROTOCOL_VERSION,
        line: LineFiles {
            line: &line,
            name: &name,
            cables: &libs.cables,
            structures: &libs.structures,
            insulators: &libs.insulators,
            sections: libs.sections.as_deref(),
            weather: &weather,
            load_cases: &load_cases,
            local: args.local,
        },
        plugin: &args.plugin,
        structures: &args.structures,
        kinds: args.confirm.as_deref(),
        propose: args.propose.as_deref(),
        create: args.confirm.is_some(),
        run: args.run,
        csv: args.csv.as_deref(),
        report: args.report.as_deref(),
        date: args.report.is_some().then(ohl_drawing::today),
    };
    let text = serde_json::to_string(&request).map_err(|e| e.to_string())?;
    let (out, _) = tool::ask(&program, &text, Duration::from_secs(args.timeout), true)?;
    let answer: Answer = serde_json::from_str(&out).map_err(|e| {
        format!(
            "{} gave no answer this program reads ({e}); is it of another build? Rebuild \
             both:\n    {}",
            program.display(),
            tool::BUILD
        )
    })?;
    if answer.format != REPLY_FORMAT || answer.version > PROTOCOL_VERSION {
        return Err(format!(
            "{} answers {} version {} (this program reads {REPLY_FORMAT} up to \
             {PROTOCOL_VERSION}): rebuild both:\n    {}",
            program.display(),
            answer.format,
            answer.version,
            tool::BUILD
        ));
    }
    if !answer.ok {
        return Err(answer
            .error
            .unwrap_or_else(|| "the structure side failed".into()));
    }
    let kept = keep(args, &user, &libs, &answer.files)?;
    if args.json {
        print!("{out}");
    } else {
        print_answer(&answer);
        if let Some(k) = kept {
            println!("{k}");
        }
        for p in &answer.written {
            println!("→ {}", p.display());
        }
    }
    // Asked for a check: a pass only when everything was checked.
    Ok(if args.run && !answer.passes {
        ExitCode::from(tool::NOT_PASSING)
    } else {
        ExitCode::SUCCESS
    })
}

/// The line's name, as OHL-Design has it: the project line, else the
/// file's name.
fn line_name(file: &Path) -> Result<String, String> {
    if project::is_project(file) {
        let l = project::open_read_only(file)?.current_line().to_owned();
        if !l.is_empty() {
            return Ok(l);
        }
    }
    let name = (file.file_name()).map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Ok(ohl_core::files::line_file_stem(&name).map_or(name.clone(), str::to_owned))
}

/// Writes the made cases: into the project as one command (one Undo), else
/// beside the structure files. What was done (none: nothing to write).
fn keep(
    args: &MadeCasesArgs,
    user: &str,
    libs: &Libraries,
    files: &[MadeFile],
) -> Result<Option<String>, String> {
    if files.is_empty() {
        return Ok(args.confirm.is_some().then(|| {
            "nothing to create: no confirmed structure without its load cases".to_owned()
        }));
    }
    let n = files.len();
    let what = format!("load cases by a design code of {n} structure(s)");
    // (The structure types given on the command line are not the
    // project's: beside them, as for a line file.)
    if project::is_project(&args.file) && files.iter().all(|f| libs.is_working_copy(&f.path)) {
        let mut session = project::open_existing(&args.file)?;
        let puts: Vec<(String, String, String)> = (files.iter())
            .map(|f| {
                let name = (f.path.file_name())
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                ("loads".to_owned(), name, f.text.clone())
            })
            .collect();
        let commands = session
            .library_puts(user, &puts)
            .map_err(|e| e.to_string())?;
        session
            .apply(user, ohl_session::Command::Batch { commands })
            .map_err(|e| e.to_string())?;
        return Ok(Some(format!("{what} created in the project (one Undo)")));
    }
    let shipped = ohl_core::files::shipped_library("structures");
    if files.iter().any(|f| f.path.starts_with(&shipped)) {
        return Err(
            "the structure types are those shipped with the program: nothing is written \
                    there. Give the line a `Structures` folder of its own"
                .into(),
        );
    }
    for (k, f) in files.iter().enumerate() {
        ohl_files::write_whole(&f.path, f.text.as_bytes())
            .map_err(|e| format!("{k} of {n} written, then: {}: {e}", f.path.display()))?;
    }
    Ok(Some(format!("{what} created beside the structure files")))
}

fn print_answer(a: &Answer) {
    println!("{}", a.plugin);
    for n in &a.notes {
        println!("  {n}");
    }
    for r in &a.rows {
        println!(
            "{} ({}): {}, {}; {} load cases, {}",
            r.structure,
            r.structure_type,
            if r.kind.is_empty() {
                "no kind"
            } else {
                &r.kind
            },
            if r.confirmed {
                "confirmed"
            } else {
                "not confirmed"
            },
            r.cases.map_or("no".to_owned(), |n| n.to_string()),
            r.cases_state,
        );
        let [case, clause, governs] = &r.governing;
        let usage = match r.usage {
            Some(u) => format!(" {} %", ohl_document::limit::percent(u, 1)),
            None if r.no_limit => " no limit (over)".into(),
            None => String::new(),
        };
        if r.result != "not run" {
            println!(
                "  {}{usage}{}",
                r.result,
                if case.is_empty() {
                    String::new()
                } else {
                    format!(" in {case} [{clause}]: {governs}")
                }
            );
        }
        for o in &r.open {
            println!("    {o}");
        }
    }
    if let Some(t) = &a.time {
        println!("run in {:.1} s (estimated {:.0} s)", t.took, t.estimated);
    }
    println!("{}", a.verdict);
}
