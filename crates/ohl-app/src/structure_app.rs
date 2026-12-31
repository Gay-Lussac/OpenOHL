// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Edit** on a structure: the structure application (`ohl-structure`,
//! OHL-Structure) started on the structure's file (in a project, its working copy), and
//! the file watched: when it is saved there, the line application stores
//! it into the project and reads the libraries again (as a save of the
//! Structure types page does). The file's time is looked at twice a
//! second at most, only while a structure application runs or a change is
//! waiting. The library folders it was given (the structure file's,
//! `--insulators`, `--sections`, and `Bolts/` beside the file) are watched
//! too: library files imported
//! there (its File › Libraries) are stored into the project
//! ([`Change::Libraries`], [`library_signature`]).
//!
//! On a **placed structure** (Properties › Edit…) the application gets
//! that place's loads: the line's values there in the cases of its
//! structure groups (Structures › Load cases per group: the union of its
//! groups' cases of the load case library; in no group, every case), their
//! unfactored values per quantity and the library's factors — the library
//! cases only since 2026-11-15 (`ohl_structure_link::structure_cases`,
//! `ohl_structure_link::placed_values_with`) — written beside the structure
//! file as `<stem>.<structure>.line-values.json`
//! (`ohl_structure_loads::line_values_path`) and passed with
//! `--line-values FILE --structure ID`; written again (in the background)
//! when the line or its ground changes while the application runs, and read again
//! there. The file also carries the placed structure's own links of its
//! attachment points where they differ from its type's (a relink or a
//! move made here, line-values version 9, 2026-11-15): OHL-Structure says
//! what changed and solves the placed structure with them. The other way,
//! a type file saved there is read again here and what its points' links
//! changed is said in the status line ("T7: point A1 linked to joint 42Y
//! (from OHL-Structure)"). The values typed over its load table come back as
//! `<stem>.<structure>.loads.csv` and are kept in the project (library
//! kind `loads`, beside the structure types) when they change. The
//! project's section library goes along as `--sections`.
//!
//! **OHL-Foundations** (`ohl-foundations`; decided 2026-12-23) is started on
//! a placed structure the same way, with the same line values, and its files
//! are watched the same way: the foundations and grounds saved there are kept
//! in the project ([`Change::Foundations`]), and what is chosen there for the
//! structure ([`Change::Choice`], the choice file beside the structure's)
//! becomes one edit of the line. Only a choice written **while it is
//! watched** counts: one left by an older session never undoes what the line
//! says since.
//!
//! What goes wrong is shown in a window ([`report_window`]) and logged:
//! the program not found (where it was looked for, how to build it); of
//! another build (`ohl-structure --version` compared with [`VERSION`]: a
//! warning, started anyway); stopped with an error (its error output,
//! read on a thread of its own).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_structure_loads::PlacedValues;
use ohl_ui::programs::{Handed, Program, STRUCTURE};

use crate::model::Model;

/// This program's version: the workspace version and the build id (the
/// git commit built from, `build.rs`), as `--version` prints it. The
/// structure application's (`ohl-structure --version`) is compared with
/// it before it is started.
pub const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (build ",
    env!("OHL_BUILD_ID"),
    ")"
);

/// This program, as [`Program::version_warning`] takes it.
const THIS: [&str; 3] = ["ohl-design", "ohl-app", VERSION];

/// A structure application that stops this soon after its start did not
/// start (its error output says why).
const EARLY: Duration = Duration::from_secs(5);

/// How often the files are looked at.
pub(crate) const POLL: Duration = Duration::from_millis(500);

/// How long the line stays unchanged before its values are computed
/// again (a drag changes it many times).
const SETTLE: Duration = Duration::from_millis(1000);

/// The line's version and the ground surface's ([`Model::line_version`],
/// [`crate::revision::Revision::ground`]): the values of another ground are
/// others, the line unchanged (2026-12-25; before, a ground made or changed
/// after the program was opened was not handed over).
type LineAndGround = (u64, u64);

/// A placed structure open in the structure application: whose loads,
/// in which line, and its files beside the structure file.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The placed structure's id.
    pub structure: String,
    /// Its line (the project line, or the line file's name).
    pub line: String,
    /// Its structure type.
    pub structure_type: String,
    /// The line-values file the application reads.
    pub values: PathBuf,
    /// The values typed over its load table (written by the application).
    pub overrides: PathBuf,
    /// The structures of the line whose files were named as its own once
    /// ([`PlacedValues::named_alike`]).
    pub alike: Vec<String>,
}

impl Placed {
    /// Placed structure `structure` (type `structure_type`) of `line`,
    /// edited in structure file `file`.
    pub fn new(file: &Path, structure: &str, line: &str, structure_type: &str) -> Self {
        Self {
            structure: structure.to_owned(),
            line: line.to_owned(),
            structure_type: structure_type.to_owned(),
            values: ohl_structure_loads::line_values_path(file, structure),
            overrides: ohl_structure_loads::overrides_path(file, Some(structure)),
            alike: Vec::new(),
        }
    }

    /// The same, a structure of `line`.
    pub fn among(mut self, line: &ohl_line::Line) -> Self {
        self.alike = ohl_structure_link::named_alike(line, &self.structure);
        self
    }

    /// Before the application starts: a line-values file saying the
    /// values are being computed, unless one is there (its values shown
    /// until the new ones are written).
    pub fn prepare(&self) -> Result<(), String> {
        // (One that does not know the structures named alike: not kept.)
        let there = PlacedValues::load(&self.values).ok();
        if there.is_some_and(|v| v.structure == self.structure && v.named_alike == self.alike) {
            return Ok(());
        }
        self.pending("the line's values are being computed…")
    }

    /// A line-values file without values, saying why.
    pub fn pending(&self, why: &str) -> Result<(), String> {
        self.pending_with(why, &[], None, None)
    }

    /// [`Placed::pending`] with the placed structure's own links, its
    /// measured foot movements (version 11) and what it stands on (version
    /// 14).
    pub fn pending_with(
        &self,
        why: &str,
        links: &[ohl_structure_loads::PlacedLink],
        feet: Option<ohl_structure_loads::PlacedFeet>,
        foundation: Option<ohl_structure_loads::PlacedFoundation>,
    ) -> Result<(), String> {
        let mut v = PlacedValues::pending(&self.structure, &self.line, &self.structure_type, why);
        v.links = links.to_vec();
        v.feet = feet;
        v.foundation = foundation;
        v.named_alike.clone_from(&self.alike);
        v.at_needed_version().save(&self.values)
    }
}

