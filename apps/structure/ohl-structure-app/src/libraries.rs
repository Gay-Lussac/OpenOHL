// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The libraries of a structure (File › Import and Export, the Libraries panel):
//! section libraries (`.ohlsec`), insulator assemblies (`.ohli`), poles
//! (`.ohlp`), structure models (`.ohlfe`), load-case recipes (`.ohlslc`),
//! pylon templates (`.ohlpt`) and bolt libraries (`.ohlb`, `Bolts/` beside
//! the structure, 2026-11-02) — where the window reads them, what the
//! structure names that none has, **Import** (a file or a folder copied
//! into the folder the window reads, after each file is read and checked)
//! and **Export** (the libraries the structure uses, or every one, written
//! to a folder in the line application's layout: `structures/`,
//! `sections/`, `insulators/`, `structure-templates/`).
//!
//! The folders follow the structure's: `Sections/` and `Insulators/`
//! beside the structure file, or those given (`--sections`,
//! `--insulators`; started from a project by the line application, the
//! project's working copy, which the line application stores back into
//! the project when files appear there); poles, structure models and
//! recipes beside the structure file (as the line application keeps
//! them, next to the structure types that name them); structure templates
//! in `StructureTemplates/` beside it (`PylonTemplates/`, its name before
//! 2026-10-21, still read).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_sections::{SECTION_FILE_EXTENSION, SectionLibrary};
use ohl_structure_edit::Brought;
use ohl_structure_loads::{STRUCTURE_LOAD_CASE_FILE_EXTENSION, StructureLoadCases};
use ohl_structures::insulators::INSULATOR_FILE_EXTENSION;
use ohl_structures::templates::{PylonTemplate, TEMPLATE_FILE_EXTENSION};
use ohl_structures::{InsulatorAssembly, LibraryItem, PoleRef, StructureType};
use ohl_ui::name_taken::{Answer, Outcome, Waiting};

use crate::app::{StructureApp, error_label};

/// A kind of library a structure uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LibKind {
    /// Section libraries: the members' and the pole's sections.
    Sections,
    /// Insulator assemblies: the strings' insulators.
    Insulators,
    /// Poles (`pole = "id"`).
    Poles,
    /// Structure models (`model = "….ohlfe"`).
    Models,
    /// Load-case recipes on their own.
    Recipes,
    /// Structure templates (a new structure built from one).
    Templates,
    /// Bolt libraries: the bolts the connections name (2026-11-02).
    Bolts,
    /// Kept details: copies kept to be used again (2026-12-21).
    Details,
}

impl LibKind {
    /// Every kind, in the order of the menus.
    pub const ALL: [LibKind; 8] = [
        LibKind::Sections,
        LibKind::Bolts,
        LibKind::Insulators,
        LibKind::Poles,
        LibKind::Models,
        LibKind::Recipes,
        LibKind::Templates,
        LibKind::Details,
    ];

    /// Its name in the menus and the panel.
    pub fn title(self) -> &'static str {
        match self {
            LibKind::Sections => "Cross-section libraries",
            LibKind::Insulators => "Insulator assemblies",
            LibKind::Poles => "Poles",
            LibKind::Models => "Structure models",
            LibKind::Recipes => "Load-case recipes",
            LibKind::Templates => "Structure templates",
            LibKind::Bolts => "Bolt libraries",
            LibKind::Details => "Kept details",
        }
    }

    /// Its files' extension.
    pub fn extension(self) -> &'static str {
        match self {
            LibKind::Sections => SECTION_FILE_EXTENSION,
            LibKind::Insulators => INSULATOR_FILE_EXTENSION,
            LibKind::Poles => "ohlp",
            LibKind::Models => "ohlfe",
            LibKind::Recipes => STRUCTURE_LOAD_CASE_FILE_EXTENSION,
            LibKind::Templates => TEMPLATE_FILE_EXTENSION,
            LibKind::Bolts => ohl_structures::bolts::BOLT_FILE_EXTENSION,
            LibKind::Details => ohl_structure_edit::kept::KEPT_EXTENSION,
        }
    }

    /// Its folder in an export (the line application's File › Export ›
    /// Libraries layout: poles, models and recipes beside the structures).
    pub fn export_folder(self) -> &'static str {
        match self {
            LibKind::Sections => "sections",
            LibKind::Insulators => "insulators",
            LibKind::Poles | LibKind::Models | LibKind::Recipes => "structures",
            LibKind::Templates => ohl_structures::templates::SHIPPED_FOLDERS[0],
            LibKind::Bolts => "bolts",
            LibKind::Details => "details",
        }
    }
}

/// Where the window reads each library and imports into.
#[derive(Debug, Clone, PartialEq)]
pub struct Folders {
    /// The structure file's folder.
    pub structure: PathBuf,
    /// The section library: a folder (or a file, `--sections FILE`).
    pub sections: PathBuf,
    /// The folders insulator assemblies are read from.
    pub insulators: Vec<PathBuf>,
    /// The folder insulator assemblies are imported into.
    pub insulators_into: PathBuf,
}

impl Folders {
    /// For the structure file `path`, the section library and insulator
    /// folder given (none: the defaults beside the file).
    pub fn new(path: &Path, sections: Option<&Path>, insulators: Option<&Path>) -> Self {
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let (insulators, insulators_into) = match insulators {
            Some(d) => (vec![d.to_path_buf()], d.to_path_buf()),
            None => (
                vec![dir.clone(), dir.join("Insulators")],
                dir.join("Insulators"),
            ),
        };
        Self {
            sections: sections.map_or_else(|| dir.join("Sections"), Path::to_path_buf),
            structure: dir,
            insulators,
            insulators_into,
        }
    }

