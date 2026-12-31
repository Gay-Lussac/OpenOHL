// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin manager (File › Plugins › Plugin manager): the plugins installed
//! for the user and those of the folders added, each with what it
//! provides, why it cannot be used, and a tick to turn it off; install
//! from a folder, remove. File-format plugins give File › Import into the
//! line and File › Export their formats, next to the built-in ones; the
//! formats run on a worker thread (a plugin may take a while; its own
//! exit clauses, ADR-0003, stop it).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;
use ohl_plugins::{Consent, Found, Tier};

/// A plugin listed: where it was found and what can be done with it.
#[derive(Debug, Clone)]
pub struct Listed {
    /// The plugin directory and its manifest.
    pub found: Found,
    /// In the user's plugin directory (it can be removed).
    pub installed: bool,
    /// Another plugin of this name was found first (this one is not used).
    pub duplicate: bool,
}

impl Listed {
    /// Why it cannot be used, if it cannot.
    pub fn problem(&self) -> Option<String> {
        if self.duplicate {
            return Some(format!(
                "another plugin named {} is used (found first)",
                self.found.name()
            ));
        }
        self.found.problem()
    }

    /// A format plugin (WebAssembly, extension point `io` or `terrain`).
    pub fn is_io(&self) -> bool {
        self.found.manifest.as_ref().is_ok_and(|m| {
            m.plugin.tier == Tier::Wasm
                && m.plugin
                    .extension_points
                    .iter()
                    .any(|p| p == "io" || p == "terrain" || p == "project")
        })
    }
}

/// A format of the registry, as listed in the windows.
#[derive(Debug, Clone, PartialEq)]
pub struct FormatInfo {
    /// Id.
    pub id: String,
    /// File extension, without the dot.
    pub extension: String,
    /// One line.
    pub description: String,
    /// "built-in" or "plugin NAME".
    pub origin: String,
}

/// The formats available (built-in and from the plugins turned on).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Formats {
    /// Exporters.
    pub exporters: Vec<FormatInfo>,
    /// Importers.
    pub importers: Vec<FormatInfo>,
    /// Terrain surface readers.
    pub surfaces: Vec<FormatInfo>,
    /// Project readers.
    pub projects: Vec<FormatInfo>,
    /// Plugins whose formats could not be loaded, with why.
    pub errors: Vec<String>,
}

enum Job {
    /// Load the built-in formats and those of these plugin directories.
    Reload(Vec<PathBuf>),
    Export {
        format: String,
        model: Box<ohl_io::ExportModel>,
        options: ohl_io::Options,
        path: PathBuf,
        /// What went out without its wires, for the message
        /// ([`unsolved_sections_note`]).
        note: String,
    },
    Import {
        format: String,
        path: PathBuf,
        base: Box<ohl_line::Line>,
        options: ohl_io::Options,
    },
    StoreSurfaces(SurfaceImport),
    CreateProject(ProjectImport),
    ReadProject(ProjectRead),
}

/// Another program's file read as a project, to bring into the one open
/// ([`crate::import_into`]).
#[derive(Debug, Clone)]
pub struct ProjectRead {
    /// The file.
    pub path: PathBuf,
    /// Format id (`None`: from the file extension).
    pub format: Option<String>,
    /// Format options.
    pub options: ohl_io::Options,
    /// Library files the export lacks, added (kind from the extension).
    pub libraries: Vec<PathBuf>,
    /// Clip the sections in at their stringing condition.
    pub clip_in: bool,
}

/// Another program's file made a new project.
#[derive(Debug, Clone)]
pub struct ProjectImport {
    /// The file.
    pub path: PathBuf,
    /// Format id (`None`: from the file extension).
    pub format: Option<String>,
    /// Format options.
    pub options: ohl_io::Options,
    /// Library files the export lacks, added (kind from the extension).
    pub libraries: Vec<PathBuf>,
    /// The new project file (must not exist).
    pub into: PathBuf,
    /// The user (its admin).
    pub user: String,
    /// Clip the sections in at their stringing condition.
    pub clip_in: bool,
}

/// A terrain surface file to read and keep in a project.
#[derive(Debug, Clone)]
pub struct SurfaceImport {
    /// The file.
    pub path: PathBuf,
    /// Format id (`None`: from the file extension).
    pub format: Option<String>,
    /// Format options.
    pub options: ohl_io::Options,
    /// The project file.
    pub project: PathBuf,
    /// The user storing it.
    pub user: String,
    /// Name (`None`: the surface's own, else the file's).
    pub name: Option<String>,
    /// Its stage and progress, and Stop (the window shows them).
    pub progress: std::sync::Arc<ohl_terrain::Progress>,
}

/// The surfaces an import kept (their names, and what the import warns
/// about as "name: note"), or why none.
pub type SurfacesKept = Result<(Vec<String>, Vec<String>), String>;

enum Reply {
    Formats(Formats),
    Exported(Result<String, String>),
    Imported(Result<Box<ohl_line::Line>, String>),
    SurfacesStored(SurfacesKept),
    ProjectCreated(Result<(PathBuf, Vec<String>), String>),
    ProjectRead(Result<Box<ohl_io::projects::ImportedProject>, String>),
}

/// The thread holding the format registry (plugin instances stay on it).
struct Worker {
    jobs: Sender<Job>,
    replies: Receiver<Reply>,
}

impl Worker {
    fn start() -> Self {
        let (jobs, rx) = channel::<Job>();
        let (tx, replies) = channel();
        std::thread::Builder::new()
            .name("formats".into())
            .spawn(move || {
                let mut registry = ohl_io::Registry::with_builtin();
                let host = ohl_plugins::WasmHost::new();
                while let Ok(job) = rx.recv() {
                    let reply = match job {
                        Job::Reload(dirs) => {
                            registry = ohl_io::Registry::with_builtin();
                            let mut errors = Vec::new();
                            for dir in dirs {
                                let r = match &host {
                                    Ok(h) => registry.add_plugin(h, &dir).map(|_| ()),
                                    Err(e) => Err(e.to_string()),
                                };
                                if let Err(e) = r {
                                    errors.push(format!("{}: {e}", dir.display()));
                                }
                            }
                            Reply::Formats(formats_of(&registry, errors))
                        }
                        Job::Export {
                            format,
                            model,
                            options,
                            path,
                            note,
                        } => Reply::Exported(
                            export(&mut registry, &format, &model, &options, &path)
                                .map(|done| done + &note),
                        ),
                        Job::Import {
                            format,
                            path,
                            base,
                            options,
                        } => {
                            Reply::Imported(import(&mut registry, &format, &path, &base, &options))
                        }
                        Job::StoreSurfaces(job) => {
                            Reply::SurfacesStored(store_surfaces(&mut registry, &job))
                        }
                        Job::CreateProject(job) => {
                            Reply::ProjectCreated(create_project(&mut registry, &job))
                        }
                        Job::ReadProject(job) => Reply::ProjectRead(
                            ohl_io::projects::read_project(
                                &mut registry,
                                &job.path,
                                job.format.as_deref(),
                                &job.options,
                                &job.libraries,
                                job.clip_in,
                            )
                            .map(Box::new),
                        ),
                    };
                    if tx.send(reply).is_err() {
                        break;
                    }
                }
            })
            .expect("formats thread");
        Self { jobs, replies }
    }
}