/// The arguments of the structure application on structure file `path`:
/// the insulator assemblies, the angle that means ahead, the section
/// library and, for a placed structure, its id and line-values file.
pub fn arguments(
    path: &Path,
    insulators: Option<&Path>,
    ahead: f64,
    sections: Option<&Path>,
    placed: Option<&Placed>,
) -> Vec<OsString> {
    let handed = Handed {
        file: path,
        insulators,
        ahead,
        sections,
        placed: placed.map(|p| (p.structure.as_str(), p.values.as_path())),
    };
    handed.arguments()
}

pub use ohl_structure_link::line_inputs::LineInputs;

/// What OHL-Structure and OHL-Foundations are told of a line whose routes hold
/// structure types of their own releases: they open the model's files.
pub fn models_file_note(model: &Model) -> Option<String> {
    use ohl_loads::route_types;
    route_types::models_file_note(&route_types::not_the_models(&model.line))
}

/// The line's load cases (its `.ohllc` file; none when there is none or
/// it does not read: the Load cases library says why).
pub fn line_load_cases(model: &Model) -> Vec<ohl_loads::LoadCase> {
    model
        .sources
        .load_cases
        .as_deref()
        .and_then(|p| ohl_loads::LoadCases::load(p).ok())
        .map(|s| s.cases)
        .unwrap_or_default()
}

/// The model as it is now, at the line's calculation level (Project ›
/// Criteria › Calculation options). (Tests; the app passes the Structure
/// loads window's choices, [`inputs_of`].)
#[cfg(test)]
pub fn inputs(model: &Model) -> LineInputs {
    inputs_of(model, false, model.line.solver.structures.level())
}

/// The model as it is now with the Structure loads window's **Use local
/// conditions** (`local`) and its calculation level (`level`;
/// [`crate::loads::LoadsPage::level_for`]): OHL-Structure gets the cases as
/// that window computes them.
pub fn inputs_of(
    model: &Model,
    local: bool,
    level: ohl_line::solve::flexible::CalculationLevel,
) -> LineInputs {
    LineInputs {
        line: ohl_line::Line::clone(&model.line),
        library: model.library.clone(),
        weather: model.cases.iter().map(|c| c.case.clone()).collect(),
        load_cases: line_load_cases(model),
        local,
        links: crate::link_tool::placed_links(model),
        foundations: crate::stands_on::placed(model),
        level: level.flexible().then(|| {
            (
                level,
                model
                    .types
                    .as_ref()
                    .map(|(t, _)| t.clone())
                    .unwrap_or_default(),
                model.section_library().unwrap_or_default(),
            )
        }),
    }
}

/// Computes and writes the line-values file of each of `placed` (or one
/// saying why there are none); what went wrong.
pub fn write_all(inputs: &LineInputs, placed: &[Placed]) -> Vec<String> {
    let loads = inputs.compute();
    placed
        .iter()
        .filter_map(|p| {
            let links = inputs
                .links
                .get(&p.structure)
                .map_or(&[][..], Vec::as_slice);
            let r = match &loads {
                Ok(l) => (inputs.placed_values(l, &p.structure, &p.line))
                    .at_needed_version()
                    .save(&p.values),
                Err(e) => p
                    .pending_with(
                        &format!("no values from the line: {e}"),
                        links,
                        ohl_structure_link::placed_feet(&inputs.line, &p.structure),
                        inputs.foundations.get(&p.structure).cloned(),
                    )
                    .and(Err(e.clone())),
            };
            r.err()
                .map(|e| format!("loads of {} for OHL-Structure: {e}", p.structure))
        })
        .collect()
}

/// The line's name for the header: the project line, else the line
/// file's name.
pub fn line_name(model: &Model) -> String {
    let l = model.project_line();
    if !l.is_empty() {
        return l;
    }
    let name = model
        .sources
        .file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    ohl_core::files::line_file_stem(&name)
        .map(str::to_owned)
        .unwrap_or(name)
}

/// **Edit…** on structure type `id`, asked from placed structure `placed`
/// (none: the Structure types page): the type's file and, for a placed
/// structure, what goes with it ([`StructureApps::launch`] prepares its
/// line-values file).
pub fn prepare_edit(
    model: &Model,
    id: &str,
    placed: Option<&str>,
) -> Result<(PathBuf, Option<Placed>), String> {
    let path = model
        .types
        .as_ref()
        .and_then(|(t, _)| t.path(id))
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("structure type {id}: no file read"))?;
    let placed = placed.map(|s| Placed::new(&path, s, &line_name(model), id).among(&model.line));
    Ok((path, placed))
}

/// A change made in a structure application.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Structure file (path, structure id) saved.
    Structure(PathBuf, String),
    /// Values typed over the load table, or the load cases made by a
    /// design-code plugin, saved or deleted (file, the structure id or
    /// placed structure).
    Loads(PathBuf, String),
    /// Library files imported (or changed) in a folder the application
    /// was given (the folder, the structure id).
    Libraries(PathBuf, String),
    /// Foundations or grounds saved beside the structure file (the
    /// structure id): kept in the project, nothing solved again.
    Foundations(String),
    /// What a placed structure stands on chosen in OHL-Foundations (the
    /// choice file, the placed structure).
    Choice(PathBuf, String),
}

/// A report of the structure application: shown in a window of its own
/// (the text in a box of fixed height) until closed.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The window's title.
    pub title: String,
    /// What happened.
    pub text: String,
    /// An error (else a warning).
    pub error: bool,
}

/// The structure application's error output, read on a thread of its own
/// (so the pipe never fills and nothing waits for it): each line passed
/// on to this program's error output, the last ones kept.
struct Stderr {
    text: Arc<Mutex<String>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// The most of the error output kept, bytes.
const STDERR_KEPT: usize = 64 * 1024;

impl Stderr {
    fn read(pipe: impl std::io::Read + Send + 'static) -> Self {
        use std::io::BufRead;
        let text = Arc::new(Mutex::new(String::new()));
        let kept = Arc::clone(&text);
        let thread = std::thread::spawn(move || {
            let mut reader = std::io::BufReader::new(pipe);
            let mut line = Vec::new();
            loop {
                line.clear();
                match reader.read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let l = String::from_utf8_lossy(&line);
                        eprint!("{l}");
                        if let Ok(mut t) = kept.lock() {
                            t.push_str(&l);
                            if t.len() > STDERR_KEPT {
                                let mut cut = t.len() - STDERR_KEPT;
                                while !t.is_char_boundary(cut) {
                                    cut += 1;
                                }
                                t.drain(..cut);
                            }
                        }
                    }
                }
            }
        });
        Self {
            text,
            thread: Some(thread),
        }
    }

    /// What was read (the program has ended: the rest is waited for a
    /// moment at most).
    fn finish(&mut self) -> String {
        if let Some(t) = self.thread.take() {
            let until = Instant::now() + Duration::from_millis(300);
            while !t.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
            if t.is_finished() {
                let _ = t.join();
            }
        }
        self.text.lock().map(|t| t.clone()).unwrap_or_default()
    }
}