    /// The folders `kind` is read from.
    pub fn read(&self, kind: LibKind) -> Vec<PathBuf> {
        match kind {
            LibKind::Sections => vec![self.sections.clone()],
            LibKind::Insulators => self.insulators.clone(),
            LibKind::Poles | LibKind::Models | LibKind::Recipes => vec![self.structure.clone()],
            LibKind::Bolts => vec![self.structure.join("Bolts")],
            LibKind::Details => vec![self.structure.join(ohl_structure_edit::kept::KEPT_FOLDER)],
            LibKind::Templates => ohl_structures::templates::BESIDE_FOLDERS
                .iter()
                .map(|f| self.structure.join(f))
                .collect(),
        }
    }

    /// The folder `kind` is imported into, or why there is none.
    pub fn import_into(&self, kind: LibKind) -> Result<PathBuf, String> {
        match kind {
            LibKind::Sections if self.sections.is_file() => Err(format!(
                "the cross-section library given is a file ({}): start with --sections FOLDER to \
                 import into a folder",
                self.sections.display()
            )),
            LibKind::Insulators => Ok(self.insulators_into.clone()),
            _ => Ok(self.read(kind).remove(0)),
        }
    }
}

/// The library files and ids a structure names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct References {
    /// Section ids of members, extension members and the pole that the
    /// file's own `[[section]]` tables do not define.
    pub sections: BTreeSet<String>,
    /// Insulator assembly ids of strings and attachments.
    pub insulators: BTreeSet<String>,
    /// The pole file named (`pole = "…"`).
    pub pole: Option<String>,
    /// The structure model named (`model = "….ohlfe"`).
    pub model: Option<String>,
    /// The pylon template it was built from (`[template] id`).
    pub template: Option<String>,
    /// The bolts its connections name (`bolts = { bolt = "…" }`).
    pub bolts: BTreeSet<String>,
}

/// What `t` names from the libraries.
pub fn references(t: &StructureType) -> References {
    let own: BTreeSet<&str> = t
        .sections
        .iter()
        .filter_map(|s| s.get("id").and_then(|v| v.as_str()))
        .collect();
    let mut r = References::default();
    let members = t
        .members
        .iter()
        .chain(t.extensions.iter().flat_map(|e| e.members.iter()));
    for s in members.filter_map(|m| m.section.as_deref()) {
        if !own.contains(s) {
            r.sections.insert(s.to_owned());
        }
    }
    match &t.pole {
        Some(PoleRef::File(name)) => r.pole = Some(name.clone()),
        Some(PoleRef::Inline(p)) => {
            if let Some(s) = p.section.as_deref().filter(|s| !own.contains(s)) {
                r.sections.insert(s.to_owned());
            }
        }
        None => {}
    }
    let strings = t.strings.iter().filter_map(|s| s.insulator.clone());
    let attachments = t.attachments.iter().filter_map(|a| a.insulator.clone());
    r.insulators = strings.chain(attachments).collect();
    r.bolts = t
        .connections
        .iter()
        .filter_map(|c| c.bolts.as_ref().and_then(|b| b.bolt.clone()))
        .collect();
    r.model = t.model.clone();
    r.template = t
        .template
        .as_ref()
        .and_then(|tp| tp.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    r
}

/// A library file found.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Its kind.
    pub kind: LibKind,
    /// The file.
    pub path: PathBuf,
    /// The ids it holds (a section library: its sections; others: its
    /// own id or name).
    pub ids: Vec<String>,
    /// Why it does not read.
    pub error: Option<String>,
}

/// The libraries found and what is missing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    /// Every library file found, by kind.
    pub entries: Vec<Entry>,
    /// What the structure names.
    pub references: References,
    /// What it names that no library has, in words.
    pub missing: Vec<String>,
}

impl Listing {
    /// The files of `kind`.
    pub fn of(&self, kind: LibKind) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| e.kind == kind)
    }

    /// Whether a file of `kind` that reads has `id`.
    pub fn has(&self, kind: LibKind, id: &str) -> bool {
        self.of(kind)
            .any(|e| e.error.is_none() && e.ids.iter().any(|i| i == id))
    }
}

/// Reads library file `path` of `kind` (`text`: its content; `sections`:
/// the section library a structure model is read with): its ids, or why it
/// does not read.
pub fn check_file(
    kind: LibKind,
    path: &Path,
    text: &str,
    sections: &SectionLibrary,
) -> Result<Vec<String>, String> {
    match kind {
        LibKind::Sections => SectionLibrary::parse(text)
            .map(|l| l.sections.into_iter().map(|s| s.id).collect())
            .map_err(|e| format!("{}: {e}", path.display())),
        LibKind::Insulators => InsulatorAssembly::parse(path, text)
            .map(|a| vec![a.id])
            .map_err(|e| e.to_string()),
        LibKind::Poles => ohl_structure_link::pole_file_id(text)
            .map(|id| vec![id])
            .map_err(|e| format!("{}: {e}", path.display())),
        LibKind::Models => ohl_structure_link::model_file_name(text, sections)
            .map(|n| vec![n])
            .map_err(|e| format!("{}: {e}", path.display())),
        LibKind::Recipes => StructureLoadCases::parse(text)
            .map(|s| s.cases.into_iter().map(|c| c.name).collect())
            .map_err(|e| format!("{}: {e}", path.display())),
        LibKind::Bolts => ohl_structures::bolts::BoltLibrary::parse(text)
            .map(|l| l.bolts.into_iter().map(|b| b.id).collect())
            .map_err(|e| format!("{}: {e}", path.display())),
        LibKind::Templates => PylonTemplate::parse(path, text)
            .map(|t| vec![t.id])
            .map_err(|e| e.to_string()),
        LibKind::Details => ohl_structure_edit::kept::Kept::read(text)
            .map(|k| vec![k.name])
            .map_err(|e| format!("{}: {e}", path.display())),
    }
}