/// Reads a surface file and keeps its surfaces in the project (names made
/// unique: " (2)"…); their names, and what the import warns about
/// ("name: note").
fn store_surfaces(r: &mut ohl_io::Registry, job: &SurfaceImport) -> SurfacesKept {
    let session = ohl_session::Session::open(&job.project).map_err(|e| e.to_string())?;
    let stored = ohl_io::surfaces::import_into_watched(
        r,
        &job.path,
        job.format.as_deref(),
        &job.options,
        &session,
        &job.user,
        job.name.as_deref(),
        ohl_io::surfaces::WhenTaken::Rename,
        &job.progress,
    )?;
    let notes = stored
        .iter()
        .flat_map(|s| s.notes.iter().map(move |n| format!("{}: {n}", s.name)))
        .collect();
    Ok((stored.into_iter().map(|s| s.name).collect(), notes))
}

/// Reads another program's file into a new project (line and library
/// files); its path and the reader's notes.
fn create_project(
    r: &mut ohl_io::Registry,
    job: &ProjectImport,
) -> Result<(PathBuf, Vec<String>), String> {
    let made = ohl_io::projects::create_project(
        r,
        &job.path,
        job.format.as_deref(),
        &job.options,
        &job.libraries,
        &job.into,
        &job.user,
        job.clip_in,
    )?;
    let mut notes = made.project.notes;
    notes.extend(
        made.project
            .line
            .system_warnings()
            .into_iter()
            .map(|w| format!("warning: {w}")),
    );
    Ok((made.path, notes))
}

fn formats_of(r: &ohl_io::Registry, errors: Vec<String>) -> Formats {
    Formats {
        exporters: r
            .exporters()
            .map(|e| FormatInfo {
                id: e.id().into(),
                extension: e.extension().into(),
                description: e.description().into(),
                origin: e.origin(),
            })
            .collect(),
        importers: r
            .importers()
            .map(|e| FormatInfo {
                id: e.id().into(),
                extension: e.extension().into(),
                description: e.description().into(),
                origin: e.origin(),
            })
            .collect(),
        projects: r
            .project_importers()
            .map(|e| FormatInfo {
                id: e.id().into(),
                extension: e.extension().into(),
                description: e.description().into(),
                origin: e.origin(),
            })
            .collect(),
        surfaces: r
            .surface_importers()
            .map(|e| FormatInfo {
                id: e.id().into(),
                extension: e.extension().into(),
                description: e.description().into(),
                origin: e.origin(),
            })
            .collect(),
        errors,
    }
}

fn export(
    r: &mut ohl_io::Registry,
    format: &str,
    model: &ohl_io::ExportModel,
    options: &ohl_io::Options,
    path: &Path,
) -> Result<String, String> {
    let e = r
        .exporter(format)
        .ok_or_else(|| format!("no exporter {format}"))?;
    let started = std::time::Instant::now();
    let bytes = e.export(model, options)?;
    std::fs::write(path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!(
        "exported {} ({format}, {} bytes, {:.1?})",
        path.display(),
        bytes.len(),
        started.elapsed()
    ))
}

fn import(
    r: &mut ohl_io::Registry,
    format: &str,
    path: &Path,
    base: &ohl_line::Line,
    options: &ohl_io::Options,
) -> Result<Box<ohl_line::Line>, String> {
    let i = r
        .importer(format)
        .ok_or_else(|| format!("no importer {format}"))?;
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut line = i
        .import(&data, Some(base), options)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    // The project's order kept, new objects at the end (decided
    // 2026-12-13).
    ohl_io::import_into::keep_order(base, &mut line);
    line.validate().map_err(|e| e.to_string())?;
    Ok(Box::new(line))
}

/// Import into the line or Export: the format, the file, its options.
#[derive(Debug, Clone, Default)]
pub struct FormatWindow {
    /// Export (else import).
    pub export: bool,
    /// Format id.
    pub format: String,
    /// Options, one `KEY=VALUE` per line.
    pub options: String,
    /// Running.
    pub busy: bool,
    /// The last error.
    pub error: Option<String>,
    /// The file an export goes to once every weather case is solved (it
    /// waits for them: [`Plugins::export_when_solved`]).
    pub waiting: Option<PathBuf>,
}

/// The weather cases of `model` not solved yet, by name.
fn unsolved_cases(model: &crate::model::Model) -> Vec<String> {
    model
        .cases
        .iter()
        .filter(|c| !c.ready)
        .map(|c| format!("\"{}\"", c.case.name))
        .collect()
}

/// Before the sections an export has no wires of.
const WITHOUT_WIRES: &str = "; without their wires (not solved): ";

/// The sections a solved weather case of `model` holds no wires for (they
/// did not solve in it), for the export's message: "" when every section
/// solved, else "; without their wires (not solved): weather case "…":
/// S1, S3; …" (decided 2026-12-09, the help review's fix round 6,
/// question 4; before, the message said only that the file was written).
pub(crate) fn unsolved_sections_note(model: &crate::model::Model) -> String {
    let cases: Vec<String> = model
        .cases
        .iter()
        .filter(|c| c.ready && !c.unsolved.is_empty())
        .map(|c| {
            let ids: Vec<&str> = c.unsolved.iter().map(|(id, _)| id.as_str()).collect();
            format!("weather case \"{}\": {}", c.case.name, ids.join(", "))
        })
        .collect();
    if cases.is_empty() {
        String::new()
    } else {
        format!("{WITHOUT_WIRES}{}", cases.join("; "))
    }
}

/// What File › Export › The line… writes, in words (under its options):
/// the line and every weather case, each solved first.
pub fn export_note(model: &crate::model::Model) -> String {
    let n = model.cases.len();
    let pending = model.cases.iter().filter(|c| !c.ready).count();
    let mut out = format!(
        "The line and all its {n} weather case(s), each with its wires: a case not solved yet \
         is solved first (the export waits for it)."
    );
    if pending > 0 {
        out.push_str(&format!(" {pending} of {n} not solved yet."));
    }
    out
}

/// The Plugin manager window's section of the manual (and of its Remove
/// the plugin? and Allow …? questions).
pub const MANAGER_HELP: (&str, &str) = ("user-guide/desktop-app", "the-plugin-manager-window");

/// The section of the manual of File › Import › Into the line… and
/// File › Export › The line….
pub const FORMAT_HELP: (&str, &str) = (
    "user-guide/import-export",
    "the-import-into-the-line-and-export-windows",
);