/// A structure application started.
struct Running {
    child: Child,
    started: Instant,
    stderr: Option<Stderr>,
}

/// A structure file open in one of the programs.
struct Watched {
    /// The program.
    program: &'static Program,
    /// The file.
    path: PathBuf,
    /// The structure's id (for messages).
    id: String,
    /// The application, while it runs.
    child: Option<Running>,
    /// The file's time and text when last read.
    modified: Option<SystemTime>,
    text: String,
    /// The placed structure whose loads it shows (none: the type alone).
    placed: Option<Placed>,
    /// The values typed over its load table: the file, its time and text
    /// when last read.
    overrides: (PathBuf, Option<SystemTime>, String),
    /// The load cases a design-code plugin made for the placed structure
    /// (written by the application): the file, its time and text.
    made: Option<(PathBuf, Option<SystemTime>, String)>,
    /// What was chosen for the placed structure to stand on: the file, its
    /// time and text.
    choice: Option<(PathBuf, Option<SystemTime>, String)>,
    /// The library folders the application may import into (the
    /// structure file's folder, its insulators and sections) and what was
    /// in them when last looked ([`library_signature`]).
    libraries: (Vec<PathBuf>, u64),
    /// The folders of the foundations and grounds beside the structure
    /// file, and what was in them.
    foundations: ([PathBuf; 3], u64),
}

/// The library files the structure application imports (its
/// File › Libraries): section libraries, insulator assemblies, poles,
/// structure models, load-case recipes, pylon templates, bolt libraries.
pub const LIBRARY_EXTENSIONS: [&str; 7] =
    ["ohlsec", "ohli", "ohlp", "ohlfe", "ohlslc", "ohlpt", "ohlb"];

/// The foundations and grounds its Foundation panel saves.
const FOUNDATION_EXTENSIONS: [&str; 3] = [
    ohl_foundation_model::foundation::FOUNDATION_FILE_EXTENSION,
    ohl_foundation_model::ground::GROUND_FILE_EXTENSION,
    ohl_foundation_model::parts::PARTS_FILE_EXTENSION,
];

/// The folders of what structures stand on, beside those of the folder `dir`.
pub(crate) fn foundation_folders(dir: &Path) -> [PathBuf; 3] {
    [
        "Foundations",
        "Grounds",
        ohl_foundation_model::parts::PARTS_FOLDER,
    ]
    .map(|d| dir.join(d))
}

/// What the library files in `dirs` are: their names, sizes and times
/// hashed (a file added, changed or removed changes it).
pub fn library_signature(dirs: &[PathBuf]) -> u64 {
    signature(dirs, &LIBRARY_EXTENSIONS)
}

/// [`library_signature`] of the foundations and grounds in `dirs`.
pub(crate) fn foundations_signature(dirs: &[PathBuf]) -> u64 {
    signature(dirs, &FOUNDATION_EXTENSIONS)
}

/// [`library_signature`] of the files with one of `extensions`.
fn signature(dirs: &[PathBuf], extensions: &[&str]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for d in dirs {
        let mut files: Vec<(String, u64, Option<SystemTime>)> = std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|e| {
                extensions
                    .iter()
                    .any(|l| ohl_core::files::has_extension(&e.path(), l))
            })
            .map(|e| {
                let m = e.metadata().ok();
                (
                    e.file_name().to_string_lossy().into_owned(),
                    m.as_ref().map_or(0, std::fs::Metadata::len),
                    m.and_then(|m| m.modified().ok()),
                )
            })
            .collect();
        files.sort();
        d.hash(&mut h);
        files.hash(&mut h);
    }
    h.finish()
}

/// The structure applications started, and their files.
#[derive(Default)]
pub struct StructureApps {
    watched: Vec<Watched>,
    last: Option<Instant>,
    /// The line and ground the placed structures' values were last
    /// computed from.
    values_version: Option<LineAndGround>,
    /// The line check's Use local conditions they were written with.
    values_local: bool,
    /// The calculation level (its number; 0: none yet) they were computed
    /// at.
    values_level: u8,
    /// The line and ground seen last, and since when.
    seen: Option<(LineAndGround, Instant)>,
    /// A computation of the values running: what went wrong, when done.
    computing: Option<Receiver<Vec<String>>>,
    /// The program started (none: `Program::find` it).
    pub program: Option<PathBuf>,
    /// The programs whose version was checked (path, time of the file).
    checked: Vec<(PathBuf, Option<SystemTime>)>,
    /// What went wrong (or is worth a warning), shown in windows until
    /// closed ([`report_window`]).
    pub reports: Vec<Report>,
    /// What the line took last from OHL-Foundations, by placed structure.
    pub taken: std::collections::HashMap<String, ohl_foundation_model::choice::StandsOn>,
    /// Tests: the names of the programs launched so.
    #[cfg(test)]
    pub dry_names: Vec<&'static str>,
    /// Tests: the arguments of each launch, recorded instead of starting
    /// the program.
    #[cfg(test)]
    pub dry_run: Option<Vec<Vec<OsString>>>,
}