/// What a library file `text` that reads holds of which a folder takes one
/// only, in words, beside the ids of its entries: of a cross-section
/// library its materials and its wind factors (the reader refuses the whole
/// folder where two files have one).
fn only_once(kind: LibKind, text: &str) -> Vec<String> {
    let Some(lib) = (kind == LibKind::Sections)
        .then(|| SectionLibrary::parse(text).ok())
        .flatten()
    else {
        return Vec::new();
    };
    let materials = lib.materials.iter().map(|m| format!("material {}", m.id));
    let wind = lib.wind.is_some().then(|| "a table [wind]".to_owned());
    materials.chain(wind).collect()
}

/// The files of `kind` at `at` (a file, or the files of a folder).
fn files_of(at: &Path, kind: LibKind) -> Vec<PathBuf> {
    if at.is_file() {
        return vec![at.to_path_buf()];
    }
    ohl_core::files::files_with_extension(at, kind.extension())
}

/// The libraries in `folders` (each file read and checked) and what the
/// structure `t` names that none has.
pub fn scan(folders: &Folders, t: Option<&StructureType>) -> Listing {
    let mut entries = Vec::new();
    let sections = ohl_structure_link::section_library(&folders.sections).unwrap_or_default();
    for kind in LibKind::ALL {
        for dir in folders.read(kind) {
            for path in files_of(&dir, kind) {
                let (ids, error) = match std::fs::read_to_string(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))
                    .and_then(|text| check_file(kind, &path, &text, &sections))
                {
                    Ok(ids) => (ids, None),
                    Err(e) => (Vec::new(), Some(e)),
                };
                entries.push(Entry {
                    kind,
                    path,
                    ids,
                    error,
                });
            }
        }
    }
    let mut listing = Listing {
        entries,
        ..Listing::default()
    };
    if let Some(t) = t {
        let r = references(t);
        let missing_sections: Vec<&String> = r
            .sections
            .iter()
            .filter(|s| !listing.has(LibKind::Sections, s))
            .collect();
        if !missing_sections.is_empty() {
            listing.missing.push(format!(
                "cross-section(s) in no library: {} (looked in {})",
                join(&missing_sections),
                folders.sections.display()
            ));
        }
        let missing_insulators: Vec<&String> = r
            .insulators
            .iter()
            .filter(|s| !listing.has(LibKind::Insulators, s))
            .collect();
        if !missing_insulators.is_empty() {
            listing.missing.push(format!(
                "insulator assembly(ies) in no library: {}",
                join(&missing_insulators)
            ));
        }
        let missing_bolts: Vec<&String> = r
            .bolts
            .iter()
            .filter(|b| !listing.has(LibKind::Bolts, b))
            .collect();
        if !missing_bolts.is_empty() {
            listing.missing.push(format!(
                "bolt(s) in no bolt library: {} (looked in {})",
                join(&missing_bolts),
                folders.structure.join("Bolts").display()
            ));
        }
        if let Some(name) = &r.pole {
            let found =
                crate::pole_panel::pole_file(&folders.structure, name).is_some_and(|p| p.is_file());
            if !found {
                listing.missing.push(format!(
                    "pole \"{name}\": no .ohlp file of that name or id beside the structure"
                ));
            }
        }
        if let Some(m) = &r.model
            && !ohl_structures::file_beside(&folders.structure, m).is_ok_and(|p| p.is_file())
        {
            listing.missing.push(format!(
                "structure model \"{m}\": not beside the structure file"
            ));
        }
        listing.references = r;
    }
    listing
}

/// "a, b, c" (at most 12, then "… (n more)").
fn join(ids: &[&String]) -> String {
    let mut s: Vec<String> = ids.iter().take(12).map(|i| (*i).clone()).collect();
    if ids.len() > 12 {
        s.push(format!("… ({} more)", ids.len() - 12));
    }
    s.join(", ")
}

/// The section of the manual on names taken by an import.
pub const NAME_TAKEN_GUIDE: (&str, &str) = ("user-guide/structure-app", "the-name-is-taken");