/// The plugin manager's state (remembered: the folders added, the plugins
/// turned off — in the settings file shared with OHL-Structure,
/// [`ohl_plugins::PluginSettings`], in the user's plugin directory).
#[derive(Default)]
pub struct Plugins {
    /// The user's plugin directory (installs go there); none: none listed.
    pub user_dir: Option<PathBuf>,
    /// The shared settings file (none without a user plugin directory:
    /// nothing is written).
    pub settings_path: Option<PathBuf>,
    /// Folders added, their plugins used in place.
    pub folders: Vec<PathBuf>,
    /// Plugins turned off, by name.
    pub disabled: BTreeSet<String>,
    /// What the user allowed, by plugin version (a Python plugin to run
    /// unsandboxed, a WebAssembly plugin more time or memory): in the
    /// shared settings, asked once per version.
    pub allowed: BTreeMap<String, Consent>,
    /// A plugin to allow, waiting for the user's answer: its key, name and
    /// what it asks.
    pub confirm_allow: Option<(String, String, Consent)>,
    /// What was found (see [`Plugins::refresh`]).
    pub listed: Vec<Listed>,
    /// The manager window is open.
    pub open: bool,
    /// The last thing done, error or not.
    pub status: Option<(String, bool)>,
    /// What an export wrote, for the status bar (taken by the app); true:
    /// some wires are not in it.
    pub exported: Option<(String, bool)>,
    /// A removal waiting for confirmation.
    pub confirm_remove: Option<PathBuf>,
    /// Presets… clicked: the plugin and its folder (taken by the app).
    pub edit_presets: Option<(String, PathBuf)>,
    /// The formats, once the worker loaded them.
    pub formats: Option<Formats>,
    /// The Import / Export window.
    pub window: Option<FormatWindow>,
    worker: Option<Worker>,
    /// The formats need loading again (plugins changed).
    stale: bool,
    /// A surface import running.
    pub storing: bool,
    /// The formats asked of the worker, not come yet.
    reloading: bool,
    /// The surfaces an import kept (taken by the surface manager).
    pub surfaces_stored: Option<SurfacesKept>,
    /// A project being created from another program's file.
    pub creating: bool,
    /// The project created (its file and the reader's notes), or why not.
    pub project_created: Option<Result<(PathBuf, Vec<String>), String>>,
    /// A file being read as a project to bring in.
    pub reading_project: bool,
    /// The project read, or why not (taken by the import window).
    pub project_read: Option<Result<Box<ohl_io::projects::ImportedProject>, String>>,
    /// Which of the plugins listed can be used, as looked last
    /// ([`Plugins::usable`]).
    usable: std::sync::Mutex<Option<Usable>>,
    /// 2026-12-08 (a server's plugin set): listings made ([`Plugins::refresh`]),
    /// what the plugins reported were worked out from last (the listing,
    /// what is turned off, what is allowed), and each plugin's content
    /// hash by directory with the times of its manifest and entry file.
    generation: u64,
    published: Option<(u64, BTreeSet<String>, BTreeMap<String, Consent>)>,
    hashes: BTreeMap<
        PathBuf,
        (
            Option<std::time::SystemTime>,
            Option<std::time::SystemTime>,
            String,
        ),
    >,
    /// The plugin set of the project joined, as its server sent it (the
    /// manager marks the plugins it requires).
    pub required: Vec<ohl_server::RequiredPlugin>,
}

/// 2026-12-08: this program's plugins as a server's plugin set compares
/// them — each plugin in use ([`Plugins::enabled`]: installed or of a
/// folder added, without a problem, not turned off, allowed) with its
/// version and content hash — published by the application
/// ([`Plugins::publish_haves`]); none before. Only those a server
/// requires leave the program ([`ohl_server::client::plugins_for`]).
static LOCAL_PLUGINS: std::sync::Mutex<Option<Vec<ohl_server::PluginHave>>> =
    std::sync::Mutex::new(None);

/// The Plugin manager's note on a plugin the project joined requires.
const REQUIRED_HOVER: &str = "The project joined requires this plugin at this version and \
    content hash (its server's plugin set): every user computes with the same plugins. Not \
    matching, or turned off, you are refused at the join or work read-only — install that \
    version, or ask an admin of the project.";