impl StructureApps {
    /// Starts `program` on `path` (structure `id`), with
    /// the insulator assemblies of `insulators`, the angle `ahead`, the
    /// section library `sections` and, on a placed structure, its line
    /// values (`placed`: the file prepared first, [`Placed::prepare`]);
    /// the files are watched from now on. One already running on the file
    /// is not started again. Not found, or not started: a report too
    /// ([`StructureApps::reports`]); of another build: a warning, started
    /// anyway. Its error output is read, and shown when it stops with an
    /// error.
    #[allow(clippy::too_many_arguments)]
    pub fn launch(
        &mut self,
        program: &'static Program,
        path: &Path,
        id: &str,
        insulators: Option<&Path>,
        ahead: f64,
        sections: Option<&Path>,
        placed: Option<Placed>,
    ) -> Result<(), String> {
        let title = program.title;
        // (OHL-Foundations writes no structure: several places of one type
        // may be open in it.)
        let writes = program == &STRUCTURE;
        if let Some(k) = self.watched.iter_mut().position(|w| {
            w.program == program
                && w.path == path
                && (writes || w.placed == placed)
                && w.child
                    .as_mut()
                    .is_some_and(|c| c.child.try_wait().ok().flatten().is_none())
        }) {
            // Open already: with another place's loads, or none (opened
            // from the structure library), said with what to do.
            let open_with = self.watched[k].placed.as_ref().map(|p| p.structure.clone());
            let asked = placed.as_ref().map(|p| p.structure.clone());
            let text = match (&open_with, &asked) {
                (o, Some(a)) if o.as_ref() != Some(a) => format!(
                    "structure type {id} is open in {title} already, {}: close it there, \
                     then Open in {title}… on {a} again to have the loads of {a}",
                    match o {
                        Some(o) => format!("with the loads of {o}"),
                        None => "without loads (opened from the structure library)".into(),
                    }
                ),
                _ => format!("structure {id} is open in {title} already"),
            };
            log::info!("{text}");
            if open_with != asked && asked.is_some() {
                self.reports.push(Report {
                    title: format!("{title} is open already"),
                    text: text.clone(),
                    error: false,
                });
            }
            return Err(text);
        }
        if let Some(p) = &placed {
            p.prepare()?;
        }
        let args = arguments(path, insulators, ahead, sections, placed.as_ref());
        #[cfg(test)]
        if let Some(dry) = &mut self.dry_run {
            dry.push(args);
            self.dry_names.push(program.name);
            return Ok(());
        }
        let file = match self.program.clone().map_or_else(|| program.find(), Ok) {
            Ok(p) => p,
            Err(e) => {
                log::info!("{title} not found: {e}");
                self.reports.push(Report {
                    title: format!("{title} was not found"),
                    text: e,
                    error: true,
                });
                return Err(format!(
                    "{title} ({}) was not found: {}",
                    program.name,
                    program.build()
                ));
            }
        };
        if file.is_file() {
            self.check_version(program, &file);
        }
        let shown: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        log::info!("starting {title}: {} {}", file.display(), shown.join(" "));
        let spawned = std::process::Command::new(&file)
            .args(&args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn();
        let mut child = match spawned {
            Ok(c) => {
                crate::library_copies::edited_outside();
                c
            }
            Err(e) => {
                let text = format!(
                    "{} could not be started: {e}\n\nArguments: {}\n\nBuild it again (in the \
                     OpenOHL folder):\n    {}",
                    file.display(),
                    shown.join(" "),
                    program.build(),
                );
                log::info!("{text}");
                self.reports.push(Report {
                    title: format!("{title} did not start"),
                    text,
                    error: true,
                });
                return Err(format!("{}: {e}", file.display()));
            }
        };
        let stderr = child.stderr.take().map(Stderr::read);
        let fresh = placed.is_some();
        // The folders it imports libraries into: given, else its defaults
        // beside the file (`Insulators/`, `Sections/`); its bolt libraries
        // in `Bolts/` beside it.
        let beside = path.parent().unwrap_or(Path::new("."));
        let folder = |p: &Path| {
            if p.is_file() {
                p.parent().unwrap_or(beside).to_path_buf()
            } else {
                p.to_path_buf()
            }
        };
        let extra = vec![
            insulators.map_or_else(|| beside.join("Insulators"), folder),
            sections.map_or_else(|| beside.join("Sections"), folder),
            beside.join(ohl_structures::bolts::BOLTS_FOLDER),
        ];
        self.watch_running(
            program,
            path,
            id,
            Some(Running {
                child,
                started: Instant::now(),
                stderr,
            }),
            placed,
            extra,
        );
        if fresh {
            // Computed for the new place at the next look.
            self.values_version = None;
            self.seen = None;
        }
        Ok(())
    }

    /// Once per program file (until it is built again): its version
    /// compared with this program's; another build is a warning.
    pub(crate) fn check_version(&mut self, program: &'static Program, file: &Path) {
        let modified = std::fs::metadata(file).and_then(|m| m.modified()).ok();
        let key = (file.to_path_buf(), modified);
        if self.checked.contains(&key) {
            return;
        }
        self.checked.push(key);
        let warning = match program.version_of(file) {
            Ok(v) => {
                log::info!("{} {}: {v}", program.title, file.display());
                program.version_warning(file, &v, THIS)
            }
            Err(e) => {
                log::info!("{} version: {e}", program.title);
                Some(format!(
                    "Its version could not be read ({e}): it may be an older build. Rebuild both \
                     (in the OpenOHL folder):\n    {}\n\nIt was started anyway.",
                    program.build_with("ohl-app")
                ))
            }
        };
        if let Some(text) = warning {
            log::info!("{} of another build (here {VERSION})", program.title);
            self.reports.push(Report {
                title: format!("{} is from another build", program.title),
                text,
                error: false,
            });
        }
    }

    /// Watches `path` (structure `id`, `placed`: the placed structure),
    /// edited by `child` (none: by someone else). Tests: the file saved
    /// elsewhere.
    #[cfg(test)]
    pub fn watch(&mut self, path: &Path, id: &str, child: Option<Child>, placed: Option<Placed>) {
        let running = child.map(|child| Running {
            child,
            started: Instant::now(),
            stderr: None,
        });
        self.watch_running(&STRUCTURE, path, id, running, placed, Vec::new());
    }

    /// Watches `path` as [`StructureApps::watch`], and the library folders
    /// `libraries` besides the file's own.
    #[cfg(test)]
    pub fn watch_libraries(&mut self, path: &Path, id: &str, libraries: Vec<PathBuf>) {
        self.watch_running(&STRUCTURE, path, id, None, None, libraries);
    }

    /// Watches `path` as OHL-Foundations has it open at `placed`.
    #[cfg(test)]
    pub fn watch_foundations(&mut self, path: &Path, id: &str, placed: Placed) {
        let program = &ohl_ui::programs::FOUNDATIONS;
        self.watch_running(program, path, id, None, Some(placed), Vec::new());
    }

    fn watch_running(
        &mut self,
        program: &'static Program,
        path: &Path,
        id: &str,
        child: Option<Running>,
        placed: Option<Placed>,
        extra: Vec<PathBuf>,
    ) {
        let mut dirs = vec![path.parent().unwrap_or(Path::new(".")).to_path_buf()];
        for d in extra {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
        let found = library_signature(&dirs);
        let beside = path.parent().unwrap_or(Path::new("."));
        let foundations = foundation_folders(beside);
        let stand_on = signature(&foundations, &FOUNDATION_EXTENSIONS);
        let (modified, text) = read(path);
        let at = placed.as_ref().map_or_else(
            || ohl_structure_loads::overrides_path(path, None),
            |p| p.overrides.clone(),
        );
        let (m, t) = read(&at);
        let made = placed.as_ref().map(|p| {
            let at = ohl_structure_loads::made_cases_path(path, &p.structure);
            let (m, t) = read(&at);
            (at, m, t)
        });
        let choice = placed.as_ref().map(|p| {
            let at = ohl_structure_loads::foundation_choice_path(path, Some(&p.structure));
            let (m, t) = read(&at);
            (at, m, t)
        });
        self.watched.retain(|w| {
            w.program != program || w.path != path || (program != &STRUCTURE && w.placed != placed)
        });
        self.watched.push(Watched {
            program,
            path: path.to_path_buf(),
            id: id.to_owned(),
            child,
            modified,
            text,
            placed,
            overrides: (at, m, t),
            made,
            choice,
            libraries: (dirs, found),
            foundations: (foundations, stand_on),
        });
    }

    /// Whether structure file `path` is open in a structure application
    /// still running (an edit of the file elsewhere would be overwritten
    /// by its save).
    pub fn is_open(&mut self, path: &Path) -> bool {
        self.watched.iter_mut().any(|w| {
            w.program == &STRUCTURE
                && w.path == path
                && w.child
                    .as_mut()
                    .is_some_and(|c| c.child.try_wait().ok().flatten().is_none())
        })
    }

    /// Whether a file is watched (the caller asks for a frame now and
    /// then).
    pub fn active(&self) -> bool {
        !self.watched.is_empty()
    }

    /// The placed structures whose loads are shown in a structure
    /// application.
    pub fn placed(&self) -> Vec<Placed> {
        let mut out: Vec<Placed> = Vec::new();
        for p in self.watched.iter().filter_map(|w| w.placed.as_ref()) {
            if !out.contains(p) {
                out.push(p.clone());
            }
        }
        out
    }

    /// The files saved since last looked at, at most every half second:
    /// structure files, and the values typed over a load table; files
    /// whose application has ended are looked at once more and dropped.
    pub fn poll(&mut self) -> Vec<Change> {
        if self.last.is_some_and(|t| t.elapsed() < POLL) {
            return Vec::new();
        }
        self.last = Some(Instant::now());
        let mut changed = Vec::new();
        for w in &mut self.watched {
            let modified = std::fs::metadata(&w.path).and_then(|m| m.modified()).ok();
            if modified != w.modified {
                let (m, text) = read(&w.path);
                w.modified = m;
                // Only a change of content (not a save of the same text).
                if !text.is_empty() && text != w.text {
                    w.text = text;
                    changed.push(Change::Structure(w.path.clone(), w.id.clone()));
                }
            }
            for (at, before, old) in std::iter::once(&mut w.overrides).chain(&mut w.made) {
                let modified = std::fs::metadata(&*at).and_then(|m| m.modified()).ok();
                if modified != *before {
                    let (m, text) = read(at);
                    *before = m;
                    if text != *old {
                        *old = text;
                        let whose = w.placed.as_ref().map_or(&w.id, |p| &p.structure);
                        changed.push(Change::Loads(at.clone(), whose.clone()));
                    }
                }
            }
            let (dirs, before) = &mut w.libraries;
            let now = library_signature(dirs);
            if now != *before {
                *before = now;
                changed.push(Change::Libraries(dirs[0].clone(), w.id.clone()));
            }
            let (dirs, before) = &mut w.foundations;
            let now = signature(&*dirs, &FOUNDATION_EXTENSIONS);
            if now != *before {
                *before = now;
                changed.push(Change::Foundations(w.id.clone()));
            }
            // (After the files it names.)
            if let Some((at, before, old)) = &mut w.choice {
                let modified = std::fs::metadata(&*at).and_then(|m| m.modified()).ok();
                if modified != *before {
                    let (m, text) = read(at);
                    *before = m;
                    if text != *old {
                        *old = text;
                        if let Some(p) = w.placed.as_ref().filter(|_| !old.is_empty()) {
                            changed.push(Change::Choice(at.clone(), p.structure.clone()));
                        }
                    }
                }
            }
        }
        // (The same files are watched twice while both programs have them
        // open.)
        let mut once: Vec<Change> = Vec::new();
        for c in changed {
            if !once.contains(&c) {
                once.push(c);
            }
        }
        let changed = once;
        let mut reports = Vec::new();
        self.watched.retain_mut(|w| {
            let Some(r) = &mut w.child else {
                return true;
            };
            let status = match r.child.try_wait() {
                Ok(None) => return true,
                Ok(Some(s)) => s,
                Err(e) => {
                    log::info!("{} on {}: {e}", w.program.title, w.id);
                    return false;
                }
            };
            let after = r.started.elapsed();
            let stderr = r.stderr.as_mut().map(Stderr::finish).unwrap_or_default();
            if status.success() {
                log::info!("{} on {} closed", w.program.title, w.id);
            } else {
                log::info!(
                    "{} on {} stopped after {:.1} s: {status}",
                    w.program.title,
                    w.id,
                    after.as_secs_f64()
                );
                reports.push(stopped(
                    w.program,
                    &w.id,
                    &status.to_string(),
                    after,
                    &stderr,
                ));
            }
            false
        });
        self.reports.extend(reports);
        changed
    }

    /// While placed structures are open in a structure application: their
    /// line-values files written again when the line or its ground changed (once it has
    /// been unchanged for a second; computed on a thread of their own, one
    /// computation at a time), and when the line's check's **Use local
    /// conditions** (`local`) changed. What went wrong in a computation
    /// finished.
    pub fn refresh_values(
        &mut self,
        model: &Model,
        local: bool,
        level: ohl_line::solve::flexible::CalculationLevel,
    ) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(rx) = &self.computing {
            match rx.try_recv() {
                Ok(errors) => {
                    out = errors;
                    self.computing = None;
                }
                Err(TryRecvError::Disconnected) => {
                    out.push("the line's values for OHL-Structure: stopped".into());
                    self.computing = None;
                }
                Err(TryRecvError::Empty) => return out,
            }
        }
        let placed = self.placed();
        let version = (model.line_version, model.revisions.ground_there());
        if placed.is_empty()
            || (self.values_version == Some(version)
                && self.values_local == local
                && self.values_level == level.number())
        {
            return out;
        }
        // The switch changed, the line not: at once.
        if self.values_version == Some(version) {
            self.seen = None;
            self.values_version = None;
        }
        // A new place is computed at once; a changed line once it settles.
        match self.seen {
            Some((v, since)) if v == version && since.elapsed() < SETTLE => return out,
            Some((v, _)) if v == version => {}
            _ if self.values_version.is_none() => {}
            _ => {
                self.seen = Some((version, Instant::now()));
                return out;
            }
        }
        self.seen = Some((version, Instant::now()));
        self.values_version = Some(version);
        self.values_local = local;
        self.values_level = level.number();
        let mut inputs = inputs_of(model, local, level);
        let terrain = model.ground.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for p in placed.iter().filter(|_| terrain.is_some()) {
                let of = (inputs.line.structure(&p.structure)).zip(terrain.as_deref());
                if let (Some(f), Some((s, t))) = (inputs.foundations.get_mut(&p.structure), of) {
                    crate::stands_on::see_terrain(f, t, s);
                }
            }
            let _ = tx.send(write_all(&inputs, &placed));
        });
        self.computing = Some(rx);
        out
    }
}