/// Imports library file or folder `from` of `kind` into the folder the
/// window reads it from: where the files are now, or, a name there taken by
/// another content, what is to be asked first (nothing copied). Every file
/// is read and checked first; a file that does not read, or that has an id
/// another file there has already (of cross-section libraries a material's
/// too, and the wind factors: 2026-12-25), stops the import with nothing
/// copied (each problem on a line of its own).
pub fn import(kind: LibKind, from: &Path, folders: &Folders) -> Result<Outcome, String> {
    let into = folders.import_into(kind)?;
    let files = if from.is_dir() {
        files_of(from, kind)
    } else if ohl_core::files::has_extension(from, kind.extension()) {
        vec![from.to_path_buf()]
    } else {
        return Err(format!(
            "{}: not a .{} file ({})",
            from.display(),
            kind.extension(),
            kind.title()
        ));
    };
    if files.is_empty() {
        return Err(format!(
            "{}: no .{} file in this folder",
            from.display(),
            kind.extension()
        ));
    }
    let sections = ohl_structure_link::section_library(&folders.sections).unwrap_or_default();
    // Its entries' ids and what else a folder takes once, in words.
    let ids_of = |f: &Path, text: &str| {
        let mut ids = check_file(kind, f, text, &sections)?;
        ids.extend(only_once(kind, text));
        Ok::<_, String>(ids)
    };
    let mut problems = Vec::new();
    let mut new_ids: Vec<(String, PathBuf)> = Vec::new();
    for f in &files {
        match std::fs::read_to_string(f)
            .map_err(|e| format!("{}: {e}", f.display()))
            .and_then(|text| ids_of(f, &text))
        {
            Ok(ids) => new_ids.extend(ids.into_iter().map(|i| (i, f.clone()))),
            Err(e) => problems.push(e),
        }
    }
    // Ids are unique in a folder for sections and insulators (the readers
    // refuse two files with one id); of a file of the same name it says that
    // both cannot be kept.
    let mut only_one = None;
    if matches!(kind, LibKind::Sections | LibKind::Insulators) {
        let names: BTreeMap<_, _> = (files.iter())
            .filter_map(|f| Some((f.file_name()?, f)))
            .collect();
        let mut seen: Vec<(String, PathBuf)> = Vec::new();
        // (id, the new file of the same name with another content.)
        let mut same_name: BTreeSet<(String, &PathBuf)> = BTreeSet::new();
        for there in files_of(&into, kind) {
            let Ok(ids) = std::fs::read_to_string(&there)
                .map_err(|e| e.to_string())
                .and_then(|text| ids_of(&there, &text))
            else {
                continue;
            };
            match there.file_name().and_then(|n| names.get(n)) {
                Some(f) if std::fs::read(f).ok() == std::fs::read(&there).ok() => {}
                Some(f) => same_name.extend(ids.into_iter().map(|i| (i, *f))),
                None => seen.extend(ids.into_iter().map(|i| (i, there.clone()))),
            }
        }
        for (id, f) in &new_ids {
            if let Some((_, other)) = seen.iter().find(|(i, _)| i == id) {
                // (An id has no blank: the others are words.)
                let what = match id.contains(' ') {
                    true => id.clone(),
                    false => format!("\"{id}\""),
                };
                problems.push(format!(
                    "{}: {what} is also in {}",
                    f.display(),
                    other.display()
                ));
            } else {
                seen.push((id.clone(), f.clone()));
            }
        }
        only_one = (new_ids.iter())
            .find(|(id, f)| same_name.contains(&(id.clone(), f)))
            .map(|(id, _)| {
                format!(
                    "{id} is in both files, and two files with one id do not read together. Give \
                     the new one another id first, or overwrite."
                )
            });
    }
    if !problems.is_empty() {
        return Err(format!(
            "nothing imported, {} problem(s):\n{}",
            problems.len(),
            problems.join("\n")
        ));
    }
    let mut brought = Vec::new();
    for f in &files {
        let Some(name) = f.file_name() else {
            continue;
        };
        let content = std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?;
        brought.push((into.join(name), content));
    }
    let place = match into.file_name() {
        Some(n) => format!("the folder {}", n.to_string_lossy()),
        None => "the folder".to_owned(),
    };
    Waiting::bring(&place, Brought::new(brought), only_one)
}

/// Which libraries an export writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// What the structure uses: the sections it names (with their
    /// materials), its insulators, its pole and model, the template it was
    /// built from.
    Used,
    /// Every library file the window reads.
    All,
}

/// A section library's text with only the sections `keep` and the
/// materials they use (their own, or the file's `default_material`);
/// none kept: `None`. Comments and the order of what stays are kept.
pub fn sections_subset(text: &str, keep: &BTreeSet<String>) -> Result<Option<String>, String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let default = doc
        .get("default_material")
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    let mut materials = BTreeSet::new();
    let mut kept = 0;
    if let Some(sections) = doc
        .get_mut("section")
        .and_then(|s| s.as_array_of_tables_mut())
    {
        sections.retain(|s| {
            let id = s.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let yes = keep.contains(id);
            if yes {
                kept += 1;
                if let Some(m) = s
                    .get("material")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned)
                    .or(default.clone())
                {
                    materials.insert(m);
                }
            }
            yes
        });
    }
    if kept == 0 {
        return Ok(None);
    }
    if let Some(ms) = doc
        .get_mut("material")
        .and_then(|s| s.as_array_of_tables_mut())
    {
        ms.retain(|m| {
            m.get("id")
                .and_then(|v| v.as_str())
                .is_some_and(|id| materials.contains(id))
        });
    }
    Ok(Some(doc.to_string()))
}