/// This program's plugins in use, as last published (none before).
pub fn local_plugins() -> Option<Vec<ohl_server::PluginHave>> {
    LOCAL_PLUGINS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Which of the plugins listed have no problem ([`Listed::problem`]: the
/// manifest, what the user allowed, the entry file on disk), and what
/// that was found from: the plugins listed (each folder, and whether it
/// is a duplicate) and what the user allowed. Looked again when either
/// differs, when the plugins are listed again, and after
/// [`USABLE_FOR`] — a plugin built while the program runs is picked up
/// then (plan of 2026-11-10: the entry files were looked for on
/// disk several times per plugin on every frame).
struct Usable {
    at: std::time::Instant,
    allowed: BTreeMap<String, Consent>,
    listed: Vec<(PathBuf, bool)>,
    ok: Vec<bool>,
}

/// How long the plugins' entry files are taken to be as found last.
const USABLE_FOR: std::time::Duration = std::time::Duration::from_secs(1);

#[cfg(test)]
thread_local! {
    /// How often this thread looked which plugins can be used.
    static USABLE_LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Saved {
    folders: Vec<PathBuf>,
    disabled: BTreeSet<String>,
}

impl Plugins {
    /// The user's plugin directory: `plugins` in the application's data
    /// directory.
    pub fn default_user_dir() -> Option<PathBuf> {
        eframe::storage_dir(ohl_plugins::STORAGE_ID).map(|d| ohl_plugins::user_dir(&d))
    }

    /// As remembered, listing `user_dir` and the folders added: the
    /// settings shared with OHL-Structure (`settings.toml` in `user_dir`);
    /// before that file exists, what this application kept itself (its
    /// storage, as earlier versions did).
    pub fn load(storage: Option<&dyn eframe::Storage>, user_dir: Option<PathBuf>) -> Self {
        let settings_path = user_dir.as_deref().map(ohl_plugins::PluginSettings::path);
        let mut status = None;
        let shared = match settings_path
            .as_deref()
            .map(ohl_plugins::PluginSettings::load)
        {
            Some(Ok(s)) => s,
            Some(Err(e)) => {
                status = Some((format!("plugin settings not read: {e}"), true));
                None
            }
            None => None,
        };
        let allowed = shared
            .as_ref()
            .map(|s| s.allowed.clone())
            .unwrap_or_default();
        ohl_plugins::set_consents(&allowed);
        let saved: Saved = match shared {
            Some(s) => Saved {
                folders: s.folders,
                disabled: s.disabled,
            },
            None => storage
                .and_then(|s| s.get_string("plugins"))
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default(),
        };
        let mut p = Self {
            user_dir,
            settings_path,
            folders: saved.folders,
            disabled: saved.disabled,
            allowed,
            status,
            ..Self::default()
        };
        p.refresh();
        p
    }

    /// Writes the shared settings file now (OHL-Structure reads it), when
    /// there is one.
    pub fn persist(&self) -> Result<(), String> {
        let Some(path) = &self.settings_path else {
            return Ok(());
        };
        ohl_plugins::PluginSettings {
            folders: self.folders.clone(),
            disabled: self.disabled.clone(),
            allowed: self.allowed.clone(),
        }
        .save(path)
    }

    /// Reads the shared settings file again (changed in OHL-Structure).
    pub fn reload_settings(&mut self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        match ohl_plugins::PluginSettings::load(path) {
            Ok(Some(s)) => {
                self.folders = s.folders;
                self.disabled = s.disabled;
                ohl_plugins::set_consents(&s.allowed);
                self.allowed = s.allowed;
            }
            Ok(None) => {}
            Err(e) => self.status = Some((format!("plugin settings not read: {e}"), true)),
        }
    }

    /// After a change of the folders or of what is turned off: written to
    /// the shared settings at once (an error goes to the status).
    fn changed_settings(&mut self) {
        if let Err(e) = self.persist() {
            self.status = Some((format!("plugin settings not written: {e}"), true));
        }
    }

    /// Remembers the folders added and the plugins turned off (in the
    /// shared settings file; without one, in this application's storage).
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        if self.settings_path.is_some() {
            if let Err(e) = self.persist() {
                log::warn!("plugin settings: {e}");
            }
            return;
        }
        let saved = Saved {
            folders: self.folders.clone(),
            disabled: self.disabled.clone(),
        };
        if let Ok(t) = serde_json::to_string(&saved) {
            storage.set_string("plugins", t);
        }
    }

    /// Lists the plugins again: the user's first, then each folder's; a
    /// name found again is a duplicate. The formats are loaded again.
    pub fn refresh(&mut self) {
        let mut listed: Vec<Listed> = Vec::new();
        let mut names = BTreeSet::new();
        let roots = self
            .user_dir
            .iter()
            .map(|d| (d.clone(), true))
            .chain(self.folders.iter().map(|d| (d.clone(), false)));
        for (root, installed) in roots {
            for found in ohl_plugins::discover(&root) {
                let duplicate = !names.insert(found.name());
                listed.push(Listed {
                    found,
                    installed,
                    duplicate,
                });
            }
        }
        self.listed = listed;
        self.stale = true;
        self.generation += 1;
        // Content hashes worked out again (a data file changed without
        // its manifest or entry would otherwise keep its old hash).
        self.hashes.clear();
        // Listed again (Reload, an install, a removal): looked at once.
        *self.usable_kept() = None;
    }

    fn usable_kept(&self) -> std::sync::MutexGuard<'_, Option<Usable>> {
        self.usable
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether plugin `l` has no problem ([`Listed::problem`]), as found
    /// when the plugins were last looked at ([`Usable`]); one that is not
    /// of those listed is looked at now.
    fn usable(&self, l: &Listed) -> bool {
        let Some(k) = self.listed.iter().position(|x| std::ptr::eq(x, l)) else {
            return l.problem().is_none();
        };
        let mut kept = self.usable_kept();
        let fresh = kept.as_ref().is_some_and(|u| {
            u.at.elapsed() < USABLE_FOR
                && u.allowed == self.allowed
                && u.listed.len() == self.listed.len()
                && u.listed
                    .iter()
                    .zip(&self.listed)
                    .all(|((dir, duplicate), l)| *dir == l.found.dir && *duplicate == l.duplicate)
        });
        if !fresh {
            #[cfg(test)]
            USABLE_LOOKED.with(|n| n.set(n.get() + 1));
            *kept = Some(Usable {
                at: std::time::Instant::now(),
                allowed: self.allowed.clone(),
                listed: self
                    .listed
                    .iter()
                    .map(|l| (l.found.dir.clone(), l.duplicate))
                    .collect(),
                ok: self.listed.iter().map(|l| l.problem().is_none()).collect(),
            });
        }
        kept.as_ref().is_some_and(|u| u.ok[k])
    }

    /// Whether the plugin is used (no problem, not turned off; a Python
    /// plugin only once the user allowed it to run unsandboxed).
    pub fn enabled(&self, l: &Listed) -> bool {
        self.usable(l)
            && !self.disabled.contains(&l.found.name())
            && self.to_allow(l).is_none_or(|c| !c.unsandboxed)
    }

    /// 2026-12-08: each plugin in use with its version and content hash
    /// (`ohl_plugins::content_hash`, worked out again only when its
    /// manifest or entry file changed); a plugin turned off or not allowed
    /// is not among them (a server requiring it counts it missing).
    pub fn haves(&mut self) -> Vec<ohl_server::PluginHave> {
        let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let used: Vec<(PathBuf, String, String, PathBuf)> = self
            .listed
            .iter()
            .filter(|l| !l.duplicate && self.enabled(l))
            .filter_map(|l| {
                let m = l.found.manifest.as_ref().ok()?;
                Some((
                    l.found.dir.clone(),
                    m.plugin.name.clone(),
                    m.plugin.version.clone(),
                    m.entry_path(),
                ))
            })
            .collect();
        let mut out = Vec::new();
        for (dir, name, version, entry) in used {
            let times = (mtime(&ohl_plugins::manifest_path(&dir)), mtime(&entry));
            let hash = match self.hashes.get(&dir) {
                Some((a, b, h)) if (*a, *b) == times => h.clone(),
                _ => match ohl_plugins::content_hash(&dir) {
                    Ok(h) => {
                        self.hashes
                            .insert(dir.clone(), (times.0, times.1, h.clone()));
                        h
                    }
                    Err(e) => {
                        log::warn!("plugin {name}: no content hash ({e})");
                        continue;
                    }
                },
            };
            out.push(ohl_server::PluginHave {
                name,
                version,
                hash,
            });
        }
        out.sort();
        out
    }

    /// Publishes [`Plugins::haves`] for the joins ([`local_plugins`]) when
    /// the plugins listed, turned off or allowed changed since; whether it
    /// did (the application then reports them again to the server of the
    /// project joined).
    pub fn publish_haves(&mut self) -> bool {
        let now = (self.generation, self.disabled.clone(), self.allowed.clone());
        if self.published.as_ref() == Some(&now) {
            return false;
        }
        let haves = self.haves();
        *LOCAL_PLUGINS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(haves);
        self.published = Some(now);
        true
    }

    /// What the user has still to allow the plugin, if anything
    /// (security review 2026-10-26: Python plugins are not sandboxed; a
    /// WebAssembly plugin asking more time or memory runs with the
    /// defaults until allowed).
    pub fn to_allow(&self, l: &Listed) -> Option<Consent> {
        let m = l.found.manifest.as_ref().ok()?;
        m.to_allow(self.allowed.get(&m.consent_key()))
    }

    /// The table columns the plugins in use add (`[[column]]` of their
    /// manifests).
    pub fn table_columns(&self) -> Vec<crate::tables::PluginColumn> {
        self.listed
            .iter()
            .filter(|l| self.enabled(l))
            .filter_map(|l| l.found.manifest.as_ref().ok())
            .flat_map(|m| {
                m.columns.iter().map(|c| crate::tables::PluginColumn {
                    table: c.table.clone(),
                    key: m.field_key(c),
                    title: if c.title.is_empty() {
                        c.name.clone()
                    } else {
                        c.title.clone()
                    },
                    help: c.help.clone(),
                    values: c.values.clone(),
                    default: c.default.clone(),
                    plugin: format!("{} {}", m.plugin.name, m.plugin.version),
                    in_use: true,
                })
            })
            .collect()
    }

    /// The plugins in use giving sheet templates: name, folder.
    pub fn sheet_template_dirs(&self) -> Vec<(String, PathBuf)> {
        self.listed
            .iter()
            .filter(|l| !l.duplicate && !self.disabled.contains(&l.found.name()))
            .filter(|l| {
                l.found.provides(ohl_plugins::SHEET_TEMPLATES)
                    || l.found
                        .manifest
                        .as_ref()
                        .is_ok_and(|m| !m.sheet_templates.is_empty())
            })
            .map(|l| (l.found.name(), l.found.dir.clone()))
            .collect()
    }

    /// The plugins in use suggesting wire colours (extension point
    /// `wire-colours`): name, folder.
    pub fn wire_colour_dirs(&self) -> Vec<(String, PathBuf)> {
        self.listed
            .iter()
            .filter(|l| {
                self.enabled(l)
                    && (l.found.provides(ohl_plugins::WIRE_COLOURS)
                        || l.found.provides(ohl_plugins::SYSTEM_STYLES))
            })
            .map(|l| (l.found.name(), l.found.dir.clone()))
            .collect()
    }

    /// The LiDAR class schemes the plugins in use ship
    /// (`[[class-scheme]]`): plugin, name, file.
    pub fn class_schemes(&self) -> Vec<(String, String, PathBuf)> {
        self.listed
            .iter()
            .filter(|l| self.enabled(l))
            .filter_map(|l| l.found.manifest.as_ref().ok())
            .flat_map(|m| {
                m.class_schemes.iter().map(move |t| {
                    let name = t
                        .file
                        .file_stem()
                        .map_or(String::new(), |s| s.to_string_lossy().into_owned());
                    (m.plugin.name.clone(), name, m.dir.join(&t.file))
                })
            })
            .collect()
    }

    /// The plugins in use giving field presets (extension point
    /// `field-presets`, 2026-11-02): name, folder.
    pub fn field_preset_dirs(&self) -> Vec<(String, PathBuf)> {
        self.listed
            .iter()
            .filter(|l| self.enabled(l) && l.found.provides(ohl_plugins::FIELD_PRESETS))
            .map(|l| (l.found.name(), l.found.dir.clone()))
            .collect()
    }

    /// The directories of the check plugins in use.
    pub fn check_dirs(&self) -> Vec<PathBuf> {
        self.listed
            .iter()
            .filter(|l| self.enabled(l) && l.found.provides(ohl_plugins::CHECK))
            .map(|l| l.found.dir.clone())
            .collect()
    }

    /// The Python plugins in use: name, entry script.
    pub fn python_scripts(&self) -> Vec<(String, PathBuf)> {
        self.listed
            .iter()
            .filter(|l| self.enabled(l))
            .filter_map(|l| {
                let m = l.found.manifest.as_ref().ok()?;
                (m.plugin.tier == Tier::Python).then(|| (m.plugin.name.clone(), m.entry_path()))
            })
            .collect()
    }

    /// Installs the plugin of folder `from` for the user (replacing it when
    /// `replace`).
    pub fn install(&mut self, from: &Path, replace: bool) -> Result<PathBuf, String> {
        let root = self
            .user_dir
            .clone()
            .ok_or("no plugin directory for this user")?;
        let to = ohl_plugins::install(from, &root, replace).map_err(|e| e.to_string())?;
        self.forget_consents(&to);
        self.refresh();
        Ok(to)
    }

    /// Removes an installed plugin (its directory in the user's plugin
    /// directory only).
    pub fn remove(&mut self, dir: &Path) -> Result<(), String> {
        let root = self.user_dir.as_ref().ok_or("no plugin directory")?;
        if dir.parent() != Some(root.as_path()) {
            return Err(format!("{} is not an installed plugin", dir.display()));
        }
        std::fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        self.forget_consents(dir);
        self.refresh();
        Ok(())
    }

    /// What the user allowed the plugin installed in `dir` (more time or
    /// memory) is forgotten: removed or installed again, it asks again.
    fn forget_consents(&mut self, dir: &Path) {
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        if ohl_plugins::forget_consents(&mut self.allowed, name) {
            ohl_plugins::set_consents(&self.allowed);
            self.changed_settings();
        }
    }

    /// Starts the worker (once) and loads the formats again when the
    /// plugins changed; takes the worker's replies. Returns an imported
    /// line, when one came.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Box<ohl_line::Line>> {
        // Started when first needed.
        if self.worker.is_none() && !self.open && self.window.is_none() {
            return None;
        }
        let dirs: Vec<PathBuf> = self
            .listed
            .iter()
            .filter(|l| l.is_io() && self.enabled(l))
            .map(|l| l.found.dir.clone())
            .collect();
        let worker = self.worker.get_or_insert_with(Worker::start);
        if self.stale {
            self.stale = false;
            let _ = worker.jobs.send(Job::Reload(dirs));
            self.formats = None;
            self.reloading = true;
        }
        let mut imported = None;
        while let Ok(reply) = worker.replies.try_recv() {
            match reply {
                Reply::Formats(f) => {
                    self.formats = Some(f);
                    self.reloading = false;
                }
                Reply::Exported(Ok(t)) => {
                    let without = t.contains(WITHOUT_WIRES);
                    self.exported = Some((t, without));
                    self.window = None;
                }
                Reply::Exported(Err(e)) => match &mut self.window {
                    Some(w) => {
                        w.busy = false;
                        w.error = Some(e);
                    }
                    // The window closed meanwhile.
                    None => self.exported = Some((format!("not exported: {e}"), true)),
                },
                Reply::ProjectCreated(r) => {
                    self.creating = false;
                    self.project_created = Some(r);
                }
                Reply::ProjectRead(r) => {
                    self.reading_project = false;
                    self.project_read = Some(r);
                }
                Reply::SurfacesStored(r) => {
                    self.storing = false;
                    self.surfaces_stored = Some(r);
                }
                Reply::Imported(r) => {
                    if let Some(w) = &mut self.window {
                        w.busy = false;
                        match r {
                            Ok(line) => {
                                imported = Some(line);
                                self.window = None;
                            }
                            Err(e) => w.error = Some(e),
                        }
                    }
                }
            }
        }
        let waiting = ((self.open || self.window.is_some()) && self.formats.is_none())
            || self.window.as_ref().is_some_and(|w| w.busy)
            || self.storing
            || self.creating
            || self.reading_project;
        if waiting {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        imported
    }

    /// The manager window.
    ///
    /// Its section of the manual: [`MANAGER_HELP`].
    pub fn manager_ui(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = true;
        let mut toggle: Option<String> = None;
        let mut remove: Option<PathBuf> = None;
        let mut drop_folder: Option<usize> = None;
        let mut edit_presets = None;
        let mut allow = None;
        crate::menu::window("Plugin manager")
            .open(&mut open)
            .default_width(900.0)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Plugin manager", MANAGER_HELP);
                ui.label(
                    egui::RichText::new(format!(
                        "Plugins add file formats (WebAssembly, sandboxed: no files, no network) \
                         and scripts (Python, run in File › Plugins › Python console: NOT sandboxed, \
                         they run with your rights and are asked for before they are used). \
                         Interface version \
                         {}.{}. Installed plugins are kept in {}.",
                        ohl_plugins::SDK_VERSION.0,
                        ohl_plugins::SDK_VERSION.1,
                        self.user_dir
                            .as_ref()
                            .map_or("(none)".into(), |d| d.display().to_string())
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    if ui
                        .button("Install from a folder…")
                        .on_hover_text(
                            "Copy a plugin (a folder with ohl-plugin.toml) into your plugins",
                        )
                        .clicked()
                        && let Some(dir) = rfd::FileDialog::new().pick_folder()
                    {
                        let replace = self.listed.iter().any(|l| {
                            l.installed
                                && ohl_plugins::Manifest::load(&dir)
                                    .is_ok_and(|m| m.plugin.name == l.found.name())
                        });
                        self.status = Some(match self.install(&dir, replace) {
                            Ok(to) => (format!("installed in {}", to.display()), false),
                            Err(e) => (format!("install: {e}"), true),
                        });
                    }
                    if ui
                        .button("Add a plugin folder…")
                        .on_hover_text(
                            "Use the plugins of a folder where they are (e.g. while writing one)",
                        )
                        .clicked()
                        && let Some(dir) = rfd::FileDialog::new().pick_folder()
                    {
                        if !self.folders.contains(&dir) {
                            self.folders.push(dir);
                        }
                        self.changed_settings();
                        self.refresh();
                    }
                    if ui
                        .button("Reload")
                        .on_hover_text(
                            "Look for plugins again (and read the plugin settings, shared with \
                             OHL-Structure, again)",
                        )
                        .clicked()
                    {
                        self.reload_settings();
                        self.refresh();
                    }
                });
                for (k, f) in self.folders.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("folder {}", f.display())).small());
                        if ui
                            .small_button("✖")
                            .on_hover_text("Stop using this folder")
                            .clicked()
                        {
                            drop_folder = Some(k);
                        }
                    });
                }
                ui.separator();
                // 2026-12-08: what the project joined requires and is not
                // here at all.
                let missing: Vec<String> = self
                    .required
                    .iter()
                    .filter(|r| !self.listed.iter().any(|l| l.found.name() == r.name))
                    .map(|r| r.label())
                    .collect();
                if !missing.is_empty() {
                    crate::menu::error_label(
                        ui,
                        format!(
                            "The project joined requires, not installed: {} (install that \
                             version: Install…)",
                            missing.join(", ")
                        ),
                    )
                    .on_hover_text(REQUIRED_HOVER);
                }
                if self.listed.is_empty() {
                    ui.label("No plugins.");
                }
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        egui::Grid::new("plugins")
                            .striped(true)
                            .spacing([10.0, 4.0])
                            .show(ui, |ui| {
                                for h in ["plugin", "version", "kind", "provides", "status", ""] {
                                    ui.strong(h);
                                }
                                ui.end_row();
                                for l in &self.listed {
                                    let name = l.found.name();
                                    let problem = l.problem();
                                    let mut on = self.enabled(l);
                                    if ui
                                        .add_enabled(
                                            problem.is_none(),
                                            egui::Checkbox::new(&mut on, &name),
                                        )
                                        .on_hover_text(format!(
                                            "Use this plugin ({})",
                                            l.found.dir.display()
                                        ))
                                        .changed()
                                    {
                                        toggle = Some(name.clone());
                                    }
                                    match &l.found.manifest {
                                        Ok(m) => {
                                            // 2026-12-08: required by the
                                            // project joined (its server's
                                            // plugin set), matching or not.
                                            match self.required.iter().find(|r| r.name == name) {
                                                Some(r) => {
                                                    let hash = self
                                                        .hashes
                                                        .get(&l.found.dir)
                                                        .map(|h| h.2.as_str());
                                                    let same = r.is_set()
                                                        && r.version == m.plugin.version
                                                        && hash == Some(r.hash.as_str());
                                                    let text = format!(
                                                        "{} — required: {}",
                                                        m.plugin.version,
                                                        if r.is_set() {
                                                            r.version.as_str()
                                                        } else {
                                                            "not set yet"
                                                        }
                                                    );
                                                    if same && on {
                                                        ui.label(text)
                                                    } else {
                                                        crate::menu::error_label(ui, text)
                                                    }
                                                    .on_hover_text(REQUIRED_HOVER);
                                                }
                                                None => {
                                                    ui.label(&m.plugin.version);
                                                }
                                            }
                                            ui.label(m.plugin.tier.to_string());
                                            let provides = if l.is_io() {
                                                self.formats_of(&name)
                                            } else if m.plugin.tier == Tier::Python {
                                                "a script".into()
                                            } else {
                                                m.plugin.extension_points.join(", ")
                                            };
                                            ui.label(provides).on_hover_text(&m.plugin.description);
                                        }
                                        Err(_) => {
                                            for _ in 0..3 {
                                                ui.label("");
                                            }
                                        }
                                    }
                                    let ask = self.to_allow(l);
                                    let python = l
                                        .found
                                        .manifest
                                        .as_ref()
                                        .is_ok_and(|m| m.plugin.tier == Tier::Python);
                                    match (&problem, &ask) {
                                        (Some(p), _) => crate::menu::error_label(ui, p),
                                        (None, Some(c)) => {
                                            ui.horizontal(|ui| {
                                                crate::menu::error_label(
                                                    ui,
                                                    if c.unsandboxed {
                                                        "not allowed yet (not sandboxed)"
                                                    } else {
                                                        "asks for more time or memory"
                                                    },
                                                )
                                                .on_hover_text(c.describe());
                                                if ui.small_button("Allow…").clicked() {
                                                    allow = Some((
                                                        l.found
                                                            .manifest
                                                            .as_ref()
                                                            .map(|m| m.consent_key())
                                                            .unwrap_or_default(),
                                                        name.clone(),
                                                        *c,
                                                    ));
                                                }
                                            })
                                            .response
                                        }
                                        (None, None) if !on => ui.label("off"),
                                        (None, None) if python => {
                                            ui.label("allowed, not sandboxed")
                                        }
                                        (None, None) if l.installed => ui.label("installed"),
                                        (None, None) => ui.label("in its folder"),
                                    };
                                    let presets = problem.is_none()
                                        && on
                                        && (l.found.provides(ohl_plugins::DESIGN_CODE)
                                            || l.found.provides(ohl_plugins::SHEET_TEMPLATES)
                                            || l.found
                                                .manifest
                                                .as_ref()
                                                .is_ok_and(|m| !m.sheet_templates.is_empty()));
                                    ui.horizontal(|ui| {
                                        // Its own help pages (2026-11-12).
                                        crate::plugin_help::manager_buttons(
                                            ui,
                                            &l.found.dir,
                                            &name,
                                        );
                                        if presets
                                            && ui
                                                .small_button("Presets…")
                                                .on_hover_text(
                                                    "Its rule presets, their weather cases and its \
                                                 sheet templates, value by value; values changed \
                                                 in this project, and a summary of the changes",
                                                )
                                                .clicked()
                                        {
                                            edit_presets =
                                                Some((name.clone(), l.found.dir.clone()));
                                        }
                                        if l.installed
                                            && ui
                                                .small_button("Remove")
                                                .on_hover_text("Delete this installed copy")
                                                .clicked()
                                        {
                                            remove = Some(l.found.dir.clone());
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    });
                if let Some(f) = &self.formats {
                    for e in &f.errors {
                        crate::menu::error_label(ui, e);
                    }
                }
                if let Some((t, error)) = &self.status {
                    if *error {
                        crate::menu::error_label(ui, t);
                    } else {
                        ui.label(t);
                    }
                }
            });
        self.open = open;
        if edit_presets.is_some() {
            self.edit_presets = edit_presets;
        }
        if let Some(name) = toggle {
            if !self.disabled.remove(&name) {
                self.disabled.insert(name);
            }
            self.changed_settings();
            self.stale = true;
        }
        if let Some(k) = drop_folder {
            self.folders.remove(k);
            self.changed_settings();
            self.refresh();
        }
        if let Some(dir) = remove {
            self.confirm_remove = Some(dir);
        }
        if allow.is_some() {
            self.confirm_allow = allow;
        }
        self.allow_ui(ctx);
        if let Some(dir) = self.confirm_remove.clone() {
            let mut answer = None;
            crate::menu::window("Remove the plugin?")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    crate::help::guide_button(ui, "Remove the plugin", MANAGER_HELP);
                    ui.label(format!("Delete {} and everything in it?", dir.display()));
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            answer = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            answer = Some(false);
                        }
                    });
                });
            if let Some(yes) = answer {
                self.confirm_remove = None;
                if yes {
                    self.status = Some(match self.remove(&dir) {
                        Ok(()) => (format!("removed {}", dir.display()), false),
                        Err(e) => (format!("remove: {e}"), true),
                    });
                }
            }
        }
    }

    /// Asks once whether to allow a plugin version what it asks (a
    /// Python plugin: to run unsandboxed; a WebAssembly plugin: more time
    /// or memory a call); the answer is kept in the shared settings.
    fn allow_ui(&mut self, ctx: &egui::Context) {
        let Some((key, name, asked)) = self.confirm_allow.clone() else {
            return;
        };
        let mut answer = None;
        crate::menu::window(format!("Allow {name}?"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Allow the plugin", MANAGER_HELP);
                ui.label(format!("{key} {}.", asked.describe()));
                if asked.unsandboxed {
                    ui.label(
                        "A Python plugin is not sandboxed: allow it only when you trust where \
                         it comes from. Asked again for \
                         another version, and after the plugin is removed or installed again.",
                    );
                } else {
                    ui.label(
                        "Until allowed it runs with the default limits. Asked again for \
                         another version, and after the plugin is removed or installed again.",
                    );
                }
                ui.horizontal(|ui| {
                    if ui.button("Allow").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(false);
                    }
                });
            });
        if let Some(yes) = answer {
            self.confirm_allow = None;
            if yes {
                self.allowed.insert(key, asked);
                ohl_plugins::set_consents(&self.allowed);
                self.changed_settings();
                self.stale = true;
            }
        }
    }

    /// The formats a plugin gives (once loaded).
    fn formats_of(&self, name: &str) -> String {
        let Some(f) = &self.formats else {
            return "formats (loading…)".into();
        };
        let origin = format!("plugin {name}");
        let list: Vec<String> = f
            .exporters
            .iter()
            .map(|e| (e, "export"))
            .chain(f.importers.iter().map(|i| (i, "import")))
            .filter(|(e, _)| e.origin == origin)
            .map(|(e, d)| format!("{d} {}", e.id))
            .collect();
        if list.is_empty() {
            "formats (none loaded)".into()
        } else {
            list.join(", ")
        }
    }

    /// Creates a project from another program's file (on the worker); the
    /// result comes in [`Plugins::project_created`].
    pub fn create_project(&mut self, job: ProjectImport) {
        let worker = self.worker.get_or_insert_with(Worker::start);
        if worker.jobs.send(Job::CreateProject(job)).is_ok() {
            self.creating = true;
            self.project_created = None;
        }
    }

    /// Reads another program's file as a project (on the worker); the
    /// result comes in [`Plugins::project_read`].
    pub fn read_project(&mut self, job: ProjectRead) {
        let worker = self.worker.get_or_insert_with(Worker::start);
        if worker.jobs.send(Job::ReadProject(job)).is_ok() {
            self.reading_project = true;
            self.project_read = None;
        }
    }

    /// The formats are wanted (a window lists them): the worker starts
    /// and loads them if it has not.
    pub fn want_formats(&mut self) {
        self.worker.get_or_insert_with(Worker::start);
        if self.formats.is_none() && !self.reloading {
            self.stale = true;
        }
    }

    /// Reads a surface file and keeps it in the project (on the worker);
    /// the result comes in [`Plugins::surfaces_stored`].
    pub fn store_surfaces(&mut self, job: SurfaceImport) {
        let worker = self.worker.get_or_insert_with(Worker::start);
        if worker.jobs.send(Job::StoreSurfaces(job)).is_ok() {
            self.storing = true;
            self.surfaces_stored = None;
        }
    }

    /// Opens File › Import into the line (`export` false) or File ›
    /// Export.
    pub fn open_window(&mut self, export: bool) {
        self.window = Some(FormatWindow {
            export,
            ..Default::default()
        });
    }

    /// The Import / Export window; the job goes to the worker.
    pub fn format_ui(
        &mut self,
        ctx: &egui::Context,
        model: &mut crate::model::Model,
        editable: Result<(), String>,
    ) {
        let Some(mut w) = self.window.take() else {
            return;
        };
        let mut open = true;
        let mut start: Option<PathBuf> = None;
        let title = if w.export {
            "Export"
        } else {
            "Import into the line"
        };
        let list: Vec<FormatInfo> = match &self.formats {
            Some(f) if w.export => f.exporters.clone(),
            Some(f) => f.importers.clone(),
            None => Vec::new(),
        };
        if !list.iter().any(|f| f.id == w.format)
            && let Some(f) = list.first()
        {
            w.format = f.id.clone();
        }
        crate::menu::window(title)
            .open(&mut open)
            .collapsible(false)
            .default_width(520.0)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, title, FORMAT_HELP);
                if self.formats.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("loading the formats…");
                    });
                    return;
                }
                let chosen = list.iter().find(|f| f.id == w.format);
                egui::ComboBox::from_label("format")
                    .selected_text(
                        chosen.map_or(String::new(), |f| format!("{} (.{})", f.id, f.extension)),
                    )
                    .width(320.0)
                    .show_ui(ui, |ui| {
                        for f in &list {
                            ui.selectable_value(
                                &mut w.format,
                                f.id.clone(),
                                format!("{} (.{}) — {}", f.id, f.extension, f.origin),
                            )
                            .on_hover_text(&f.description);
                        }
                    });
                if let Some(f) = chosen {
                    ui.label(egui::RichText::new(&f.description).small().weak());
                }
                ui.label("Options (one KEY=VALUE per line)");
                ui.add(
                    egui::TextEdit::multiline(&mut w.options)
                        .desired_rows(2)
                        .desired_width(480.0),
                );
                if w.export {
                    ui.label(egui::RichText::new(export_note(model)).small().weak());
                } else {
                    ui.label(
                        egui::RichText::new(
                            "The file is read into the line you work on: one command, undoable.",
                        )
                        .small()
                        .weak(),
                    );
                    if let Err(why) = &editable {
                        crate::menu::error_label(ui, format!("read-only: {why}"));
                    }
                }
                if let Some(e) = &w.error {
                    crate::menu::error_label(ui, e);
                }
                if w.waiting.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!(
                            "solving weather case(s) {} first: the export starts then",
                            unsolved_cases(model).join(", ")
                        ));
                    });
                } else if w.busy {
                    ui.spinner();
                } else if let Some(f) = chosen {
                    let can = w.export || editable.is_ok();
                    let label = if w.export {
                        "Export to…"
                    } else {
                        "Choose the file…"
                    };
                    if ui.add_enabled(can, egui::Button::new(label)).clicked() {
                        let dialog = rfd::FileDialog::new()
                            .add_filter(&f.id, std::slice::from_ref(&f.extension));
                        start = if w.export {
                            dialog
                                .set_file_name(format!("{}.{}", model.line.name, f.extension))
                                .save_file()
                        } else {
                            dialog.pick_file()
                        };
                    }
                }
            });
        if let Some(path) = start {
            if w.export {
                w.waiting = Some(path);
            } else {
                self.run(&mut w, model, path);
            }
        }
        if w.waiting.is_some() {
            self.export_when_solved(&mut w, model, ctx);
        }
        if open {
            self.window = Some(w);
        }
    }

    /// An export waiting for its weather cases (`w.waiting`): the cases
    /// not solved yet are solved in the background (as the drawings with
    /// every case wait for them), and the export is sent once every case
    /// is — never a case written without its wires (help review
    /// 2026-12-06, D7-1; before, a case not shown since an edit went out
    /// empty). Called each frame while it waits.
    pub fn export_when_solved(
        &mut self,
        w: &mut FormatWindow,
        model: &mut crate::model::Model,
        ctx: &egui::Context,
    ) {
        if unsolved_cases(model).is_empty() {
            if let Some(path) = w.waiting.take() {
                self.run(w, model, path);
            }
        } else {
            w.error = None;
            model.want_later(0..model.cases.len(), ctx);
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// Sends the window's job for `path` to the worker.
    pub fn run(&mut self, w: &mut FormatWindow, model: &crate::model::Model, path: PathBuf) {
        let options = match ohl_io::parse_options(&w.options) {
            Ok(o) => o,
            Err(e) => {
                w.error = Some(e);
                return;
            }
        };
        let Some(worker) = &self.worker else {
            return;
        };
        let job = if w.export {
            // Every case solved (the window waits for them first): none
            // goes out without its wires.
            let unsolved = unsolved_cases(model);
            if !unsolved.is_empty() {
                w.error = Some(format!(
                    "weather case(s) {} not solved yet: export again once they are",
                    unsolved.join(", ")
                ));
                return;
            }
            let cases: Vec<_> = model
                .cases
                .iter()
                .map(|c| {
                    (
                        c.case.name.clone(),
                        c.case.summary(),
                        c.shapes.clone(),
                        c.jumpers.clone(),
                    )
                })
                .collect();
            Job::Export {
                format: w.format.clone(),
                model: Box::new(ohl_io::ExportModel::new(&model.line, &cases)),
                options,
                path,
                note: unsolved_sections_note(model),
            }
        } else {
            Job::Import {
                format: w.format.clone(),
                path,
                base: Box::new(ohl_line::Line::clone(&model.line)),
                options,
            }
        };
        w.error = None;
        w.busy = worker.jobs.send(job).is_ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which plugins can be used is looked up on disk once, not on every
    /// question (2026-11-10): again when the plugins are listed again,
    /// when what the user allowed changes, and after a second — an entry
    /// file gone or built meanwhile is seen then. What the user turned
    /// off counts at once.
    #[test]
    fn the_plugins_in_use_are_looked_up_once() {
        let root = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-app-usable-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("hello-python");
        std::fs::create_dir_all(&dir).unwrap();
        let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/examples/hello-python");
        for f in ["ohl-plugin.toml", "hello.py"] {
            std::fs::copy(from.join(f), dir.join(f)).unwrap();
        }
        let mut p = Plugins {
            folders: vec![root.clone()],
            ..Default::default()
        };
        p.refresh();
        let looked = || USABLE_LOOKED.with(std::cell::Cell::get);
        // A second and more gone by since the plugins were looked at.
        let age = |p: &Plugins| {
            let mut kept = p.usable_kept();
            let u = kept.as_mut().unwrap();
            u.at = u.at.checked_sub(USABLE_FOR * 2).unwrap();
        };
        // The answer without anything kept.
        let direct = |p: &Plugins| {
            p.listed
                .iter()
                .filter(|l| {
                    l.problem().is_none()
                        && !p.disabled.contains(&l.found.name())
                        && p.to_allow(l).is_none_or(|c| !c.unsandboxed)
                })
                .count()
        };
        let before = looked();
        // Not sandboxed: not used until allowed.
        for _ in 0..4 {
            assert!(p.python_scripts().is_empty());
        }
        assert_eq!(looked(), before + 1);
        let l = &p.listed[0];
        let (key, asked) = (
            l.found.manifest.as_ref().unwrap().consent_key(),
            p.to_allow(l).unwrap(),
        );
        // Allowed: looked again, at once.
        p.allowed.insert(key, asked);
        for _ in 0..4 {
            assert_eq!(p.python_scripts().len(), 1);
            assert_eq!(p.table_columns().len(), 0);
            assert!(p.check_dirs().is_empty());
        }
        assert_eq!((looked(), direct(&p)), (before + 2, 1));
        // Turned off and on: at once, nothing looked up.
        p.disabled.insert("hello-python".into());
        assert!(p.python_scripts().is_empty());
        p.disabled.clear();
        assert_eq!(p.python_scripts().len(), 1);
        assert_eq!(looked(), before + 2);
        // Its entry file gone: seen after the second, not before.
        std::fs::remove_file(dir.join("hello.py")).unwrap();
        assert_eq!(p.python_scripts().len(), 1);
        assert_eq!(looked(), before + 2);
        age(&p);
        assert!(p.python_scripts().is_empty());
        assert_eq!((looked(), direct(&p)), (before + 3, 0));
        // Built again: after the second, or at once when listed again.
        std::fs::copy(from.join("hello.py"), dir.join("hello.py")).unwrap();
        assert!(p.python_scripts().is_empty());
        p.refresh();
        assert_eq!(p.python_scripts().len(), 1);
        assert_eq!((looked(), direct(&p)), (before + 4, 1));
        std::fs::remove_file(dir.join("hello.py")).unwrap();
        age(&p);
        assert!(p.python_scripts().is_empty());
        std::fs::copy(from.join("hello.py"), dir.join("hello.py")).unwrap();
        age(&p);
        assert_eq!(p.python_scripts().len(), 1);
        assert_eq!(looked(), before + 6);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// 2026-12-08: the plugins reported to a server are those in use —
    /// one turned off or not allowed is left out (the server counts it
    /// missing) — each with its version and content hash.
    #[test]
    fn the_plugins_reported_are_those_in_use() {
        let root = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-app-haves-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("hello-python");
        std::fs::create_dir_all(&dir).unwrap();
        let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/examples/hello-python");
        for f in ["ohl-plugin.toml", "hello.py"] {
            std::fs::copy(from.join(f), dir.join(f)).unwrap();
        }
        let mut p = Plugins {
            folders: vec![root.clone()],
            ..Default::default()
        };
        p.refresh();
        // Not sandboxed and not allowed yet: not in use, not reported.
        assert!(p.haves().is_empty());
        let l = &p.listed[0];
        let (key, asked) = (
            l.found.manifest.as_ref().unwrap().consent_key(),
            p.to_allow(l).unwrap(),
        );
        p.allowed.insert(key, asked);
        let h = p.haves();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].name, "hello-python");
        assert_eq!(h[0].hash, ohl_plugins::content_hash(&dir).unwrap());
        assert_eq!(h[0].hash.len(), 64);
        // Turned off: not reported.
        p.disabled.insert("hello-python".into());
        assert!(p.haves().is_empty());
        p.disabled.clear();
        // Changed: another hash once listed again.
        std::fs::write(dir.join("hello.py"), "# changed\n").unwrap();
        p.refresh();
        assert_ne!(p.haves()[0].hash, h[0].hash);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The plugin folders and the plugins turned off come from the
    /// settings file shared with OHL-Structure (`settings.toml` in the
    /// user's plugin directory); a change is written back to it at once;
    /// without a user directory nothing is written.
    #[test]
    fn plugin_settings_are_shared() {
        let user = crate::tests::place("shared");
        let _ = std::fs::remove_dir_all(&user);
        let path = ohl_plugins::PluginSettings::path(&user);
        ohl_plugins::PluginSettings {
            folders: vec![PathBuf::from("/elsewhere/plugins")],
            disabled: ["geojson".to_owned()].into(),
            ..Default::default()
        }
        .save(&path)
        .unwrap();
        let mut p = Plugins::load(None, Some(user.clone()));
        assert_eq!(p.settings_path.as_deref(), Some(path.as_path()));
        assert_eq!(p.folders, vec![PathBuf::from("/elsewhere/plugins")]);
        assert!(p.disabled.contains("geojson"));
        // Turned on again here: the file says so (OHL-Structure reads it).
        p.disabled.clear();
        p.changed_settings();
        let read = ohl_plugins::PluginSettings::load(&path).unwrap().unwrap();
        assert!(read.disabled.is_empty());
        // Changed elsewhere: Reload reads it.
        ohl_plugins::PluginSettings {
            folders: Vec::new(),
            disabled: ["en50341".to_owned()].into(),
            ..Default::default()
        }
        .save(&path)
        .unwrap();
        p.reload_settings();
        assert!(p.folders.is_empty() && p.disabled.contains("en50341"));
        // No user directory: nothing shared.
        let none = Plugins::load(None, None);
        assert!(none.settings_path.is_none() && none.persist().is_ok());
        std::fs::remove_dir_all(&user).unwrap();
    }
}