/// The report of `program` (on structure `id`) that stopped
/// with `status` after `after`, with its error output `stderr`.
pub fn stopped(program: &Program, id: &str, status: &str, after: Duration, stderr: &str) -> Report {
    let title = program.title;
    let early = after < EARLY;
    let mut text = format!(
        "{title} on {id} stopped {} ({status}).",
        if early {
            format!("right after it started ({:.1} s)", after.as_secs_f64())
        } else {
            format!("after {:.0} s", after.as_secs_f64())
        }
    );
    if stderr.trim().is_empty() {
        text.push_str("\n\nIt wrote no error output.");
    } else {
        text.push_str("\n\nIts error output:\n");
        text.push_str(stderr.trim_end());
    }
    if early {
        text.push_str(&format!(
            "\n\nAn older build may not read the file: rebuild both (in the OpenOHL \
             folder):\n    {}",
            program.build_with("ohl-app")
        ));
    }
    Report {
        title: if early {
            format!("{title} did not start")
        } else {
            format!("{title} stopped with an error")
        },
        text,
        error: true,
    }
}

/// The reports of `apps`, a window each (the text in a box of fixed
/// height, selectable to copy), until closed.
pub fn report_window(ctx: &egui::Context, apps: &mut StructureApps) {
    let mut close = None;
    for (k, r) in apps.reports.iter().enumerate() {
        let mut open = true;
        crate::menu::window(&r.title)
            .id(egui::Id::new(("structure-app-report", k)))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                let color = if r.error {
                    ui.visuals().error_fg_color
                } else {
                    ui.visuals().warn_fg_color
                };
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("structure-app-report-text", k))
                        .max_height(crate::menu::TEXT_BOX_HEIGHT)
                        .min_scrolled_height(crate::menu::TEXT_BOX_HEIGHT)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&r.text).color(color))
                                    .selectable(true),
                            );
                        });
                });
                if ui.button("Close").clicked() {
                    close = Some(k);
                }
            });
        if !open {
            close = Some(k);
        }
    }
    if let Some(k) = close {
        apps.reports.remove(k);
    }
}