/// Writes the structure (`text`, its file name `name`) and the libraries
/// `which` of `listing` into `out`, a folder per kind as the line
/// application's File › Export › Libraries does. The files written.
pub fn export(
    listing: &Listing,
    name: &str,
    text: &str,
    which: Which,
    out: &Path,
) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    let mut write = |folder: &str, file: &str, body: &str| -> Result<(), String> {
        let dir = out.join(folder);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let to = dir.join(file);
        ohl_structure_edit::write_whole(&to, body.as_bytes())
            .map_err(|e| format!("{}: {e}", to.display()))?;
        written.push(to);
        Ok(())
    };
    write("structures", name, text)?;
    let r = &listing.references;
    for e in listing.entries.iter().filter(|e| e.error.is_none()) {
        let Some(file) = e.path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        let read =
            || std::fs::read_to_string(&e.path).map_err(|x| format!("{}: {x}", e.path.display()));
        let body = match (which, e.kind) {
            (Which::All, _) => Some(read()?),
            (Which::Used, LibKind::Sections) => sections_subset(&read()?, &r.sections)
                .map_err(|x| format!("{}: {x}", e.path.display()))?,
            (Which::Used, LibKind::Insulators) => e
                .ids
                .iter()
                .any(|i| r.insulators.contains(i))
                .then(read)
                .transpose()?,
            (Which::Used, LibKind::Poles) => r
                .pole
                .as_ref()
                .is_some_and(|p| e.ids.contains(p) || *p == file)
                .then(read)
                .transpose()?,
            (Which::Used, LibKind::Models) => r
                .model
                .as_ref()
                .is_some_and(|m| Path::new(m).file_name() == e.path.file_name())
                .then(read)
                .transpose()?,
            (Which::Used, LibKind::Templates) => r
                .template
                .as_ref()
                .is_some_and(|t| e.ids.contains(t))
                .then(read)
                .transpose()?,
            // The structure's recipes are in its file.
            (Which::Used, LibKind::Recipes) => None,
            // (Nothing names a kept detail: used where it was pasted.)
            (Which::Used, LibKind::Details) => None,
            (Which::Used, LibKind::Bolts) => e
                .ids
                .iter()
                .any(|i| r.bolts.contains(i))
                .then(read)
                .transpose()?,
        };
        if let Some(body) = body {
            write(e.kind.export_folder(), &file, &body)?;
        }
    }
    Ok(written)
}

/// The Libraries panel's state.
#[derive(Debug, Default)]
pub struct LibrariesState {
    /// What was found, and for which file text and folders.
    pub listing: Option<(u64, Listing)>,
    /// A report to show in a window: title, text, error.
    pub report: Option<(String, String, bool)>,
    /// An import that takes names of files there: asked first.
    pub taken: Option<(LibKind, Box<Waiting>)>,
}

impl StructureApp {
    /// The folders of the structure open.
    pub fn folders(&self) -> Option<Folders> {
        let path = self.file.as_ref()?.path()?;
        Some(Folders::new(
            path,
            self.sections_path.as_deref(),
            self.insulators_dir.as_deref(),
        ))
    }

    /// The libraries found (read again when the file or the folders
    /// changed, or after an import).
    pub fn listing(&mut self) -> Option<&Listing> {
        let folders = self.folders()?;
        let f = self.file.as_ref()?;
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            f.text().hash(&mut h);
            format!("{folders:?}").hash(&mut h);
            h.finish()
        };
        if self.libs.listing.as_ref().map(|l| l.0) != Some(key) {
            let listing = scan(&folders, Some(f.structure()));
            self.libs.listing = Some((key, listing));
        }
        self.libs.listing.as_ref().map(|l| &l.1)
    }

    /// File › Import: `from` (a file or folder) of `kind`; the libraries
    /// read again. How many files, or why not (also in a window when long).
    /// None written where names are taken: asked first
    /// ([`Self::import_question`]).
    pub fn import_library(&mut self, kind: LibKind, from: &Path) -> Result<usize, String> {
        let Some(folders) = self.folders() else {
            return Err("open or save a structure first: its folder takes the libraries".into());
        };
        self.imported(kind, import(kind, from, &folders))
    }

    /// The question about the names an import takes, while it waits.
    pub(crate) fn import_question(&mut self, ctx: &egui::Context) {
        let Some((_, waiting)) = &self.libs.taken else {
            return;
        };
        let answer = waiting.question.window(ctx, || {
            crate::help::open_section(NAME_TAKEN_GUIDE.0, NAME_TAKEN_GUIDE.1)
        });
        let Some(answer) = answer else {
            return;
        };
        let (kind, waiting) = self.libs.taken.take().expect("asked");
        match answer {
            Answer::Write(when) => {
                let _ = self.imported(kind, waiting.answered(when));
            }
            Answer::Cancel => self.message = Some(("nothing imported".into(), false)),
        }
    }

    /// An import done, to be asked about first, or refused.
    pub(crate) fn imported(
        &mut self,
        kind: LibKind,
        r: Result<Outcome, String>,
    ) -> Result<usize, String> {
        match r {
            Ok(Outcome::Asked(w)) => {
                self.libs.taken = Some((kind, w));
                Ok(0)
            }
            Ok(Outcome::Written(at)) => {
                self.reload_libraries();
                self.message = Some((
                    format!(
                        "{}: {} brought into {}",
                        kind.title(),
                        match at.len() {
                            1 => "1 file".to_owned(),
                            n => format!("{n} files"),
                        },
                        at.first()
                            .and_then(|p| p.parent())
                            .map_or_else(String::new, |d| d.display().to_string()),
                    ),
                    false,
                ));
                Ok(at.len())
            }
            Err(e) => {
                self.message = Some((format!("import: {}", e.lines().next().unwrap_or("")), true));
                self.libs.report = Some((format!("Import {}", kind.title()), e.clone(), true));
                Err(e)
            }
        }
    }

    /// File › Export: the structure and its libraries (`which`)
    /// into folder `out`.
    pub fn export_libraries(&mut self, which: Which, out: &Path) -> Result<usize, String> {
        let (name, text) = {
            let f = self.file.as_ref().ok_or("no structure open")?;
            let name = f.path().and_then(Path::file_name).map_or_else(
                || format!("{}.ohls", f.structure().id),
                |n| n.to_string_lossy().into_owned(),
            );
            (name, f.text())
        };
        let listing = self.listing().cloned().unwrap_or_default();
        let r = export(&listing, &name, &text, which, out);
        self.message = Some(match &r {
            Ok(w) => (
                format!(
                    "exported the structure and {} library file(s) to {}",
                    w.len() - 1,
                    out.display()
                ),
                false,
            ),
            Err(e) => (format!("export of the libraries: {e}"), true),
        });
        r.map(|w| w.len())
    }

    /// The insulator assemblies and the section library read again (after
    /// an import, or Reload).
    pub fn reload_libraries(&mut self) {
        let Some(path) = self
            .file
            .as_ref()
            .and_then(|f| f.path())
            .map(Path::to_path_buf)
        else {
            return;
        };
        self.load_libraries(&path);
        self.libs.listing = None;
    }

    /// File › Import's libraries: per kind a file or a folder's files,
    /// copied into the folder the window reads.
    pub fn import_library_menus(&mut self, ui: &mut egui::Ui) {
        let has = self.file.as_ref().is_some_and(|f| f.path().is_some());
        for kind in LibKind::ALL {
            ui.add_enabled_ui(has, |ui| {
                ui.menu_button(kind.title(), |ui| {
                    self.starters_menu(ui, kind);
                    let ext = kind.extension();
                    if ui
                        .button(format!("A file (.{ext})…"))
                        .on_hover_text("Copy one file into the folder the window reads")
                        .clicked()
                    {
                        ui.close();
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter(kind.title(), &[ext])
                            .pick_file()
                        {
                            let _ = self.import_library(kind, &p);
                        }
                    }
                    if ui
                        .button("The files of a folder…")
                        .on_hover_text(format!(
                            "Copy every .{ext} file of a folder into the folder the window reads"
                        ))
                        .clicked()
                    {
                        ui.close();
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            let _ = self.import_library(kind, &p);
                        }
                    }
                    if let Some(into) = self.folders().map(|f| f.import_into(kind)) {
                        // The folder by its last two names (the whole path on
                        // hover): a long one was wrapped, its letters
                        // pulled apart to the menu's width.
                        let (text, whole) = match into {
                            Ok(d) => {
                                let names: Vec<_> = d.iter().collect();
                                let last: PathBuf =
                                    names[names.len().saturating_sub(2)..].iter().collect();
                                (format!("into {}", last.display()), d.display().to_string())
                            }
                            Err(e) => (e.clone(), e),
                        };
                        ui.add(
                            egui::Label::new(egui::RichText::new(text).small().weak())
                                .wrap_mode(egui::TextWrapMode::Extend),
                        )
                        .on_hover_text(whole);
                    }
                })
                .response
                .on_disabled_hover_text("Open (or save) a structure file first");
            });
        }
    }

    /// File › Export's libraries: those the structure uses, or every one
    /// the window reads, into a folder.
    pub fn export_library_items(&mut self, ui: &mut egui::Ui) {
        let has = self.file.as_ref().is_some_and(|f| f.path().is_some());
        for (which, label, tip) in [
            (
                Which::Used,
                "Libraries it uses…",
                "The structure, the cross-sections it names (with their materials), its insulator assemblies, \
                 pole, model and template, into a folder (structures/, sections/, insulators/…)",
            ),
            (
                Which::All,
                "Every library…",
                "The structure and every library file the window reads, into a folder",
            ),
        ] {
            if ui
                .add_enabled(has, egui::Button::new(label))
                .on_hover_text(tip)
                .on_disabled_hover_text("Open (or save) a structure file first")
                .clicked()
            {
                ui.close();
                if let Some(out) = rfd::FileDialog::new().pick_folder() {
                    let _ = self.export_libraries(which, &out);
                }
            }
        }
    }

    /// The Libraries panel: per kind, the files read and where from; what
    /// the structure names that none has; Reload.
    pub fn libraries_ui(&mut self, ui: &mut egui::Ui) {
        let Some(folders) = self.folders() else {
            ui.label("Save the structure first: its folder holds its libraries.");
            return;
        };
        if ui
            .button("⟳ Reload")
            .on_hover_text("Read the library folders again")
            .clicked()
        {
            self.reload_libraries();
        }
        let Some(listing) = self.listing().cloned() else {
            return;
        };
        if listing.missing.is_empty() {
            ui.colored_label(
                crate::app::ok_color(ui),
                "Every library the structure names is there.",
            );
        } else {
            ui.strong("The structure names, but no library has:");
            error_label(ui, listing.missing.join("\n"));
        }
        self.starters_list(ui, &listing);
        let mut take: Option<PathBuf> = None;
        let mut use_kept: Option<PathBuf> = None;
        for kind in LibKind::ALL {
            let entries: Vec<&Entry> = listing.of(kind).collect();
            let into = folders
                .read(kind)
                .iter()
                .map(|d| d.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            egui::CollapsingHeader::new(format!("{} ({})", kind.title(), entries.len()))
                // Opened when files come (its state is kept per "has files").
                .id_salt(("libraries", kind, entries.is_empty()))
                .default_open(!entries.is_empty())
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(format!("from {into}")).small().weak());
                    for e in entries {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                e.path
                                    .file_name()
                                    .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                            )
                            .on_hover_text(e.path.display().to_string());
                            if e.error.is_none() {
                                let used = match kind {
                                    LibKind::Sections => e
                                        .ids
                                        .iter()
                                        .filter(|i| listing.references.sections.contains(*i))
                                        .count(),
                                    LibKind::Insulators => e
                                        .ids
                                        .iter()
                                        .filter(|i| listing.references.insulators.contains(*i))
                                        .count(),
                                    _ => 0,
                                };
                                let mut text = join(&e.ids.iter().collect::<Vec<_>>());
                                if used > 0 {
                                    text = format!("{text} — {used} used");
                                }
                                ui.label(egui::RichText::new(text).weak());
                                if kind == LibKind::Recipes
                                    && ui
                                        .small_button("Take its cases")
                                        .on_hover_text(
                                            "Its load cases into the structure file (one with \
                                             the name of one there replaces it; one undo step)",
                                        )
                                        .clicked()
                                {
                                    take = Some(e.path.clone());
                                }
                                if kind == LibKind::Details
                                    && e.error.is_none()
                                    && ui
                                        .small_button("Use it")
                                        .on_hover_text(
                                            "As if pasted: a joint's detail opens the list of the \
                                             joints it fits, a part the Paste members window",
                                        )
                                        .clicked()
                                {
                                    use_kept = Some(e.path.clone());
                                }
                            }
                        });
                        if let Some(err) = &e.error {
                            error_label(ui, err.as_str());
                        }
                    }
                });
        }
        if let Some(p) = use_kept {
            self.use_kept_file(&p);
        }
        if let Some(p) = take
            && let Some(f) = &mut self.file
        {
            self.message = Some(match crate::load_cases_tab::import_recipes(f, &p) {
                Ok((a, r)) => (
                    format!(
                        "took {a} new and {r} replaced load case(s) from {}",
                        p.display()
                    ),
                    false,
                ),
                Err(e) => (e, true),
            });
        }
    }

    /// An import's (or another library action's) report, in a window of
    /// its own (closable; long text scrolls).
    pub(crate) fn libraries_window(&mut self, ctx: &egui::Context) {
        let Some((title, text, error)) = self.libs.report.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new(title)
            .id(egui::Id::new("library-report"))
            .collapsible(false)
            .open(&mut open)
            .default_width(520.0)
            .show(ctx, |ui| {
                if error {
                    error_label(ui, text.as_str());
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(240.0)
                        .show(ui, |ui| ui.label(text.as_str()));
                }
            });
        if !open {
            self.libs.report = None;
        }
    }
}