/// The file's time and text (none and empty when it cannot be read).
fn read(path: &Path) -> (Option<SystemTime>, String) {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    (modified, std::fs::read_to_string(path).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use ohl_ui::programs::find_in;

    use super::*;
    use crate::app::App;
    use crate::model::{self, Sources};
    use crate::selection::Selection;

    /// The structure application is found next to the program (or the
    /// folder above it), else on the PATH; nowhere: none.
    #[test]
    fn found_next_to_the_program_or_on_the_path() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-design-find-{}", std::process::id())),
        );
        let (bin, deps, other) = (dir.join("bin"), dir.join("bin/deps"), dir.join("other"));
        for d in [&deps, &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        let name = format!("{}{}", STRUCTURE.name, std::env::consts::EXE_SUFFIX);
        assert_eq!(find_in(Some(&deps), None, STRUCTURE.name), None);
        std::fs::write(other.join(&name), "").unwrap();
        let path = std::env::join_paths([other.clone()]).unwrap();
        assert_eq!(
            find_in(Some(&deps), Some(path.clone()), STRUCTURE.name),
            Some(other.join(&name))
        );
        // Next to the program first (tests run one folder below it).
        std::fs::write(bin.join(&name), "").unwrap();
        assert_eq!(
            find_in(Some(&deps), Some(path), STRUCTURE.name),
            Some(bin.join(&name))
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A section library or insulator assembly imported in the structure
    /// application (into the folders it was given, or beside the file) is
    /// a change of the libraries; other files there are not.
    #[test]
    fn libraries_imported_there_are_a_change() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-design-libs-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        let (structures, sections) = (dir.join("structures"), dir.join("sections"));
        std::fs::create_dir_all(&structures).unwrap();
        std::fs::create_dir_all(&sections).unwrap();
        let path = structures.join("t.ohls");
        std::fs::write(&path, "id = \"t\"\n").unwrap();
        let mut apps = StructureApps::default();
        apps.watch_libraries(&path, "t", vec![sections.clone()]);
        assert!(apps.poll().is_empty());
        // Not a library file: nothing.
        std::fs::write(structures.join("t.line-values.json"), "{}").unwrap();
        std::thread::sleep(POLL + Duration::from_millis(50));
        assert!(apps.poll().is_empty());
        std::fs::write(sections.join("mine.ohlsec"), "format = \"ohl-sections\"\n").unwrap();
        std::thread::sleep(POLL + Duration::from_millis(50));
        assert_eq!(
            apps.poll(),
            vec![Change::Libraries(structures.clone(), "t".into())]
        );
        std::fs::write(structures.join("p.ohlp"), "id = \"p\"\n").unwrap();
        std::thread::sleep(POLL + Duration::from_millis(50));
        assert_eq!(apps.poll().len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Edit… on a structure with a type; its file, saved in the structure
    /// application (here: written), comes back into the line: the
    /// libraries are read again and the Structure types page shows the new
    /// text.
    #[test]
    fn a_structure_saved_there_comes_back_into_the_line() {
        use crate::library::LibraryKind;
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let ex = root.join("examples/synthetic-line");
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-design-structure-app-{}", std::process::id())),
        );
        let structures = dir.join("Structures");
        std::fs::create_dir_all(&structures).unwrap();
        for e in std::fs::read_dir(ex.join("Structures")).unwrap() {
            let p = e.unwrap().path();
            std::fs::copy(&p, structures.join(p.file_name().unwrap())).unwrap();
        }
        let model = model::load(
            Sources {
                file: ex.join("synthetic-line-typed.ohl.json"),
                library: Some(root.join("libraries/cables")),
                structures: Some(structures.clone()),
                point_budget: 1000,
                corridor: 60.0,
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1500.0, 950.0))
            .build_eframe(|_| App::with_model(model, None));
        harness.run();
        {
            let r = harness.state_mut().ready().unwrap();
            r.selection = Selection::Structure("T2".into());
            // The arguments recorded (the program is not started).
            r.structure_apps.dry_run = Some(Vec::new());
        }
        harness.run();
        harness
            .get_by_label(crate::properties::OPEN_IN_STRUCTURE_APP)
            .click();
        harness.run();
        let path = structures.join("type-02.ohls");
        {
            let r = harness.state_mut().ready().unwrap();
            let launched = r.structure_apps.dry_run.take().unwrap();
            assert_eq!(launched.len(), 1, "{:?}", r.status);
            let args: Vec<String> = launched[0]
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            assert_eq!(args[0], path.to_string_lossy());
            let after = |flag: &str| {
                let k = args.iter().position(|a| a == flag).unwrap();
                args[k + 1].clone()
            };
            assert_eq!(after("--structure"), "T2");
            assert_eq!(
                after("--line-values"),
                structures
                    .join("type-02.T2.line-values.json")
                    .to_string_lossy()
            );
            assert_eq!(after("--ahead"), "0");
            assert!(args.iter().any(|a| a == "--insulators"));
            assert!(args.iter().any(|a| a == "--sections"));
        }
        let name = |h: &mut Harness<'_, App>| {
            let r = h.state_mut().ready().unwrap();
            let types = &r.model.types.as_ref().unwrap().0;
            types.get("type-02").unwrap().name.clone()
        };
        assert_eq!(name(&mut harness), "type-02 (2 structures, e.g. T2)");
        {
            let r = harness.state_mut().ready().unwrap();
            r.structure_apps.watch(&path, "type-02", None, None);
            r.edit_type("type-02");
        }
        harness.run();
        // Saved in the structure application.
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(
            &path,
            text.replace(
                "name = \"type-02 (2 structures, e.g. T2)\"",
                "name = \"renamed\"",
            ),
        )
        .unwrap();
        let later = SystemTime::now() + Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(later)
            .unwrap();
        std::thread::sleep(POLL + Duration::from_millis(100));
        harness.run();
        assert_eq!(name(&mut harness), "renamed");
        let r = harness.state_mut().ready().unwrap();
        let page = &r.libraries[&LibraryKind::StructureTypes];
        assert!(page.text().unwrap().contains("name = \"renamed\""));
        assert!(!page.dirty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The Edit tool on structure T2 (decided 2026-10-25): the structure
    /// page's button opens T2 in OHL-Structure with the line's loads (its
    /// load cases), not the type alone; the type alone is beside it.
    #[test]
    fn the_edit_tool_opens_the_structure_of_the_line() {
        use crate::library::LibraryKind;
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let ex = root.join("examples/synthetic-line");
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-design-edit-tool-{}", std::process::id())),
        );
        let structures = dir.join("Structures");
        std::fs::create_dir_all(&structures).unwrap();
        for e in std::fs::read_dir(ex.join("Structures")).unwrap() {
            let p = e.unwrap().path();
            std::fs::copy(&p, structures.join(p.file_name().unwrap())).unwrap();
        }
        let model = model::load(
            Sources {
                file: ex.join("synthetic-line-typed.ohl.json"),
                library: Some(root.join("libraries/cables")),
                structures: Some(structures.clone()),
                weather: Some(ex.join("weather-cases.ohlwc")),
                load_cases: Some(ex.join("load-cases.ohllc")),
                point_budget: 1000,
                corridor: 60.0,
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1500.0, 950.0))
            .build_eframe(|_| App::with_model(model, None));
        harness.run();
        {
            let r = harness.state_mut().ready().unwrap();
            r.structure_apps.dry_run = Some(Vec::new());
            // What the Edit tool does on T2 (a line file is read-only: the
            // tool itself refuses here).
            r.edit_placed_type("type-02", "T2");
            let page = r
                .libraries
                .get(&LibraryKind::StructureTypes)
                .unwrap_or_else(|| panic!("{:?}", r.status));
            assert_eq!(page.workspace.placed.as_deref(), Some("T2"));
        }
        harness.run();
        harness.get_by_label("Open T2 in OHL-Structure…").click();
        harness.run();
        let r = harness.state_mut().ready().unwrap();
        let launched = r.structure_apps.dry_run.take().unwrap();
        assert_eq!(launched.len(), 1, "{:?}", r.status);
        let args: Vec<String> = launched[0]
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let k = args.iter().position(|a| a == "--structure").unwrap();
        assert_eq!(args[k + 1], "T2");
        assert!(args.iter().any(|a| a == "--line-values"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Edit… on placed structure T2: the type's file, the arguments with
    /// the structure and its line-values file, the file prepared (being
    /// computed) and then written with T2's values in every load case
    /// (T4, of the same type, among the other places); values typed in
    /// the structure application (its overrides file written) come back
    /// as a change of T2's loads.
    #[test]
    fn edit_on_a_placed_structure_hands_over_its_line_values() {
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let ex = root.join("examples/synthetic-line");
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-design-placed-{}", std::process::id())),
        );
        let structures = dir.join("Structures");
        std::fs::create_dir_all(&structures).unwrap();
        for e in std::fs::read_dir(ex.join("Structures")).unwrap() {
            let p = e.unwrap().path();
            std::fs::copy(&p, structures.join(p.file_name().unwrap())).unwrap();
        }
        let mut model = model::load(
            Sources {
                file: ex.join("synthetic-line-typed.ohl.json"),
                library: Some(root.join("libraries/cables")),
                structures: Some(structures.clone()),
                weather: Some(ex.join("weather-cases.ohlwc")),
                load_cases: Some(ex.join("load-cases.ohllc")),
                point_budget: 1000,
                corridor: 60.0,
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap();
        let (path, placed) = prepare_edit(&model, "type-02", Some("T2")).unwrap();
        assert_eq!(path, structures.join("type-02.ohls"));
        let placed = placed.unwrap();
        assert_eq!(
            placed.values,
            structures.join("type-02.T2.line-values.json")
        );
        assert_eq!(placed.overrides, structures.join("type-02.T2.loads.csv"));
        assert_eq!(placed.line, "synthetic-line-typed");
        let args = arguments(&path, None, 90.0, Some(&dir), Some(&placed));
        let args: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let after = |flag: &str| {
            let k = args.iter().position(|a| a == flag).unwrap();
            args[k + 1].clone()
        };
        assert_eq!(after("--structure"), "T2");
        assert_eq!(after("--line-values"), placed.values.to_string_lossy());
        assert_eq!(after("--sections"), dir.to_string_lossy());
        // Prepared: the file is there before the application starts.
        placed.prepare().unwrap();
        let v = PlacedValues::load(&placed.values).unwrap();
        assert_eq!((v.structure.as_str(), v.values.values.len()), ("T2", 0));
        assert!(v.note.is_some());
        // Computed (on a thread of its own in the application), with the
        // creep stretch of the example (as the core's integration test).
        model.line.creep_stretch.creep_case = Some("everyday".into());
        let library = model.sources.load_cases.take();
        assert_eq!(
            write_all(&inputs(&model), std::slice::from_ref(&placed)).len(),
            1
        );
        let v = PlacedValues::load(&placed.values).unwrap();
        let note = v.note.unwrap();
        assert!(
            note.contains(ohl_structure_link::line_inputs::NO_CASES),
            "nothing sent without a load case library"
        );
        // OHL-Structure knows it by its beginning: "the project has no
        // load cases" there (F16 of the 2026-11-14 review).
        assert!(
            note.strip_prefix("no values from the line: ")
                .is_some_and(|w| w.starts_with(ohl_structure_loads::NO_LOAD_CASE_FILE)),
            "{note}"
        );
        // The load case library (decided 2026-11-03: "The library's
        // cases"): T2's set of it — every case, it gives none — as its
        // load cases, factored as the library says.
        model.sources.load_cases = library;
        assert!(write_all(&inputs(&model), std::slice::from_ref(&placed)).is_empty());
        let v = PlacedValues::load(&placed.values).unwrap();
        assert_eq!(v.cases, ["everyday", "wind", "ice"]);
        let names: Vec<&str> = v.library_cases.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["everyday", "wind", "ice"]);
        assert_eq!(v.library_cases[1].line[0].transverse, 1.4);
        assert_eq!(v.library_cases[2].strength, 0.9);
        // T2 in a group taking only "wind": only that one, its groups said.
        let mut g = ohl_line::StructureGroup::new("wind only");
        g.structures = vec!["T2".into()];
        g.load_cases = vec!["wind".into()];
        model.line.structure_groups = vec![g];
        assert!(write_all(&inputs(&model), std::slice::from_ref(&placed)).is_empty());
        let v = PlacedValues::load(&placed.values).unwrap();
        assert_eq!(v.cases, ["wind"]);
        assert_eq!(v.library_cases.len(), 1);
        assert!(
            v.note
                .as_deref()
                .is_some_and(|n| n.contains("Groups: T2 is in wind only")),
            "{:?}",
            v.note
        );
        assert!(v.others.iter().any(|o| o.structure == "T4"));
        // The weather cases once sent unfactored (Loads for structures,
        // before 2026-11-15): kept as read, no longer sent.
        model.line.structure_loads.weather_cases = vec!["everyday".into(), "high wind".into()];
        assert!(write_all(&inputs(&model), std::slice::from_ref(&placed)).is_empty());
        let v = PlacedValues::load(&placed.values).unwrap();
        assert_eq!(v.cases, ["wind"]);
        assert!(
            v.sources
                .iter()
                .all(|s| *s == ohl_structure_loads::CaseSource::LoadCase)
        );
        // Typed loads saved there: a change of T2's loads.
        let mut apps = StructureApps::default();
        apps.watch(&path, "type-02", None, Some(placed.clone()));
        assert_eq!(apps.placed(), std::slice::from_ref(&placed));
        std::fs::write(&placed.overrides, "case,load\n").unwrap();
        let later = SystemTime::now() + Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(&placed.overrides)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert_eq!(
            apps.poll(),
            [Change::Loads(placed.overrides.clone(), "T2".into())]
        );
        // The load cases a plugin made for T2, too: created, then deleted.
        let made = ohl_structure_loads::made_cases_path(&path, "T2");
        for text in [Some("cases"), None] {
            match text {
                Some(t) => std::fs::write(&made, t).unwrap(),
                None => std::fs::remove_file(&made).unwrap(),
            }
            std::thread::sleep(POLL + Duration::from_millis(50));
            assert_eq!(apps.poll(), [Change::Loads(made.clone(), "T2".into())]);
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Not found: the report says where it was looked for and how to build
    /// it. Another build: a warning with the command building both; the
    /// same build (or unknown builds of the same version): none.
    #[test]
    fn not_found_and_another_build_say_what_to_do() {
        let places = [PathBuf::from("/a/bin"), PathBuf::from("/b")];
        let text = STRUCTURE.not_found(&places);
        assert!(text.contains("    /a/bin\n    /b"), "{text}");
        assert!(
            text.contains(&STRUCTURE.build()) && text.contains(STRUCTURE.env),
            "{text}"
        );
        let program = Path::new("/x/ohl-structure");
        let warning = |v: &str| STRUCTURE.version_warning(program, v, THIS);
        assert_eq!(warning(VERSION), None);
        let w = warning("0.0.0 (build other)").unwrap();
        assert!(
            w.contains(&STRUCTURE.build_with("ohl-app")) && w.contains("0.0.0 (build other)"),
            "{w}"
        );
        assert!(warning("").is_some());
        let number = env!("CARGO_PKG_VERSION");
        assert_eq!(warning(&format!("{number} (build unknown)")), None);
        assert!(VERSION.starts_with(number) && VERSION.contains("(build "));
    }

    /// A program that answers `--version` with another build, then stops
    /// at once with an error: started anyway with a warning, and its error
    /// output shown in an error window (a box of fixed height) until
    /// closed. A program that is not there: a report too.
    #[cfg(unix)]
    #[test]
    fn a_program_that_fails_shows_its_error_output() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-design-fake-app-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("ohl-structure");
        std::fs::write(
            &program,
            "#!/bin/sh\n\
             if [ \"$1\" = \"--version\" ]; then echo 'ohl-structure 0.0.0 (build other)'; exit 0; fi\n\
             echo \"error: cannot read $1: unknown field pole\" >&2\n\
             exit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let file = dir.join("p.ohls");
        std::fs::write(&file, "id = \"p\"\n").unwrap();
        let mut apps = StructureApps {
            program: Some(program.clone()),
            ..StructureApps::default()
        };
        assert_eq!(
            STRUCTURE.version_of(&program).unwrap(),
            "0.0.0 (build other)"
        );
        apps.launch(&STRUCTURE, &file, "p", None, 0.0, None, None)
            .unwrap();
        // The warning at once (started anyway).
        assert_eq!(apps.reports.len(), 1);
        assert!(!apps.reports[0].error);
        assert!(
            apps.reports[0]
                .text
                .contains(&STRUCTURE.build_with("ohl-app"))
        );
        // It stops: the error window, with its error output.
        let until = Instant::now() + Duration::from_secs(20);
        while apps.reports.len() < 2 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
            apps.poll();
        }
        let r = apps.reports.last().unwrap().clone();
        assert!(r.error, "{r:?}");
        assert_eq!(r.title, "OHL-Structure did not start");
        assert!(r.text.contains("cannot read"), "{}", r.text);
        assert!(r.text.contains("unknown field pole"), "{}", r.text);
        assert!(!apps.active());
        // Shown, and closed.
        let mut harness = Harness::builder()
            .with_size(egui::vec2(900.0, 700.0))
            .build_ui_state(
                |ui, apps: &mut StructureApps| report_window(ui.ctx(), apps),
                apps,
            );
        harness.run();
        harness.get_by_label_contains("unknown field pole");
        assert_eq!(
            harness.query_all_by_label_contains("rebuild both").count(),
            2
        );
        assert_eq!(harness.query_all_by_label("Close").count(), 2);
        harness.query_all_by_label("Close").next().unwrap().click();
        harness.run();
        assert_eq!(harness.state().reports.len(), 1);
        // Not there: why, in a report.
        let mut apps = StructureApps {
            program: Some(dir.join("gone")),
            ..StructureApps::default()
        };
        assert!(
            apps.launch(&STRUCTURE, &file, "p", None, 0.0, None, None)
                .is_err()
        );
        assert!(
            apps.reports
                .iter()
                .any(|r| r.error && r.text.contains(&STRUCTURE.build()))
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