#[cfg(test)]
mod tests {

    /// Structure templates are read beside the structure file in
    /// `StructureTemplates/` and in its name before 2026-10-21,
    /// `PylonTemplates/`; imported into the first.
    #[test]
    fn templates_in_both_folder_names() {
        let f = Folders::new(std::path::Path::new("/p/t.ohls"), None, None);
        assert_eq!(
            f.read(LibKind::Templates),
            [
                std::path::PathBuf::from("/p/StructureTemplates"),
                std::path::PathBuf::from("/p/PylonTemplates")
            ]
        );
        assert_eq!(
            f.import_into(LibKind::Templates).unwrap(),
            std::path::PathBuf::from("/p/StructureTemplates")
        );
        assert_eq!(LibKind::Templates.export_folder(), "structure-templates");
    }
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    /// A folder of its own with a structure naming library sections and an
    /// insulator assembly.
    fn structure(tag: &str) -> (PathBuf, PathBuf) {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-structure-libs-{tag}-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.ohls");
        std::fs::write(
            &path,
            r#"format = "ohl-structure"
version = 2
id = "t"
name = "T"
kind = "other"

[[point]]
label = "A1"
point = ["0 m", "0 m", "10 m"]

[[wire]]
label = "W1"
set = 1

[[string]]
label = "S1"
top = "A1"
wire = "W1"
insulator = "example-220-i"

[[node]]
id = "F"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "T"
point = ["0 m", "0 m", "10 m"]

[[member]]
id = "M1"
nodes = ["F", "T"]
section = "EA-61x7"

[[member]]
id = "M2"
nodes = ["F", "T"]
section = "NOT-THERE"
"#,
        )
        .unwrap();
        (dir, path)
    }

    /// A bolt library imported (2026-11-02) is listed in `Bolts/` and
    /// resolves the bolts the connections name; one no library has is
    /// said; export writes the library of the bolts used.
    #[test]
    fn bolt_libraries_are_imported_and_used() {
        let (dir, path) = structure("bolts");
        let text = std::fs::read_to_string(&path).unwrap()
            + "\n[[connection]]\nmember = \"M1\"\njoint = \"T\"\n\
               bolts = { count = 2, bolt = \"X17-example\" }\n\
               [[connection]]\nmember = \"M2\"\njoint = \"T\"\n\
               bolts = { count = 1, bolt = \"NO-BOLT\" }\n";
        std::fs::write(&path, &text).unwrap();
        let t = ohl_structures::structures::StructureType::parse(&path, &text).unwrap();
        let folders = Folders::new(&path, None, None);
        let before = scan(&folders, Some(&t));
        assert!(
            before
                .missing
                .iter()
                .any(|m| m.starts_with("bolt(s)") && m.contains("X17-example"))
        );
        let lib = root().join("libraries/bolts/example-bolts.ohlb");
        let done = import(LibKind::Bolts, &lib, &folders).unwrap();
        let Outcome::Written(done) = done else {
            panic!("no name is taken")
        };
        assert_eq!(done, [dir.join("Bolts/example-bolts.ohlb")]);
        let after = scan(&folders, Some(&t));
        assert!(after.has(LibKind::Bolts, "X17-example"));
        let bolts: Vec<&String> = after
            .missing
            .iter()
            .filter(|m| m.starts_with("bolt(s)"))
            .collect();
        assert_eq!(bolts.len(), 1, "{bolts:?}");
        assert!(bolts[0].contains("NO-BOLT") && !bolts[0].contains("X17"));
        let out = dir.join("export");
        let written = export(&after, "s.ohls", &text, Which::Used, &out).unwrap();
        assert!(written.contains(&out.join("bolts/example-bolts.ohlb")));
        std::fs::remove_dir_all(dir).ok();
    }

    /// A section library imported is listed and resolves the structure's
    /// sections; the one it names that no library has stays missing; a
    /// file that does not read, or names an id another has, imports
    /// nothing; export writes only the sections used, with their
    /// material.
    #[test]
    fn import_list_missing_and_export() {
        let (dir, path) = structure("a");
        let t = ohl_structures::structures::StructureType::parse(
            &path,
            &std::fs::read_to_string(&path).unwrap(),
        )
        .unwrap();
        let folders = Folders::new(&path, None, None);
        let before = scan(&folders, Some(&t));
        assert!(
            before.missing.iter().any(|m| m.contains("EA-61x7")),
            "{:?}",
            before.missing
        );
        assert!(before.missing.iter().any(|m| m.contains("example-220-i")));
        let lib = root().join("libraries/sections/example-sections.ohlsec");
        let there = dir.join("Sections/example-sections.ohlsec");
        let done = import(LibKind::Sections, &lib, &folders).unwrap();
        assert_eq!(done, Outcome::Written(vec![there.clone()]));
        import(
            LibKind::Insulators,
            &root().join("libraries/insulators"),
            &folders,
        )
        .unwrap();
        let after = scan(&folders, Some(&t));
        assert!(after.has(LibKind::Sections, "EA-61x7"));
        assert!(after.has(LibKind::Insulators, "example-220-i"));
        assert_eq!(after.missing.len(), 1, "{:?}", after.missing);
        assert!(after.missing[0].contains("NOT-THERE"));
        // Another version of that file: asked about first, and not both,
        // its ids being in the first too.
        let first = std::fs::read_to_string(&lib).unwrap();
        let newer = dir.join("newer/example-sections.ohlsec");
        std::fs::create_dir_all(newer.parent().unwrap()).unwrap();
        std::fs::write(&newer, format!("{first}\n# newer\n")).unwrap();
        let done = import(LibKind::Sections, &newer, &folders).unwrap();
        let Outcome::Asked(w) = done else {
            panic!("{done:?}");
        };
        assert!(
            w.question
                .only_one
                .is_some_and(|e| e.contains("in both files"))
        );
        assert_eq!(std::fs::read_to_string(&there).unwrap(), first);
        // The same ids in another file: refused, nothing copied.
        let twin = dir.join("twin.ohlsec");
        std::fs::copy(&lib, &twin).unwrap();
        let e = import(LibKind::Sections, &twin, &folders).unwrap_err();
        assert!(
            e.starts_with("nothing imported") && e.contains("is also in"),
            "{e}"
        );
        assert!(!dir.join("Sections/twin.ohlsec").exists());
        // A steel of one id in another file, and the wind factors: the
        // folder would not read any more. Both files are named.
        let mine = "format = \"ohl-sections\"\nversion = 1\n[wind]\n\
                    drag = { equal_angle = 2.0 }\n[[material]]\nid = \"st\"\n\
                    elasticity = \"210 GPa\"\n";
        let (steel, own) = (dir.join("steel.ohlsec"), dir.join("Sections/own.ohlsec"));
        std::fs::write(&own, mine).unwrap();
        std::fs::write(&steel, mine).unwrap();
        let e = import(LibKind::Sections, &steel, &folders).unwrap_err();
        for what in ["material st is also in", "a table [wind] is also in"] {
            let line = e.lines().find(|l| l.contains(what)).expect(what);
            assert!(line.contains("steel.ohlsec") && line.contains("own.ohlsec"));
        }
        assert!(!dir.join("Sections/steel.ohlsec").exists());
        // Of its own name with another content: not both, said why.
        std::fs::create_dir_all(dir.join("again")).unwrap();
        let again = dir.join("again/own.ohlsec");
        std::fs::write(&again, format!("{mine}# newer\n")).unwrap();
        let Outcome::Asked(w) = import(LibKind::Sections, &again, &folders).unwrap() else {
            panic!("its name is taken")
        };
        assert!((w.question.only_one).is_some_and(|e| e.starts_with("material st is in both")));
        std::fs::remove_file(&own).unwrap();
        // A typo: refused with the file's error.
        let typo = dir.join("typo.ohlsec");
        std::fs::write(
            &typo,
            "format = \"ohl-sections\"\nversion = 1\nnmae = \"x\"\n",
        )
        .unwrap();
        let e = import(LibKind::Sections, &typo, &folders).unwrap_err();
        assert!(e.contains("typo.ohlsec") && e.contains("nmae"), "{e}");
        // The wrong kind of file.
        assert!(import(LibKind::Poles, &typo, &folders).is_err());
        // Export what it uses: the structure, one section, its material.
        let out = dir.join("out");
        let text = std::fs::read_to_string(&path).unwrap();
        let w = export(&after, "t.ohls", &text, Which::Used, &out).unwrap();
        assert!(w.contains(&out.join("structures/t.ohls")));
        let s = std::fs::read_to_string(out.join("sections/example-sections.ohlsec")).unwrap();
        let read = SectionLibrary::parse(&s).unwrap();
        assert_eq!(
            read.sections
                .iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>(),
            ["EA-61x7"]
        );
        assert_eq!(read.materials.len(), 1);
        assert!(read.missing_materials().is_empty());
        let insulators: Vec<_> = std::fs::read_dir(out.join("insulators")).unwrap().collect();
        assert_eq!(insulators.len(), 1);
        // Every library: all the assemblies imported.
        let all = dir.join("all");
        export(&after, "t.ohls", &text, Which::All, &all).unwrap();
        let files = |d: PathBuf| std::fs::read_dir(d).unwrap().count();
        assert_eq!(
            files(all.join("insulators")),
            files(root().join("libraries/insulators"))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
