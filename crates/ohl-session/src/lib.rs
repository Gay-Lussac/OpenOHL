// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The session (ADR-0005): the only way to change a model.
//!
//! A [`Session`] owns a line model stored in the project file (`.ohl`,
//! SQLite, ADR-0004). Every edit is a [`Command`] from a user: it is
//! validated (the whole line must stay valid), applied atomically, and
//! appended to the **operation log** together with its **inverse** and the
//! sections it affects (dirty tracking for incremental recalculation).
//!
//! - **Undo is per user** ([`Session::undo`]): the user's last command
//!   that is not undone yet is reversed by applying its inverse — refused
//!   when another user has changed one of the same objects since, so
//!   nobody's work is overwritten silently. [`Session::redo`] reverses the
//!   undo.
//! - **Admin rollback** ([`Session::rollback`]): an admin reverses any
//!   command, or everything after a point of the log
//!   ([`Session::rollback_after`]).
//! - **Roles**: `viewer` (read only), `designer` (edit), `admin` (edit,
//!   rollback, manage users). Admins can limit a user's or a role's edits
//!   to some kinds, objects or a plan area ([`collab`]).
//! - **Project lines** ([`lines`]): several designs of the line (the main
//!   line and its phases), each with its own objects, log and index; a
//!   session works on one at a time.
//! - **Version control** ([`versions`]): revisions, branches (the project
//!   lines), tags, diff, merge and revert of the line and its libraries;
//!   reviews of branches before they are merged ([`collab`]).
//! - **Import / export**: [`Session::import`] loads a line (`.ohl.json`)
//!   into a project file, [`Session::export`] gives it back.
//!
//! Objects: the line settings (`meta`), routes, structures (with their
//! attachments), sections (with stringing and loads) and jumpers, each a
//! JSON row with a version number, in their order in the line.
//!
//! Schema (version 6, tables next to the point clouds of ADR-0007; older
//! files are migrated when opened — version 2 added the tables of
//! [`versions`] and [`collab`], version 3 the project lines of [`lines`],
//! version 4 the library files as objects of each project line, version
//! 5 the heights' vertical datum in the line settings, nothing to
//! convert; version 6 lines kept as differences from a revision, older
//! lines read as they are):
//!
//! ```sql
//! ols_meta(key PRIMARY KEY, value)        -- 'session_schema' = '6'
//! session_user(name PRIMARY KEY, role)
//! model_object(line, kind, id, ord, version, json, gone, PRIMARY KEY(line, kind, id))
//! oplog(seq PRIMARY KEY, time, user, kind, command, inverse, objects,
//!       sections, undoes, undone_by, note, line)
//! spatial_index(line, kind, id, level, tx, ty, xmin, ymin, xmax, ymax)  -- [`spatial`]
//! ```
//!
//! The **spatial index** ([`spatial`], ADR-0008) gives every object its
//! plan bounds and home tile of the project's chunk grid, updated with
//! every command: [`Session::objects_in`] answers "what is in this area"
//! from the file, the basis for partial loading and streaming.
//!
//! The session writes no SQL: it keeps the project in a [`store::Store`]
//! (ADR-0013) — the project file, [`store::sqlite::SqliteStore`],
//! which holds the tables above, their statements and the upgrades of
//! older files; or a model of a country server's database
//! ([`Session::open_on`], crate `ohl-store-pg`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use ohl_core::grid::{Bounds, Grid, Tile};
use ohl_line::{Jumper, Line, Point, Route, Section, Stringing, Structure};
#[cfg(test)]
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use store::Store;
use store::sqlite::SqliteStore;

/// Schema version of the session tables: 10 lets a terrain surface keep
/// the **survey points** it is made from after its mesh, with their codes
/// and whether each is on, turned off or filtered out ([`survey`], O28
/// question 1, O37), their changes logged ([`Command::ChangeSurvey`]) —
/// an older program would not read such a surface, so it refuses the
/// project; nothing in an older project changes when it opens (its
/// surfaces keep their meshes only). 9 keeps **library sets per
/// route** (O17, C3's question 16): the entries of a route's library set
/// that differ from the model's files, each once as a `library` object
/// naming its routes ([`country::RouteEntry`]) — an older program would
/// solve those routes with the model's entries, so it refuses the
/// project; nothing in an older project changes when it opens (it has
/// none). 8 keeps **route histories**
/// beside the history of the whole line (`vc_change`, `vc_route_revision`,
/// `vc_route_ref`, `vc_snapshot`; [`route_histories`], O17's *Versions
/// per route*, R1): each revision recorded as one change of the routes it
/// changed — an older program would not keep them up to date, so it
/// refuses the project; the route histories of an older project are
/// derived from its history when it opens. 7 keeps the line's systems,
/// circuits, structure groups and circuit starts as objects, one per item
/// (`setting_objects`, O17's C3) — an older program would not know the
/// kinds, so it refuses the project; the rows of older projects are read
/// as before and turned into objects by the first change of their list. 6 keeps a project line started
/// since as the revision it starts from (`vc_ref.base`) and only what it
/// changes (`model_object` rows, tombstones with `gone` for objects
/// deleted) — an older program would read such a line as nearly empty, so
/// it refuses the project; lines of older projects keep all their objects
/// and are read as before ([`lines`]). 5 lets the line settings row
/// (`meta` `line`) hold the heights' vertical datum (`height_datum`, line
/// file version 7) — an older program refuses such a project instead of
/// dropping the datum when it writes the row; nothing in an older project
/// changes when it opens (it has none). 4 keeps library files as objects
/// of each project line (before, a `library_file` table shared by all
/// lines).
pub const SCHEMA_VERSION: u32 = 10;

/// Several deletions in one user's command (Delete selected with several
/// objects, 2026-10-27) may take the same dependents (two structures, one
/// jumper between them): an object deleted earlier in `prims` is not
/// deleted again (unless put again in between).
fn deleted_once(prims: &mut Vec<Command>) {
    let mut gone: BTreeSet<(Kind, String)> = BTreeSet::new();
    prims.retain(|c| match c {
        Command::Delete { kind, id, .. } => gone.insert((*kind, id.clone())),
        Command::Put { kind, id, .. } => {
            gone.remove(&(*kind, id.clone()));
            true
        }
        _ => true,
    });
}

/// The library objects of a line at some time ([`Session::library_held`]),
/// their values shared, not copied.
#[derive(Clone, Default)]
pub struct LibraryHeld(Vec<(String, Json)>);

/// The object id of library file `name` of `kind`.
pub(crate) fn library_id(kind: &str, name: &str) -> String {
    format!("{kind}/{name}")
}

/// The object of library file `name` of `kind`.
pub(crate) fn library_value(kind: &str, name: &str, text: &str) -> Value {
    serde_json::json!({
        "id": library_id(kind, name),
        "kind": kind,
        "name": name,
        "text": text,
    })
}

/// A library object's kind, name and text, the three fields read alone
/// (the value not made a tree); none where its name could leave its
/// folder ([`safe_library_name`]).
pub(crate) fn library_entry_of(v: &Json) -> Option<(String, String, String)> {
    #[derive(serde::Deserialize)]
    struct Entry {
        kind: String,
        name: String,
        text: String,
    }
    let e: Entry = v.parse().ok()?;
    safe_library_name(&e.kind, &e.name).then_some((e.kind, e.name, e.text))
}

/// The text of a library file as the session holds it, shared
/// ([`Session::library_texts`]).
#[derive(Clone)]
pub struct LibraryText(Json);

impl LibraryText {
    /// The text.
    pub fn text(&self) -> std::borrow::Cow<'_, str> {
        self.0.str_in("text").expect("a library file's value")
    }
}

impl ohl_structures::ItemText for LibraryText {
    fn text(&self) -> std::borrow::Cow<'_, str> {
        LibraryText::text(self)
    }
}

/// The kind of a library file kept (none: not one), read alone.
pub(crate) fn library_kind_of(v: &Json) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Kind<'a> {
        #[serde(borrow)]
        kind: std::borrow::Cow<'a, str>,
    }
    v.parse_in::<Kind>().ok().map(|k| k.kind.into_owned())
}

/// [`library_entry_of`] of a tree (the tests').
#[cfg(test)]
pub(crate) fn library_entry(v: &Value) -> Option<(String, String, String)> {
    let kind = v.get("kind")?.as_str()?;
    let name = v.get("name")?.as_str()?;
    // A name that could leave its folder when written is never handed out
    // (a project file or a client may carry one; security review
    // 2026-10-26).
    if !safe_library_name(kind, name) {
        return None;
    }
    Some((
        kind.to_owned(),
        name.to_owned(),
        v.get("text")?.as_str()?.to_owned(),
    ))
}

/// The route library entries among `objects` ([`country::RouteEntry`]),
/// in the order of their ids, each naming those of its routes that are
/// there: an entry kept for deleted routes only is left out.
fn route_entries_of(objects: &BTreeMap<(Kind, String), Object>) -> Vec<country::RouteEntry> {
    let mut out = route_entries_kept_of(objects);
    for e in &mut out {
        (e.routes).retain(|r| objects.contains_key(&(Kind::Route, r.clone())));
    }
    out.retain(|e| !e.routes.is_empty());
    out
}

/// Whether `objects` hold a route library entry.
fn has_route_entries(objects: &BTreeMap<(Kind, String), Object>) -> bool {
    (objects.range((Kind::Library, country::ROUTE_ENTRY_PREFIX.to_owned())..))
        .next()
        .is_some_and(|((k, id), _)| *k == Kind::Library && country::is_route_entry_id(id))
}

/// [`route_entries_of`] with those kept for deleted routes, too.
fn route_entries_kept_of(objects: &BTreeMap<(Kind, String), Object>) -> Vec<country::RouteEntry> {
    objects
        .range((Kind::Library, country::ROUTE_ENTRY_PREFIX.to_owned())..)
        .take_while(|((k, id), _)| *k == Kind::Library && country::is_route_entry_id(id))
        .filter_map(|(_, o)| country::RouteEntry::of_value(&o.value.value()))
        .collect()
}

/// The routes' library sets the engine takes (O17, C3's question 16;
/// [`ohl_line::route_libraries`]) made of the route entries `entries`:
/// the routes holding the same entries make one set (routes pinned alike
/// share it), each entry under its qualified id; in the order of each
/// set's first route.
pub fn route_libraries_from(
    entries: &[country::RouteEntry],
) -> ohl_line::route_libraries::RouteLibraries {
    let mut of_route: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for (i, e) in entries.iter().enumerate() {
        for r in &e.routes {
            of_route.entry(r.as_str()).or_default().insert(i);
        }
    }
    let mut sets: Vec<(BTreeSet<usize>, Vec<String>)> = Vec::new();
    for (r, held) in of_route {
        match sets.iter_mut().find(|(h, _)| *h == held) {
            Some((_, routes)) => routes.push(r.to_owned()),
            None => sets.push((held, vec![r.to_owned()])),
        }
    }
    let sets = sets
        .into_iter()
        .map(|(held, routes)| {
            let mut out = ohl_line::route_libraries::RouteLibrary {
                routes,
                ..Default::default()
            };
            let mut kinds: BTreeSet<&str> = BTreeSet::new();
            for &i in &held {
                let e = &entries[i];
                kinds.insert(&e.kind);
                out.entries
                    .entry(e.kind.clone())
                    .or_default()
                    .insert(e.entry.clone(), e.qualified());
            }
            out.words = format!(
                "{} entr{} of its own ({})",
                held.len(),
                if held.len() == 1 { "y" } else { "ies" },
                kinds.into_iter().collect::<Vec<_>>().join(", ")
            );
            out
        })
        .collect();
    ohl_line::route_libraries::RouteLibraries {
        sets,
        own: 0,
        model_routes: Vec::new(),
        resolved: Default::default(),
    }
}

/// A user's command never puts nor deletes a route's library entry: they
/// move only with the pins (Update library pins, O17's C3 question 16).
fn refuse_route_entries(command: &Command) -> Result<(), SessionError> {
    match command {
        Command::Batch { commands } => commands.iter().try_for_each(refuse_route_entries),
        Command::Put {
            kind: Kind::Library,
            id,
            ..
        }
        | Command::Delete {
            kind: Kind::Library,
            id,
            ..
        } if country::is_route_entry_id(id) => Err(refused(format!(
            "{id}: a route's library entries move only with its pins (Update library pins)"
        ))),
        _ => Ok(()),
    }
}

/// Whether a library file's kind and name are safe to write as
/// `<folder>/<kind>/<name>`.
pub(crate) fn safe_library_name(kind: &str, name: &str) -> bool {
    safe_file_name(kind) && safe_file_name(name)
}

/// Errors of a session.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionError {
    /// The command was refused (invalid result, conflict, permission).
    Refused(String),
    /// The command would delete more than its object: it lists everything
    /// that would go with it and must be repeated with `confirm: true`.
    NeedsConfirmation(Box<Impact>),
    /// The project file could not be used.
    Store(String),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(m) => write!(f, "refused: {m}"),
            Self::NeedsConfirmation(i) => write!(f, "confirmation needed: {i}"),
            Self::Store(m) => write!(f, "project file: {m}"),
        }
    }
}

impl std::error::Error for SessionError {}

/// What deleting an object takes with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Impact {
    /// Kind of the object deleted.
    pub kind: Kind,
    /// Its id.
    pub id: String,
    /// The part of it deleted, if not all of it (a structure's string:
    /// `string 2:1`).
    pub part: Option<String>,
    /// Its attachments with their insulators (structures):
    /// `set:phase label (insulator)`.
    pub attachments: Vec<String>,
    /// Sections deleted with it (a section cannot lose a point).
    pub sections: Vec<String>,
    /// Jumpers deleted with it (at its attachments, or at the points of
    /// deleted sections).
    pub jumpers: Vec<String>,
    /// Spacers deleted with it (on deleted sections).
    pub spacers: Vec<String>,
    /// Alignments deleted with it (a route's alignments).
    pub alignments_deleted: Vec<String>,
    /// Alignments an alignment point deleted is taken off (when it is on
    /// more than one; the others keep their order).
    pub alignments_changed: Vec<String>,
    /// Structures that gave this route themselves: it is taken out.
    pub structures_changed: Vec<String>,
    /// Alignment points tied to it, detached (they stay where they are).
    pub alignment_detached: Vec<String>,
    /// A structure replaced: its own points, strings and wire points over
    /// its type (and the type's left out), dropped.
    pub overrides: Vec<String>,
    /// A structure replaced: jumper support clamps on wire points the new
    /// structure does not have, dropped (the jumpers stay).
    pub supports: Vec<String>,
}

impl Impact {
    fn new(kind: Kind, id: &str) -> Self {
        Self {
            kind,
            id: id.to_owned(),
            part: None,
            attachments: vec![],
            sections: vec![],
            jumpers: vec![],
            spacers: vec![],
            alignments_deleted: vec![],
            alignments_changed: vec![],
            structures_changed: vec![],
            alignment_detached: vec![],
            overrides: vec![],
            supports: vec![],
        }
    }

    /// Whether the deletion takes anything else with it (then it needs a
    /// confirmation).
    pub fn has_dependents(&self) -> bool {
        !(self.attachments.is_empty()
            && self.sections.is_empty()
            && self.jumpers.is_empty()
            && self.spacers.is_empty()
            && self.alignments_deleted.is_empty()
            && self.alignments_changed.is_empty()
            && self.structures_changed.is_empty()
            && self.alignment_detached.is_empty()
            && self.overrides.is_empty()
            && self.supports.is_empty())
    }

    /// The objects deleted with it.
    pub(crate) fn deleted(&self) -> impl Iterator<Item = (Kind, String)> + '_ {
        let of = |kind: Kind, ids: &[String]| -> Vec<(Kind, String)> {
            ids.iter().map(|id| (kind, id.clone())).collect()
        };
        (of(Kind::Section, &self.sections).into_iter())
            .chain(of(Kind::Jumper, &self.jumpers))
            .chain(of(Kind::Spacer, &self.spacers))
            .chain(of(Kind::Alignment, &self.alignments_deleted))
    }

    /// The other objects it deletes or changes.
    pub(crate) fn objects(&self) -> impl Iterator<Item = (Kind, String)> + '_ {
        let changed = [
            (Kind::Alignment, &self.alignments_changed),
            (Kind::Structure, &self.structures_changed),
            (Kind::AlignmentPoint, &self.alignment_detached),
        ];
        self.deleted().chain(
            (changed.into_iter()).flat_map(|(k, ids)| ids.iter().map(move |id| (k, id.clone()))),
        )
    }

    /// Without what `gone` holds: deleted by itself, or listed before.
    fn without(mut self, gone: &std::collections::BTreeSet<(Kind, String)>) -> Self {
        for (kind, ids) in [
            (Kind::Section, &mut self.sections),
            (Kind::Jumper, &mut self.jumpers),
            (Kind::Spacer, &mut self.spacers),
            (Kind::Alignment, &mut self.alignments_deleted),
            (Kind::Alignment, &mut self.alignments_changed),
            (Kind::Structure, &mut self.structures_changed),
            (Kind::AlignmentPoint, &mut self.alignment_detached),
        ] {
            ids.retain(|id| !gone.contains(&(kind, id.clone())));
        }
        self
    }

    /// The dependents as (heading, items), for listing.
    pub fn groups(&self) -> Vec<(&'static str, &[String])> {
        vec![
            ("attachments and insulators", &self.attachments[..]),
            ("sections", &self.sections[..]),
            ("jumpers", &self.jumpers[..]),
            ("spacers", &self.spacers[..]),
            ("alignments deleted", &self.alignments_deleted[..]),
            (
                "alignments it is taken off (their other points keep their order)",
                &self.alignments_changed[..],
            ),
            (
                "structures taken out of the route",
                &self.structures_changed[..],
            ),
            (
                "alignment points detached (they stay in place)",
                &self.alignment_detached[..],
            ),
            (
                "own points, strings and wire points dropped (overrides of the old type)",
                &self.overrides[..],
            ),
            (
                "jumper support clamps dropped (no such wire point on the new structure)",
                &self.supports[..],
            ),
        ]
    }

    /// What is deleted: `structure T3`, `structure T3 string 2:1`.
    pub fn what(&self) -> String {
        match &self.part {
            Some(p) => format!("{} {} {p}", self.kind.as_str(), self.id),
            None => format!("{} {}", self.kind.as_str(), self.id),
        }
    }

    /// A one-line summary for the log.
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("delete {}", self.what())];
        for (title, items) in self.groups() {
            if !items.is_empty() {
                parts.push(format!("{title}: {}", items.join(", ")));
            }
        }
        parts.join("; ")
    }
}

impl fmt::Display for Impact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} also affects — ", self.summary())?;
        write!(f, "repeat with confirmation to apply")
    }
}

impl From<rusqlite::Error> for SessionError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Store(e.to_string())
    }
}

/// Whether `name` is a plain file name, safe to write in a folder on every
/// system: letters, digits, spaces and `. _ - + ( )`, not starting with a
/// dot or a space, not a Windows device name, at most 255 bytes.
pub fn safe_file_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with(['.', ' '])
        && !name.ends_with(['.', ' '])
        && !device
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-+()".contains(c))
}

pub(crate) fn refused(m: impl Into<String>) -> SessionError {
    SessionError::Refused(m.into())
}

/// Kind of model object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Line settings (name, CRS, alignment, display); id `"line"`.
    Meta,
    /// A route (a path of the line, made of alignments).
    Route,
    /// An alignment (its route and its points, by id, in order).
    Alignment,
    /// An alignment point (on one or more alignments).
    AlignmentPoint,
    /// A structure with its attachments.
    Structure,
    /// A wire section.
    Section,
    /// A jumper.
    Jumper,
    /// A performed check's report ([`reports`]): kept with the line's
    /// branch, not part of the line itself.
    Report,
    /// An interphase spacer (between span points of two sections).
    Spacer,
    /// A library file kept with the project line (cables, structure types,
    /// insulators, weather cases, …): id `kind/name`, its text; not part of
    /// the line itself ([`Session::library_files`]).
    Library,
    /// A point cloud of the project file, by name: its points changed by
    /// [`Command::ChangePoints`] (no object row; not part of the line, kept
    /// by the project for every line, [`points`]).
    PointCloud,
    /// An annotation ([`annotations`]): a kept measurement, a note or a
    /// leader; kept with the line's branch, not part of the line itself.
    Annotation,
    /// An electrical system of the line (its id; session schema 7, O17's
    /// C3: the settings rows as objects, `setting_objects`).
    System,
    /// A circuit of the line (its id; session schema 7).
    Circuit,
    /// A structure group (`group/NAME`, a load case's own list
    /// `case/CASE`; session schema 7).
    StructureGroup,
    /// A circuit start (`SET@STRUCTURE`; session schema 7).
    CircuitStart,
    /// A terrain surface of the project file, by name: its survey points
    /// changed by [`Command::ChangeSurvey`] (no object row; not part of
    /// the line, kept by the project for every line, [`survey`]; session
    /// schema 10).
    Surface,
}

impl Kind {
    /// Name as in commands (`structure`, `section`…).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Meta => "meta",
            Self::Route => "route",
            Self::Alignment => "alignment",
            Self::AlignmentPoint => "alignment_point",
            Self::Structure => "structure",
            Self::Section => "section",
            Self::Jumper => "jumper",
            Self::Report => "report",
            Self::Spacer => "spacer",
            Self::Library => "library",
            Self::PointCloud => "point_cloud",
            Self::Annotation => "annotation",
            Self::System => "system",
            Self::Circuit => "circuit",
            Self::StructureGroup => "structure_group",
            Self::CircuitStart => "circuit_start",
            Self::Surface => "surface",
        }
    }

    /// The kind named `s` as in commands (refused: no such kind).
    pub fn parse(s: &str) -> Result<Self, SessionError> {
        Ok(match s {
            "meta" => Self::Meta,
            "route" => Self::Route,
            "alignment" => Self::Alignment,
            "alignment_point" => Self::AlignmentPoint,
            "structure" => Self::Structure,
            "section" => Self::Section,
            "jumper" => Self::Jumper,
            "report" => Self::Report,
            "spacer" => Self::Spacer,
            "library" => Self::Library,
            "point_cloud" => Self::PointCloud,
            "annotation" => Self::Annotation,
            "system" => Self::System,
            "circuit" => Self::Circuit,
            "structure_group" => Self::StructureGroup,
            "circuit_start" => Self::CircuitStart,
            "surface" => Self::Surface,
            other => return Err(SessionError::Store(format!("unknown object kind {other}"))),
        })
    }
}

/// A user's role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Read only.
    Viewer,
    /// May edit.
    Designer,
    /// May edit, roll back anyone's commands and manage users.
    Admin,
}

/// What each role may do, in words, each with the least role allowed
/// (the roles above it may too): the Roles page and the user guide show
/// it. It follows the session's checks (`require`, the reviews, the locks,
/// the protected branches); a test keeps the two together. Edit grants
/// ([`Session::grant`]) may narrow a designer further.
pub const ROLE_ABILITIES: &[(&str, Role)] = &[
    (
        "Open the project, see the line, its results and checks, switch branches",
        Role::Viewer,
    ),
    (
        "Edit the line (structures, sections, wires, terrain, library files, settings) and undo or redo",
        Role::Designer,
    ),
    (
        "Commit, make branches and tags, revert, delete unprotected branches",
        Role::Designer,
    ),
    (
        "Create branches and bring another project in",
        Role::Designer,
    ),
    (
        "Submit reviews; approve or reject others' reviews; merge an approved review",
        Role::Designer,
    ),
    (
        "Change a protected branch directly; merge into it alone, without another's approval",
        Role::Admin,
    ),
    (
        "Protect or unprotect branches; delete tags and protected branches",
        Role::Admin,
    ),
    (
        "Roll back anyone's edits; roll a branch back to a revision; reproject",
        Role::Admin,
    ),
    (
        "Add users, change roles, grant or revoke edit rights by kind, object or area",
        Role::Admin,
    ),
    ("Pass other users' locks", Role::Admin),
];

impl Role {
    /// The roles, least first.
    pub const ALL: [Role; 3] = [Role::Viewer, Role::Designer, Role::Admin];

    /// What the role is for, in one sentence.
    pub fn summary(self) -> &'static str {
        match self {
            Self::Viewer => "Looks at the project: reads everything, changes nothing.",
            Self::Designer => "Designs the line: edits, versions and reviews others' work.",
            Self::Admin => {
                "Runs the project: everything a designer does, plus users, protection and roll-backs."
            }
        }
    }

    /// The name: `viewer`, `designer` or `admin`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Designer => "designer",
            Self::Admin => "admin",
        }
    }

    /// Parses `viewer`, `designer` or `admin`.
    pub fn parse(s: &str) -> Result<Self, SessionError> {
        Ok(match s {
            "viewer" => Self::Viewer,
            "designer" => Self::Designer,
            "admin" => Self::Admin,
            other => return Err(refused(format!("unknown role \"{other}\""))),
        })
    }
}

/// An edit. Serialised as JSON with an `op` tag, e.g.
/// `{"op": "move_structure", "id": "T12", "position": [x, y, z]}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Create or replace an object (its JSON as in the line file; `meta` is
    /// the line settings: `{name, crs, display, systems, …}`).
    Put {
        /// Kind.
        kind: Kind,
        /// Id.
        id: String,
        /// The object.
        value: Value,
        /// Position among the objects of its kind (when re-creating a
        /// deleted object in its place; new objects go last).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ord: Option<i64>,
    },
    /// Delete an object. When it takes others with it (a structure's
    /// attachments, sections and jumpers; a section's jumpers; routes and
    /// alignment points), the command is refused with the list
    /// ([`SessionError::NeedsConfirmation`]) unless `confirm` is set; then
    /// everything listed is deleted (or detached) as one log entry.
    Delete {
        /// Kind.
        kind: Kind,
        /// Id.
        id: String,
        /// Confirms the listed dependent deletions.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        confirm: bool,
    },
    /// Move a structure (its attachments move with it).
    MoveStructure {
        /// Structure id.
        id: String,
        /// New position.
        position: Point,
    },
    /// Change a section's stringing.
    SetStringing {
        /// Section id.
        section: String,
        /// New stringing.
        stringing: Stringing,
    },
    /// Give spans `spans` (first and last, 0 = the section's first span,
    /// as the line file counts them) of section `section` a local wind
    /// factor (roadmap O15): the weather case's wind there times `factor`
    /// in every case with wind; 1 takes them back to the case's wind.
    /// Refused: no such section or spans, a factor out of 0 to 10.
    SetWindFactor {
        /// Section id.
        section: String,
        /// The first and last span, 0 = first.
        spans: [usize; 2],
        /// The factor (1: the case's wind).
        factor: f64,
    },
    /// Move point `index` of alignment `route` (`"line"`: the alignment
    /// `main` of older projects); a point shared by other alignments moves
    /// on all of them. A point tied to a structure is detached.
    MoveAlignmentPoint {
        /// Alignment id.
        route: String,
        /// Point index.
        index: usize,
        /// New position.
        position: Point,
    },
    /// Insert a point into alignment `route` before `index` (= length: at
    /// the end): a new free point at `position`, or the existing point
    /// `point` (shared with its other alignments: a junction).
    InsertAlignmentPoint {
        /// Alignment id.
        route: String,
        /// Index.
        index: usize,
        /// Position (of a new point).
        position: Point,
        /// An existing point to put there instead of a new one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        point: Option<String>,
    },
    /// Delete point `index` of alignment `route`: it is taken off every
    /// alignment it is on (their other points keep their order).
    RemoveAlignmentPoint {
        /// Alignment id.
        route: String,
        /// Index.
        index: usize,
    },
    /// Tie an alignment point to a structure: it moves under it and then
    /// follows it.
    TieAlignmentPoint {
        /// Alignment id.
        route: String,
        /// Index.
        index: usize,
        /// Structure id.
        structure: String,
    },
    /// Detach an alignment point from its structure (it stays in place).
    DetachAlignmentPoint {
        /// Alignment id.
        route: String,
        /// Index.
        index: usize,
    },
    /// Replace an alignment's points by points tied under each of its
    /// structures (a point already tied to one is reused); its old points
    /// left on no alignment are deleted (replaced).
    AlignUnderStructures {
        /// Alignment id.
        route: String,
    },
    /// Same as `delete` with kind `structure`.
    DeleteStructure {
        /// Structure id.
        id: String,
        /// Confirms the listed deletions.
        #[serde(default)]
        confirm: bool,
    },
    /// Delete a structure's wire point with set `set` and what hangs only
    /// for it (its strings, and the wire points without a set between
    /// them): the structure's own are removed, the structure type's left
    /// out ([`ohl_line::Structure::omit_sets`]). The sections through it and
    /// the jumpers at it (or at those sections) go with it, after a
    /// confirmation as for [`Command::Delete`].
    DeleteAttachment {
        /// Structure id.
        structure: String,
        /// Set.
        set: u32,
        /// Projects written before: the phase (with `set`, the set number
        /// [`ohl_line::assembly::set_from_v1`]).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phase: Option<u32>,
        /// Confirms the listed deletions.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        confirm: bool,
    },
    /// Replace structure `id` by another (structure building decision 8,
    /// [`replace`]): it keeps its id, position, orientation, height
    /// adjustment, description and routes. What ends at an old set goes to
    /// the new set given in `sets`, else to the same set when the new
    /// structure has it, else is removed — with the jumpers and spacers
    /// that go with the sections removed — after a confirmation as for
    /// [`Command::Delete`] (also asked when the old structure's own points,
    /// strings or wire points, or jumper support clamps, are dropped).
    ReplaceStructure {
        /// Structure id.
        id: String,
        /// The new structure: its type and extension, or no type and its
        /// own points, strings and wire points (its id, place and
        /// orientation are the old one's).
        structure: Box<Structure>,
        /// A typed new structure: its wire points as placed from the
        /// structure library (the session does not read it).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        wires: Vec<replace::NewWire>,
        /// Old set → new set (none: removed), for the sets not kept as
        /// they are.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sets: Vec<replace::SetMove>,
        /// The old structure's attachment points matched to the new one's
        /// joints ([`ohl_line::links::match_points`]): each linked (the
        /// new structure carries it as its own point, linked so) or
        /// removed (listed).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        points: Vec<replace::PointMove>,
        /// Confirms the listed removals.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        confirm: bool,
    },
    /// Link attachment point `label` of typed structure `structure` to
    /// joint `joint` of its type at `offset` (structure axes, m): the
    /// Link tool; relinking a linked point is the same command. The point
    /// becomes the structure's own, at `position` — the joint as placed
    /// plus the offset, given by the caller
    /// ([`ohl_line::links::linked`]: the session does not read the
    /// structure library).
    LinkPoint {
        /// Structure id.
        structure: String,
        /// The attachment point's label.
        label: String,
        /// The joint's id.
        joint: String,
        /// From the joint to the point, structure axes, m.
        #[serde(default, skip_serializing_if = "is_zero_point")]
        offset: Point,
        /// Where the point is then, m.
        position: Point,
    },
    /// Unlink attachment point `label` of typed structure `structure`: it
    /// stays at `position`, its strings' loads left out of the structure's
    /// check (said NOT ON THE SAFE SIDE) until it is linked again.
    UnlinkPoint {
        /// Structure id.
        structure: String,
        /// The attachment point's label.
        label: String,
        /// Where it stays, m.
        position: Point,
    },
    /// Give several attachment points of typed structure `structure` their
    /// links at once (after its type changed: [`ohl_line::links`]), each
    /// replacing the structure's own point of its label.
    RelinkPoints {
        /// Structure id.
        structure: String,
        /// The points, linked (or unlinked) as they are to be.
        points: Vec<ohl_line::StructurePoint>,
    },
    /// Rename a structure, section or jumper (it keeps its place); what
    /// refers to a structure follows: section points, jumper ends, routes
    /// and alignment points tied to it.
    Rename {
        /// Kind (structure, section or jumper).
        kind: Kind,
        /// Id.
        id: String,
        /// New id.
        new_id: String,
    },
    /// Renumber a structure's wire point (one of its own) from set `set`
    /// to `new_set`; the sections and jumpers there follow.
    RenameAttachment {
        /// Structure id.
        structure: String,
        /// Set.
        set: u32,
        /// Projects written before: the phase.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phase: Option<u32>,
        /// New set.
        new_set: u32,
        /// Projects written before: the new phase.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new_phase: Option<u32>,
    },
    /// Relabel a point of a section's spans or of a jumper (`kind`:
    /// section or jumper, `id` its id); the spreads, spacers and taps
    /// naming it follow.
    RenamePoint {
        /// Section or jumper.
        kind: Kind,
        /// Its id.
        id: String,
        /// The point's label.
        label: String,
        /// Its new label.
        new_label: String,
    },
    /// Rename an electrical system; the sections given it follow.
    RenameSystem {
        /// System id.
        id: String,
        /// New id.
        new_id: String,
    },
    /// Replace the whole line by `line` (e.g. a saved project line made
    /// the working line again): objects not in it are deleted, the others
    /// put — one log entry, undone at once.
    ReplaceLine {
        /// The new line.
        line: Box<Line>,
    },
    /// Change points of the project's point cloud `cloud` ([`points`]):
    /// each point `from`, exactly as stored, becomes `to` (other
    /// coordinates, another class, withheld or restored), in its block of
    /// the cloud. Refused when a point is not there (changed since). The
    /// clouds belong to the project: every project line sees the change;
    /// it is logged and undone on the line it was made on. An action on
    /// more points is several in a [`Command::Batch`] ([`points::action`]).
    ChangePoints {
        /// The point cloud's name.
        cloud: String,
        /// The points changed, in order (at most [`points::MAX_POINTS`];
        /// written packed from [`points::packed::PACK_FROM`] points on).
        #[serde(with = "points::packed")]
        points: Vec<points::PointChange>,
    },
    /// Change survey points kept with the project's terrain surface
    /// `surface` ([`survey`], O37): each point at its place, exactly
    /// `from`, becomes `to` (other coordinates, another code, turned off
    /// or on); the surface's mesh is triangulated again from the points
    /// on. Refused when a point is not as `from` (changed since). The
    /// surfaces belong to the project: every project line sees the
    /// change; it is logged (only the points changed) and undone on the
    /// line it was made on.
    ChangeSurvey {
        /// The surface's name.
        surface: String,
        /// The points changed (at most [`survey::MAX_POINTS`]).
        points: Vec<survey::SurveyChange>,
    },
    /// Several commands applied together (all or none).
    Batch {
        /// The commands.
        commands: Vec<Command>,
    },
}

impl Command {
    /// Whether it changes points kept by the project (a point cloud's, a
    /// surface's survey): applied in the transaction of the log entry,
    /// beside the objects.
    pub(crate) fn changes_points(&self) -> bool {
        matches!(self, Self::ChangePoints { .. } | Self::ChangeSurvey { .. })
    }

    /// What it changes of the project's points: the point cloud or the
    /// surface (none: another command).
    pub(crate) fn points_changed(&self) -> Option<(Kind, String)> {
        match self {
            Self::ChangePoints { cloud, .. } => Some((Kind::PointCloud, cloud.clone())),
            Self::ChangeSurvey { surface, .. } => Some((Kind::Surface, surface.clone())),
            _ => None,
        }
    }
}

/// One entry of the operation log.
#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    /// Sequence number.
    pub seq: i64,
    /// UTC time.
    pub time: String,
    /// User.
    pub user: String,
    /// `do`, `undo`, `redo`, `rollback` or `import`.
    pub kind: String,
    /// The command as applied (puts and deletes).
    pub command: Command,
    /// Objects changed.
    pub objects: Vec<(Kind, String)>,
    /// Sections to recalculate.
    pub sections: Vec<String>,
    /// Entry this one reverses.
    pub undoes: Option<i64>,
    /// Entry that reversed this one.
    pub undone_by: Option<i64>,
    /// What the command was, in words (e.g. a structure deletion and what
    /// went with it).
    pub note: Option<String>,
    /// The project line it changed.
    pub line: String,
}

/// Points of the project's point clouds changed, by cloud.
pub(crate) type PointsChanged = Vec<(String, Vec<points::PointChange>)>;

/// Result of an applied command.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// Log sequence number.
    pub seq: i64,
    /// Objects changed.
    pub objects: Vec<(Kind, String)>,
    /// Sections to recalculate: changed sections and sections through
    /// changed structures (jumpers are recalculated on their own).
    pub sections: Vec<String>,
    /// Points of the project's point clouds changed (by cloud, as
    /// applied: an undo gives the changes back), [`Command::ChangePoints`].
    pub points: Vec<(String, Vec<points::PointChange>)>,
    /// Routes outside the user's working set whose results the command
    /// made out of date, in words ([`shared`]; none without a working
    /// set), and typed loads that no structure has any more with it
    /// ([`placed_files`]).
    pub notice: Option<String>,
    /// The command went the whole way (the line made again from every
    /// object: the import, a settings change, objects of older forms):
    /// the line may differ from before in more than [`Applied::objects`]
    /// (objects of older forms read into others), so a copy of the line
    /// kept beside the session (the desktop's, O42) is made again whole.
    /// False: applied in place, only those objects and the line's circuit
    /// starts changed.
    pub whole: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Meta {
    name: String,
    #[serde(default)]
    crs: String,
    /// Schema 5: the heights' vertical datum (left out when none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height_datum: Option<ohl_line::HeightDatum>,
    /// Projects before routes and alignments: the line's own alignment
    /// (made the alignment `main` when the project opens).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    alignment: Vec<ohl_line::OldPoint>,
    #[serde(default)]
    display: ohl_line::Display,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    systems: Vec<ohl_line::electrical::System>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    circuits: Vec<ohl_line::circuits::Circuit>,
    #[serde(
        default,
        skip_serializing_if = "ohl_line::condition::CreepStretch::is_empty"
    )]
    creep_stretch: ohl_line::condition::CreepStretch,
    #[serde(
        default,
        skip_serializing_if = "ohl_cables::BimetallicModel::is_default"
    )]
    bimetallic: ohl_cables::BimetallicModel,
    #[serde(default, skip_serializing_if = "ohl_line::SolverOptions::is_default")]
    solver: ohl_line::SolverOptions,
    #[serde(default, skip_serializing_if = "ohl_line::Defaults::is_default")]
    defaults: ohl_line::Defaults,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    circuit_starts: Vec<ohl_line::SectionPoint>,
    #[serde(default, skip_serializing_if = "ohl_line::StructureLoads::is_default")]
    structure_loads: ohl_line::StructureLoads,
    /// The structure groups (2026-11-15): their own settings row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    structure_groups: Vec<ohl_line::StructureGroup>,
    #[serde(
        default,
        skip_serializing_if = "ohl_line::electrical::ElectricalSettings::is_default"
    )]
    electrical: ohl_line::electrical::ElectricalSettings,
    /// The reference case of the structures and its state (plan of
    /// 2026-11-15, phase 5b): its own row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reference: Option<ohl_line::reference::StructureReference>,
}

impl Meta {
    /// The settings of `line`.
    fn of(line: &Line) -> Self {
        Self {
            name: line.name.clone(),
            crs: line.crs.clone(),
            height_datum: line.height_datum.clone(),
            alignment: line.alignment.clone(),
            display: line.display.clone(),
            systems: line.systems.clone(),
            circuits: line.circuits.clone(),
            creep_stretch: line.creep_stretch.clone(),
            bimetallic: line.bimetallic,
            solver: line.solver,
            defaults: line.defaults,
            circuit_starts: line.circuit_starts.clone(),
            structure_loads: line.structure_loads.clone(),
            structure_groups: line.structure_groups.clone(),
            electrical: line.electrical,
            reference: line.reference.clone(),
        }
    }
}

/// The line's settings in rows of their own (`meta` objects), so that
/// two users changing different settings do not overwrite each other and
/// undo one each: `line` (name, CRS, display) and one row per setting.
/// Projects written before kept them all in `line`: read as defaults
/// under the rows ([`meta_of`]), until the first change writes the rows.
const META_ROWS: [&str; 11] = [
    "systems",
    "circuits",
    "creep_stretch",
    "bimetallic",
    "solver",
    "defaults",
    "circuit_starts",
    "structure_loads",
    "electrical",
    "structure_groups",
    "reference",
];

/// The settings `meta` as rows: (id, value).
fn meta_rows(meta: &Meta) -> Vec<(String, Value)> {
    let Value::Object(mut all) = json(meta) else {
        unreachable!("settings are an object")
    };
    let mut out = Vec::new();
    for key in META_ROWS {
        all.remove(key);
        // Every row written, defaults too (a row overrides the old one).
        let v = match key {
            "systems" => json(&meta.systems),
            "circuits" => json(&meta.circuits),
            "creep_stretch" => json(&meta.creep_stretch),
            "bimetallic" => json(&meta.bimetallic),
            "solver" => json(&meta.solver),
            "defaults" => json(&meta.defaults),
            "circuit_starts" => json(&meta.circuit_starts),
            "electrical" => json(&meta.electrical),
            "structure_groups" => json(&meta.structure_groups),
            "reference" => json(&meta.reference),
            _ => json(&meta.structure_loads),
        };
        out.push((key.to_owned(), serde_json::json!({ key: v })));
    }
    out.insert(0, ("line".to_owned(), Value::Object(all)));
    out
}

/// The puts of the settings `meta`, every row (those unchanged are left
/// out when applied).
#[cfg(test)]
fn meta_puts(meta: &Meta) -> Command {
    Command::Batch {
        commands: meta_rows(meta)
            .into_iter()
            .map(|(id, value)| Command::Put {
                kind: Kind::Meta,
                id,
                value,
                ord: None,
            })
            .collect(),
    }
}

/// The settings kept in the `meta` rows of `objects`: `line` under the
/// others.
fn meta_of(objects: &BTreeMap<(Kind, String), Object>) -> Result<Option<Meta>, String> {
    let Some(base) = objects.get(&(Kind::Meta, "line".to_owned())) else {
        return Ok(None);
    };
    let Value::Object(mut all) = base.value.value() else {
        return Err("line settings: not an object".into());
    };
    for key in META_ROWS {
        if let Some(Value::Object(row)) = objects
            .get(&(Kind::Meta, key.to_owned()))
            .map(|o| o.value.value())
        {
            all.extend(row);
        }
    }
    serde_json::from_value(Value::Object(all))
        .map(Some)
        .map_err(|e| format!("line settings: {e}"))
}

/// The put of the settings row of the circuit starts.
fn starts_put(starts: &[ohl_line::SectionPoint]) -> Command {
    Command::Put {
        kind: Kind::Meta,
        id: "circuit_starts".into(),
        value: serde_json::json!({ "circuit_starts": starts }),
        ord: None,
    }
}

/// The puts of the settings rows that differ between `before` (the line
/// the change was made on) and `after`: a user's change of one setting
/// puts that row only, never another user's settings as they were.
pub fn line_settings_change(before: &Line, after: &Line) -> Command {
    let old = meta_rows(&Meta::of(before));
    Command::Batch {
        commands: meta_rows(&Meta::of(after))
            .into_iter()
            .zip(old)
            .filter(|((_, a), (_, b))| a != b)
            .map(|((id, value), _)| Command::Put {
                kind: Kind::Meta,
                id,
                value,
                ord: None,
            })
            .collect(),
    }
}

/// A change of circuits ([`ohl_line::circuits`]) as one command: the
/// settings rows that differ between `before` and `after` (the circuits
/// list) and the puts of the sections whose circuit differs (their
/// `circuit_name`). Refused when `after` has a circuit contradiction
/// `before` had not ([`Line::check_circuit_change`]).
pub fn line_circuits_change(before: &Line, after: &Line) -> Result<Command, String> {
    after.check_circuit_change(before)?;
    let mut commands = vec![line_settings_change(before, after)];
    for s in &after.sections {
        let old = before.sections.iter().find(|x| x.id == s.id);
        if old.is_some_and(|o| o.circuit_name != s.circuit_name) {
            commands.push(Command::Put {
                kind: Kind::Section,
                id: s.id.clone(),
                value: json(s),
                ord: None,
            });
        }
    }
    Ok(Command::Batch { commands })
}

/// One object of the model. Its JSON is kept as its compact text
/// ([`Json`], read into a tree when asked), shared (not copied) by the
/// lines and states holding it unchanged.
#[derive(Debug, Clone, PartialEq)]
struct Object {
    ord: i64,
    version: i64,
    value: Json,
}

/// An open project.
pub struct Session {
    /// The store the project is kept in ([`store`]; named `conn` as the
    /// SQLite connection it replaced, which this crate's tests still read
    /// it as).
    conn: Box<dyn Store>,
    /// Watching the points the command being applied changes (a long
    /// action run in the background: progress and Stop;
    /// [`Session::with_points_watch`]).
    points_watch: Option<points::Watch>,
    objects: BTreeMap<(Kind, String), Object>,
    line: Line,
    grid: Grid,
    spatial: BTreeMap<(Kind, String), spatial::Entry>,
    /// The project line the commands act on ([`lines`]).
    current: String,
    /// The other project lines' states.
    others: BTreeMap<String, lines::Other>,
    /// The last line renamed (from, to): a session working on it follows.
    renamed: Option<(String, String)>,
    /// While a unit of work runs ([`Session::unit`]): what to put back
    /// should it fail.
    unit: Option<UnitKept>,
    /// The reference index of `line` ([`ohl_line::index`]), made when
    /// first needed and kept up to date by the commands applied in place
    /// ([`in_place`]); none after the line was made again whole. Shared
    /// with a program holding the line resolved ([`Session::line_index_shared`]),
    /// copied before a change only while it holds it.
    index: Option<Arc<ohl_line::index::LineIndex>>,
    /// The index by place of `line` ([`places`]), made when first needed
    /// and kept up to date by the commands applied in place; none after
    /// the line was made again whole.
    places: Option<places::PlaceIndex>,
    /// A project line made ready away from the session, for the next
    /// [`Session::create_line`] ([`lines::PreparedLine`]).
    offered: Option<Box<lines::PreparedLine>>,
    /// What the last roll-back had to say ([`Session::said_of_roll_back`]).
    roll_back_said: Option<String>,
    /// What the last state brought back had to say ([`Session::told`]).
    told: Option<held_releases::Told>,
    /// The extents worked out by the whole scan (every object looked at,
    /// no place index): for the tests comparing both ways.
    whole_scan: bool,
    /// Every command the whole way (the line made again from its objects
    /// and validated whole), as before phase 3: for the tests comparing
    /// both ways.
    whole_only: bool,
    /// The wind sides of `line`'s sections, kept up to date by the
    /// commands applied in place ([`ohl_line::solve::Sides`]); none until
    /// needed, and after the line was made again whole.
    sides: Option<ohl_line::solve::Sides>,
    /// The working set, when the project file holds a part of a line
    /// ([`part`]).
    part: Option<BTreeSet<(Kind, String)>>,
    /// The users' working sets: the routes each edits ([`shared`]; empty:
    /// every route editable, as a project without them).
    working_sets: BTreeMap<String, BTreeSet<String>>,
    /// In a part: the objects of the whole line using its structures that
    /// it does not hold ([`shared::PART_USERS_KEY`]).
    part_users: BTreeMap<String, Vec<shared::User>>,
    /// In an offline working set: the objects its export held, read when
    /// first asked for ([`Session::made_here`]; none: not one).
    exported: std::sync::OnceLock<Option<BTreeSet<(Kind, String)>>>,
    /// The stale marks of the command being applied, written with its log
    /// entry ([`shared`]).
    shared_pending: std::sync::Mutex<Option<BTreeMap<String, String>>>,
    /// What the command being applied does to the routes, for the lists
    /// that name them, written with its log entry ([`routes_moved`]).
    routes_pending: std::sync::Mutex<Option<routes_moved::RoutesMoved>>,
    /// That of the last command applied, with its place in the log.
    routes_went: Option<(i64, routes_moved::RoutesMoved)>,
    /// While a merge runs: the routes it may bring that the line keeps
    /// library entries for ([`Session::same_routes_of`]).
    same_routes: Option<BTreeSet<String>>,
    /// The names of the releases the routes are pinned to, on a network
    /// ([`Session::set_release_names`]).
    release_names: revision_releases::Names,
    /// The library files the command being applied changes because the
    /// structure they are of is renamed or deleted ([`placed_files`]): who
    /// may do that may do this.
    files_following: BTreeSet<(Kind, String)>,
    /// Those of the last command applied, with its place in the log.
    files_followed: Option<(i64, BTreeSet<(Kind, String)>)>,
    /// The number the next log entry takes, when given
    /// ([`Session::set_next_seq`]).
    next_seq: std::sync::Mutex<Option<i64>>,
    /// The next import is logged with an empty command and inverse
    /// ([`EMPTY_COMMAND`]; a working set's replica, 2026-11-19): its
    /// objects are in the object rows only, not again in the log.
    lean_import: std::sync::atomic::AtomicBool,
    /// On a network (phase 7): where users' roles come from instead of the
    /// project's users ([`Session::set_role_source`]).
    role_source: Option<Arc<dyn RoleSource>>,
    /// The project lines made over a working set ([`shared::BranchScope`],
    /// phase 11).
    branch_scopes: BTreeMap<String, shared::BranchScope>,
    /// While a merge runs: the routes its changes are checked against by
    /// the rules of shared towers (`Some(None)`: none — changes made and
    /// checked elsewhere; `None`: the line's or the user's as usual).
    merge_routes: Option<Option<BTreeSet<String>>>,
    /// While a member of the branch over routes worked on applies a
    /// command: their grants on it (O17, R4; [`branch_rights`]).
    member_grants: Option<Vec<branch_rights::BranchGrantEntry>>,
    /// While a branch over routes is merged by group: per route, the
    /// branch's route revision, a second parent of the route's revision
    /// ([`route_branches`]).
    route_parents: Option<BTreeMap<String, String>>,
    /// While a network's server applies a command of a user directly on
    /// the main line (phase 12's first item): the routes that are that
    /// user's — the rules of shared towers check the command against them
    /// as against a working set ([`Session::with_command_routes`]).
    command_routes: Option<BTreeSet<String>>,
    /// While a merge through an approved review runs: a protected line's
    /// owners reviewed it.
    approved_merge: bool,
    /// Revisions written as split trees ([`trees`], phase 11): the
    /// store's choice ([`Store::split_trees`]; a project file: no).
    split: bool,
    /// Per project line, what its last tree kept to make the next one at
    /// the cost of what changed ([`trees::TreeIndex`]; split trees only).
    trees: std::sync::Mutex<std::collections::HashMap<String, trees::TreeIndex>>,
    /// Per project line, its route tries as the last change left them
    /// ([`route_histories::RouteTrees`]; session schema 8).
    route_trees: std::sync::Mutex<std::collections::HashMap<String, route_histories::RouteTrees>>,
    /// The time spent recording route histories, ms (measurements).
    route_ms: std::sync::Mutex<f64>,
    /// The pages of the branches over routes and the overlap index, kept
    /// between commands ([`branch_page`], R3).
    pages: std::sync::Mutex<branch_page::Pages>,
}

/// Where a session on a network takes its users' roles from (the
/// network's rights, [`rights::UserRights::model_role`]) instead of the
/// project's own users. The objects a command changes are decided by the
/// server after it ran ([`Session::atomically`]).
pub trait RoleSource: Send + Sync {
    /// The role of `user` (`None`: not a user of this model).
    fn role(&self, user: &str) -> Option<Role>;

    /// O17, R5: the rights on branches over routes are decided by the
    /// source's owner (a network's server, by the network's one function:
    /// who works on a branch, who changes its record, who approves a
    /// route's part, before the act runs) rather than by the project's
    /// grants on branches ([`branch_rights`]). `None`: the project's own
    /// rules. `Some(guarded)`: decided outside; `guarded` the routes whose
    /// part of a branch needs an approval before it is merged (built or
    /// protected; the model's own history, `""`, when any route is).
    fn branch_rules(&self) -> Option<std::collections::BTreeSet<String>> {
        None
    }
}

/// The command (and inverse) of an import logged without its objects: an
/// empty batch, as the network's import writes it (`ohl_store_pg`) and,
/// since 2026-11-19, a working set's replica
/// ([`Session::write_replica`]). An import cannot be undone, so nothing
/// reads its command back; the objects are the object rows.
pub const EMPTY_COMMAND: &str = r#"{"op":"batch","commands":[]}"#;

/// What a command of a unit of work replaced, to put back should the unit
/// fail: the line's whole state (a command applied the whole way), or the
/// journal of a command applied in place.
pub(crate) enum Kept {
    State(Box<lines::LineState>),
    Journal(in_place::Journal),
}

/// What a unit of work that succeeded replaced in memory
/// ([`Session::atomically_held`]), to put back should a larger unit of the
/// store it is part of fail ([`Session::put_back`]); dropped: nothing kept.
pub struct Held(UnitKept);

impl Held {
    /// Whether every command of the unit was applied in place (it can be
    /// put back from their journals; else the project is read again).
    pub fn in_place(&self) -> bool {
        self.0.indexed.is_empty()
            && self
                .0
                .replaced
                .iter()
                .all(|(_, k)| matches!(k, Kept::Journal(_)))
    }
}

/// What a unit of work keeps to undo itself in memory ([`Session::unit`]):
/// the states its commands replaced (moved here, not copied), oldest
/// first, and the lines whose spatial index it wrote to the file.
#[derive(Default)]
struct UnitKept {
    replaced: Vec<(String, Kept)>,
    indexed: Vec<String>,
    /// The working sets and the branches' routes, where a route renamed
    /// changed them.
    lists: Option<Box<Lists>>,
}

/// The working sets, and the routes of the branches over some.
type Lists = (
    BTreeMap<String, BTreeSet<String>>,
    BTreeMap<String, shared::BranchScope>,
);

/// A step written to the store as a whole or not at all, inside a
/// larger one or alone: a savepoint of the store (alone it is a
/// transaction; inside a [`Session::unit`] it is part of the unit's).
/// Left without [`Step::commit`], it is rolled back. It reads as the
/// store it writes to.
pub(crate) struct Step<'c> {
    store: &'c dyn Store,
    name: String,
    done: bool,
}

impl<'c> Step<'c> {
    pub(crate) fn begin(store: &'c dyn Store) -> Result<Self, SessionError> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let name = format!(
            "ohl_step_{}",
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        store.savepoint(&name)?;
        Ok(Self {
            store,
            name,
            done: false,
        })
    }

    pub(crate) fn commit(mut self) -> Result<(), SessionError> {
        self.store.release(&self.name)?;
        self.done = true;
        Ok(())
    }
}

impl<'c> std::ops::Deref for Step<'c> {
    type Target = dyn Store + 'c;

    fn deref(&self) -> &(dyn Store + 'c) {
        self.store
    }
}

impl Drop for Step<'_> {
    fn drop(&mut self) {
        if !self.done {
            let _ = self.store.roll_back_to(&self.name);
        }
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("objects", &self.objects.len())
            .finish_non_exhaustive()
    }
}

/// What follows object `id` of `kind` renamed `new_id` in `line`, as puts
/// into `out`: for a structure the section points, jumper ends and
/// clamps, the alignment points tied to it and the circuit starts on it;
/// for a section its spacers and the jumpers tapped on it; for a route
/// its alignments and the structures giving it; for an alignment point
/// its alignments; for a jumper the jumpers tapped on it. (The object
/// itself is put and deleted by the caller: the rename command, and a
/// merge keeping both of two objects made under one id.)
pub(crate) fn rename_references(
    line: &Line,
    kind: Kind,
    id: &str,
    new_id: &str,
    out: &mut Vec<Command>,
) -> Result<(), SessionError> {
    let (id, new_id) = (id.to_owned(), new_id.to_owned());
    match kind {
        Kind::Structure => {
            for sec in &line.sections {
                if sec.points.iter().any(|p| p.structure == id) {
                    let mut sec = sec.clone();
                    for p in &mut sec.points {
                        if p.structure == id {
                            p.structure = new_id.clone();
                        }
                    }
                    out.push(Command::Put {
                        kind: Kind::Section,
                        id: sec.id.clone(),
                        value: json(&sec),
                        ord: None,
                    });
                }
            }
            for j in &line.jumpers {
                let clamp_on =
                    |c: &ohl_line::JumperClamp| c.structure.as_deref() == Some(id.as_str());
                if j.points().any(|p| p.structure == id) || j.supports().iter().any(clamp_on) {
                    let mut j = j.clone();
                    for p in [&mut j.from, &mut j.to]
                        .into_iter()
                        .filter_map(ohl_line::JumperEnd::point_mut)
                    {
                        if p.structure == id {
                            p.structure = new_id.clone();
                        }
                    }
                    j.edit_supports(|cs| {
                        for c in cs.iter_mut().filter(|c| clamp_on(c)) {
                            c.structure = Some(new_id.clone());
                        }
                    });
                    out.push(Command::Put {
                        kind: Kind::Jumper,
                        id: j.id.clone(),
                        value: json(&j),
                        ord: None,
                    });
                }
            }
            for mut p in line
                .alignment_points
                .iter()
                .filter(|p| p.structure.as_deref() == Some(id.as_str()))
                .cloned()
            {
                p.structure = Some(new_id.clone());
                out.push(put(Kind::AlignmentPoint, &p.id.clone(), &p));
            }
            // The circuit starts on it.
            out.extend(starts_renamed_in(line, |p| {
                (p.structure == id).then(|| ohl_line::SectionPoint::new(new_id.clone(), p.set))
            }));
            // The structure groups picking it, the load cases' own lists
            // picking or excluding it (2026-11-15).
            if line
                .structure_groups
                .iter()
                .any(|g| g.structures.contains(&id) || g.excluded.contains(&id))
            {
                let mut after = line.clone();
                for g in &mut after.structure_groups {
                    for s in g.structures.iter_mut().chain(&mut g.excluded) {
                        if *s == id {
                            *s = new_id.clone();
                        }
                    }
                }
                // Its puts, not a batch: the rename's commands are
                // expanded one level only (a nested batch was refused).
                match line_settings_change(line, &after) {
                    Command::Batch { commands } => out.extend(commands),
                    c => out.push(c),
                }
            }
        }
        // A section renamed: its spacers follow.
        Kind::Section => {
            for s in &line.spacers {
                if s.a.section == id || s.b.section == id {
                    let mut s = s.clone();
                    for end in [&mut s.a, &mut s.b] {
                        if end.section == id {
                            end.section = new_id.clone();
                        }
                    }
                    out.push(put(Kind::Spacer, &s.id.clone(), &s));
                }
            }
            // And the jumpers hanging on taps on it.
            for j in &line.jumpers {
                let mut j = j.clone();
                let mut changed = false;
                for t in [&mut j.from, &mut j.to]
                    .into_iter()
                    .filter_map(ohl_line::JumperEnd::tap_mut)
                {
                    if let ohl_line::Tap::Span(r) = t
                        && r.section == id
                    {
                        r.section = new_id.clone();
                        changed = true;
                    }
                }
                if changed {
                    out.push(put(Kind::Jumper, &j.id.clone(), &j));
                }
            }
        }
        // A route renamed: its alignments and the structures
        // giving it follow.
        Kind::Route => {
            for a in &line.alignments {
                if a.route == id {
                    let mut a = a.clone();
                    a.route = new_id.clone();
                    out.push(put(Kind::Alignment, &a.id, &a));
                }
            }
            for st in &line.structures {
                if st.routes.contains(&id) {
                    let mut st = st.clone();
                    for r in st.routes.iter_mut().filter(|r| **r == id) {
                        *r = new_id.clone();
                    }
                    out.push(put(Kind::Structure, &st.id, &st));
                }
            }
        }
        Kind::Alignment => {}
        // A point renamed: its alignments follow.
        Kind::AlignmentPoint => {
            for a in &line.alignments {
                if a.points.contains(&id) {
                    let mut a = a.clone();
                    for p in a.points.iter_mut().filter(|p| **p == id) {
                        *p = new_id.clone();
                    }
                    out.push(put(Kind::Alignment, &a.id, &a));
                }
            }
        }
        // A jumper renamed: the jumpers hanging on taps on its
        // points follow.
        Kind::Jumper => {
            for j in &line.jumpers {
                let mut j = j.clone();
                let mut changed = false;
                for t in [&mut j.from, &mut j.to]
                    .into_iter()
                    .filter_map(ohl_line::JumperEnd::tap_mut)
                {
                    if let ohl_line::Tap::Jumper { jumper, .. } = t
                        && *jumper == id
                    {
                        *jumper = new_id.clone();
                        changed = true;
                    }
                }
                if changed {
                    out.push(put(Kind::Jumper, &j.id.clone(), &j));
                }
            }
        }
        Kind::Spacer => {}
        other => {
            return Err(refused(format!(
                "a {} is not renamed this way",
                other.as_str()
            )));
        }
    }
    Ok(())
}

/// The circuit starts of `line` with `rename` applied, as a put (none:
/// no start changes).
fn starts_renamed_in(
    line: &Line,
    rename: impl Fn(&ohl_line::SectionPoint) -> Option<ohl_line::SectionPoint>,
) -> Option<Command> {
    let mut meta = Meta::of(line);
    let mut changed = false;
    for p in &mut meta.circuit_starts {
        if let Some(new) = rename(p) {
            *p = new;
            changed = true;
        }
    }
    changed.then(|| starts_put(&meta.circuit_starts))
}

/// Structure `s` without its wire point of set `set` and the strings
/// holding it alone; a set its type gives stays out.
fn without_set(mut s: ohl_line::Structure, set: u32) -> ohl_line::Structure {
    remove_set(&mut s, set);
    if s.structure_type.is_some() && !s.omit_sets.contains(&set) {
        s.omit_sets.push(set);
    }
    s
}

/// Removes the structure's own wire point with set `set` and what hangs
/// only for it: its strings and the wire points without a set between them
/// (strings and points other wire points still need stay).
fn remove_set(s: &mut ohl_line::Structure, set: u32) {
    let Some(label) = s.wire_at_set(set).map(|w| w.label.clone()) else {
        return;
    };
    let c = s.component(&label);
    let others: Vec<u32> = c
        .wires
        .iter()
        .filter_map(|&i| s.wires[i].set)
        .filter(|&x| x != set)
        .collect();
    if others.is_empty() {
        let wires: Vec<String> = c.wires.iter().map(|&i| s.wires[i].label.clone()).collect();
        let strings: Vec<String> = c
            .strings
            .iter()
            .map(|&i| s.strings[i].label.clone())
            .collect();
        s.wires.retain(|w| !wires.contains(&w.label));
        s.strings.retain(|x| !strings.contains(&x.label));
    } else {
        // Shared (a TAK): only its wire point and the strings to it.
        s.wires.retain(|w| w.label != label);
        s.strings.retain(|x| x.wire != label);
    }
}

/// A point at the origin (an offset of none).
pub(crate) fn is_zero_point(p: &Point) -> bool {
    *p == [0.0; 3]
}

fn json<T: Serialize>(v: &T) -> Value {
    serde_json::to_value(v).expect("model objects serialise")
}

/// The put of object `kind`/`id`.
fn put<T: Serialize>(kind: Kind, id: &str, v: &T) -> Command {
    Command::Put {
        kind,
        id: id.to_owned(),
        value: json(v),
        ord: None,
    }
}

/// Whether object `kind`/`id`'s value gives that id (the settings kept as
/// objects: the id made of it, [`setting_objects::item_id`]; the settings
/// rows: any).
/// [`id_matches`] of a value kept: its `id` field read alone (a setting's
/// id from its tree).
pub(crate) fn id_matches_json(kind: Kind, id: &str, value: &Json) -> bool {
    #[derive(serde::Deserialize)]
    struct Id<'a> {
        #[serde(default, borrow)]
        id: Option<std::borrow::Cow<'a, str>>,
    }
    match kind {
        Kind::Meta => true,
        k if setting_objects::is_setting(k) => id_matches(k, id, &value.value()),
        _ => value
            .parse_in::<Id>()
            .is_ok_and(|v| v.id.as_deref() == Some(id)),
    }
}

pub(crate) fn id_matches(kind: Kind, id: &str, value: &Value) -> bool {
    match kind {
        Kind::Meta => true,
        k if setting_objects::is_setting(k) => {
            setting_objects::item_id(k, value).as_deref() == Some(id)
        }
        _ => value.get("id").and_then(Value::as_str) == Some(id),
    }
}

/// Objects of a line, in line order: the settings rows, the systems,
/// circuits, structure groups and circuit starts as objects (session
/// schema 7; as rows when an item has no id, [`setting_objects`]), then
/// the line's objects.
fn objects_of(line: &Line) -> Vec<(Kind, String, Value)> {
    let settings = setting_objects::objects_of_line(line);
    let mut out: Vec<(Kind, String, Value)> = meta_rows(&Meta::of(line))
        .into_iter()
        .filter(|(id, _)| {
            settings.is_none() || !setting_objects::SETTING_KINDS.iter().any(|(_, r)| r == id)
        })
        .map(|(id, v)| (Kind::Meta, id, v))
        .collect();
    out.extend(settings.unwrap_or_default());
    out.extend(
        line.routes
            .iter()
            .map(|r| (Kind::Route, r.id.clone(), json(r))),
    );
    out.extend(
        line.alignments
            .iter()
            .map(|a| (Kind::Alignment, a.id.clone(), json(a))),
    );
    out.extend(
        line.alignment_points
            .iter()
            .map(|p| (Kind::AlignmentPoint, p.id.clone(), json(p))),
    );
    out.extend(
        line.structures
            .iter()
            .map(|s| (Kind::Structure, s.id.clone(), json(s))),
    );
    out.extend(
        line.sections
            .iter()
            .map(|s| (Kind::Section, s.id.clone(), json(s))),
    );
    out.extend(
        line.jumpers
            .iter()
            .map(|j| (Kind::Jumper, j.id.clone(), json(j))),
    );
    out.extend(
        line.spacers
            .iter()
            .map(|s| (Kind::Spacer, s.id.clone(), json(s))),
    );
    out
}

/// The places among their kind of objects given in a new order, `was`
/// each one's place now (`None`: a new object): strictly increasing, as
/// few of them changed as that order allows. The longest run of objects
/// whose places are in order already keeps them; the others take places
/// between (one after the last kept: the end of its kind), and where two
/// kept places leave too little room between them (or none below the
/// first, places never going below 0) the later kept one gives its place
/// up and is placed again. A place is an order only: the gaps of objects
/// deleted stay (decided 2026-12-13: an import keeps the project's order
/// of the objects it keeps, new ones at the end).
pub(crate) fn places_kept(was: &[Option<i64>]) -> Vec<i64> {
    let n = was.len();
    let place = |i: usize| was[i].expect("a place");
    // The longest strictly increasing run of places (patience sorting):
    // `tails[l]`, the object ending the best run of length l + 1 found.
    let mut tails: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; n];
    for (i, w) in was.iter().enumerate() {
        let Some(p) = *w else { continue };
        let l = tails.partition_point(|&t| place(t) < p);
        if l > 0 {
            before[i] = Some(tails[l - 1]);
        }
        if l == tails.len() {
            tails.push(i);
        } else {
            tails[l] = i;
        }
    }
    let mut kept = vec![false; n];
    let mut at = tails.last().copied();
    while let Some(i) = at {
        kept[i] = true;
        at = before[i];
    }
    let mut out = vec![0; n];
    let mut lo: Option<i64> = None;
    let mut i = 0;
    while i < n {
        if kept[i] {
            out[i] = place(i);
            lo = Some(out[i]);
            i += 1;
            continue;
        }
        // The run of objects placed again [i, j), up to the next kept one
        // with room enough before it.
        let mut j = i;
        let hi = loop {
            while j < n && !kept[j] {
                j += 1;
            }
            let k = (j - i) as i64;
            let hi = (j < n).then(|| place(j));
            let room = match (lo, hi) {
                (_, None) => true,
                (Some(lo), Some(hi)) => hi - lo > k,
                (None, Some(hi)) => hi >= k,
            };
            if room {
                break hi;
            }
            kept[j] = false;
        };
        let k = (j - i) as i64;
        let first = match (lo, hi) {
            (Some(lo), _) => lo + 1,
            (None, Some(hi)) => hi - k,
            (None, None) => 0,
        };
        for (m, o) in out[i..j].iter_mut().enumerate() {
            *o = first + m as i64;
        }
        lo = Some(out[j - 1]);
        i = j;
    }
    out
}

/// Whether the wind sides of line `before` (and the route views kept with
/// them, [`ohl_line::solve::Sides`]) hold for `after`, the line a command
/// the whole way made of its objects (`changed`): it changed no route,
/// alignment, alignment point, structure or section — what the sides and
/// the views are made of — nor the older form of the alignment kept with
/// the settings (O17, C1's question 7). The views read nothing else of
/// the line (no jumper, spacer, setting or library file).
fn sides_kept_through(before: &Line, after: &Line, changed: &[(Kind, String)]) -> bool {
    changed.iter().all(|(kind, _)| match kind {
        Kind::Route | Kind::Alignment | Kind::AlignmentPoint | Kind::Structure | Kind::Section => {
            false
        }
        Kind::Meta => before.alignment == after.alignment,
        Kind::Jumper
        | Kind::Report
        | Kind::Spacer
        | Kind::Library
        | Kind::PointCloud
        | Kind::Surface
        | Kind::Annotation
        | Kind::System
        | Kind::Circuit
        | Kind::StructureGroup
        | Kind::CircuitStart => true,
    })
}

/// The line made of `objects`, validated. Routes in the form before
/// alignments (a value put back by undoing an older command) are read
/// into routes and alignments.
fn line_of(objects: &BTreeMap<(Kind, String), Object>) -> Result<Line, SessionError> {
    let line = unchecked_line_of(objects)?;
    line.validate().map_err(|e| refused(e.to_string()))?;
    Ok(line)
}

/// [`line_of`], not validated.
fn unchecked_line_of(objects: &BTreeMap<(Kind, String), Object>) -> Result<Line, SessionError> {
    let mut line = raw_line_of(objects)?;
    line.upgrade_routes();
    line.place_strings().map_err(|e| refused(e.to_string()))?;
    Ok(line)
}

/// Objects as written: kind, id, value.
type ObjectList = Vec<(Kind, String, Value)>;

/// Older projects: `objects` read into routes, alignments and alignment
/// points ([`Line::upgrade_routes`]) and their load case sets into
/// structure groups ([`Line::adopt_structure_groups`], 2026-11-15); `None`
/// when nothing changes.
/// `before_routes`: a project from before routes and alignments (its
/// routes were each their own alignment, or followed its structures, and
/// the line had its own alignment).
fn upgraded_objects(
    objects: &BTreeMap<(Kind, String), Object>,
    before_routes: bool,
) -> Result<Option<ObjectList>, SessionError> {
    if objects.is_empty() {
        return Ok(None);
    }
    let mut line = stored_line_of(objects)?;
    line.version = if before_routes {
        2
    } else {
        ohl_line::LINE_FILE_VERSION
    };
    let before = line.clone();
    line.upgrade_routes();
    // The load case sets of before 2026-11-15 as structure groups, kept so.
    line.adopt_structure_groups();
    if line == before {
        return Ok(None);
    }
    line.version = ohl_line::LINE_FILE_VERSION;
    Ok(Some(objects_of(&line)))
}

/// Upgrades the objects of project line `name` in place
/// ([`upgraded_objects`]) and writes what changed through `tx` — not a
/// logged edit. `base`: the base revision's objects of a line kept as
/// differences (`objects` its whole state, its rows laid over the base):
/// an object it changes becomes a row of its own, one it leaves out a
/// tombstone when the base holds it.
pub(crate) fn upgrade_line_objects(
    tx: &dyn Store,
    name: &str,
    objects: &mut BTreeMap<(Kind, String), Object>,
    base: Option<&BTreeMap<(Kind, String), Object>>,
    before_routes: bool,
) -> Result<(), SessionError> {
    let Some(new) = upgraded_objects(objects, before_routes)? else {
        return Ok(());
    };
    // Alignments and their points: in their order.
    let mut nth: BTreeMap<Kind, i64> = BTreeMap::new();
    let keys: BTreeSet<(Kind, String)> = new.iter().map(|(k, id, _)| (*k, id.clone())).collect();
    for (k, (kind, id, value)) in new.into_iter().enumerate() {
        let key = (kind, id.clone());
        let n = nth.entry(kind).or_default();
        let place = *n;
        *n += 1;
        let reorder = matches!(kind, Kind::Alignment | Kind::AlignmentPoint);
        let (ord, version) = match objects.get(&key) {
            Some(o) if o.value == value && (!reorder || o.ord == place) => continue,
            Some(o) => (if reorder { place } else { o.ord }, o.version + 1),
            None => (if reorder { place } else { k as i64 }, 1),
        };
        tx.replace_object(name, kind, &id, ord, version, &value.to_string())?;
        objects.insert(
            key,
            Object {
                ord,
                version,
                value: crate::Json::of(&value),
            },
        );
    }
    // Objects the upgrade left out (not the line's reports and library
    // files: kept with it, not part of the line).
    let gone: Vec<(Kind, String)> = objects
        .keys()
        .filter(|k| {
            !keys.contains(*k) && !matches!(k.0, Kind::Report | Kind::Library | Kind::Annotation)
        })
        .cloned()
        .collect();
    for (kind, id) in gone {
        if base.is_some_and(|b| b.contains_key(&(kind, id.clone()))) {
            tx.write_object(name, kind, &id, None)?;
        } else {
            tx.delete_object(name, kind, &id)?;
        }
        objects.remove(&(kind, id));
    }
    Ok(())
}

/// The line made of `objects`, not validated; the load case sets of
/// before 2026-11-15 read into structure groups
/// ([`Line::adopt_structure_groups`]: a value an undo puts back).
fn raw_line_of(objects: &BTreeMap<(Kind, String), Object>) -> Result<Line, SessionError> {
    let mut line = stored_line_of(objects)?;
    line.adopt_structure_groups();
    Ok(line)
}

/// The line made of `objects` as they are stored, not validated.
fn stored_line_of(objects: &BTreeMap<(Kind, String), Object>) -> Result<Line, SessionError> {
    let bad = |m: String| refused(m);
    let mut ordered: Vec<(&(Kind, String), &Object)> = objects.iter().collect();
    ordered.sort_by_key(|(k, o)| (k.0, o.ord));
    let meta = meta_of(objects)
        .map_err(bad)?
        .ok_or_else(|| bad("the project has no line".into()))?;
    let mut line = Line {
        route_libraries: Arc::new(route_libraries_from(&route_entries_of(objects))),
        alignments: Default::default(),
        alignment_points: Default::default(),
        format: ohl_line::LINE_FILE_FORMAT.to_owned(),
        version: ohl_line::LINE_FILE_VERSION,
        name: meta.name,
        crs: meta.crs,
        height_datum: meta.height_datum,
        alignment: meta.alignment,
        routes: vec![],
        structures: vec![],
        sections: vec![],
        jumpers: vec![],
        display: meta.display,
        systems: meta.systems,
        circuits: meta.circuits,
        creep_stretch: meta.creep_stretch,
        bimetallic: meta.bimetallic,
        solver: meta.solver,
        circuit_starts: meta.circuit_starts,
        structure_loads: meta.structure_loads,
        structure_groups: meta.structure_groups,
        electrical: meta.electrical,
        reference: meta.reference,
        feet_state: Default::default(),
        condition_cases: Default::default(),
        spacers: vec![],
        defaults: meta.defaults,
    };
    for ((kind, id), o) in ordered {
        let parse_err = |e: serde_json::Error| bad(format!("{} {id}: {e}", kind.as_str()));
        match kind {
            Kind::Meta => {}
            Kind::Route => line
                .routes
                .push(o.value.parse::<Route>().map_err(parse_err)?),
            Kind::Alignment => line
                .alignments
                .push(o.value.parse::<ohl_line::Alignment>().map_err(parse_err)?),
            Kind::AlignmentPoint => line.alignment_points.push(
                o.value
                    .parse::<ohl_line::AlignmentPoint>()
                    .map_err(parse_err)?,
            ),
            Kind::Structure => line
                .structures
                .push(o.value.parse::<Structure>().map_err(parse_err)?),
            Kind::Section => line
                .sections
                .push(o.value.parse::<Section>().map_err(parse_err)?),
            Kind::Jumper => line
                .jumpers
                .push(o.value.parse::<Jumper>().map_err(parse_err)?),
            // Kept with the line, not part of it.
            Kind::Report | Kind::Library | Kind::PointCloud | Kind::Surface | Kind::Annotation => {}
            Kind::Spacer => line
                .spacers
                .push(o.value.parse::<ohl_line::Spacer>().map_err(parse_err)?),
            // After their row's items (projects written before).
            Kind::System | Kind::Circuit | Kind::StructureGroup | Kind::CircuitStart => {
                setting_objects::append(&mut line, *kind, o.value.value()).map_err(parse_err)?
            }
        }
    }
    // Ids inside the JSON must match the object ids.
    for ((kind, id), o) in objects {
        if !id_matches_json(*kind, id, &o.value) {
            return Err(bad(format!(
                "{} {id}: its \"id\" field differs",
                kind.as_str()
            )));
        }
    }
    // Starts left by deletions before they followed them, spacers' bare
    // ends.
    line.read_older();
    Ok(line)
}

/// Sections to recalculate after `changed` objects, the line `lines[0]`
/// before and `lines[1]` after: the one rule of [`ohl_line::diff`] (the
/// sections that differ, through a structure that does, at a jumper's end,
/// joined by a spacer, read a line setting that does, or given the wind
/// from the other side); none when nothing of the line changed (a report,
/// a library file, points).
fn affected_sections(lines: [&Line; 2], changed: &[(Kind, String)]) -> Vec<String> {
    if changed.iter().all(|(k, _)| {
        matches!(
            k,
            Kind::Report | Kind::Library | Kind::PointCloud | Kind::Surface | Kind::Annotation
        )
    }) {
        return Vec::new();
    }
    let [a, b] = lines;
    ohl_line::diff::sections_to_solve_again(a, b)
        .into_iter()
        .collect()
}

/// Whether a setting's value is an absolute path of this computer (`/…`,
/// `~/…`, `C:\…`, `\\server\…`): not handed to others.
pub fn is_local_path(value: &str) -> bool {
    let b = value.as_bytes();
    value.starts_with('/')
        || value.starts_with("~/")
        || value.starts_with("\\\\")
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'\\' | b'/'))
}

impl Session {
    /// For measuring only, as [`Session::let_go_for_measuring`]: how many
    /// objects the session holds, and the bytes of their values written as
    /// compact JSON. Behind the feature `measure` (the benchmarks' only:
    /// the server and the command line cannot call it, code review
    /// 2026-12-20, C3).
    #[cfg(any(test, feature = "measure"))]
    #[doc(hidden)]
    pub fn objects_measured(&self) -> (usize, usize) {
        let text = self.objects.values().map(|o| o.value.len()).sum();
        (self.objects.len(), text)
    }

    /// For measuring only (the country's memory benchmark): lets go of
    /// part `what` of what the session holds in memory — `objects` (every
    /// object's stored value), `line` (the line made of them), `spatial`,
    /// `index`, `places`, `sides`, `others` (the other project lines'
    /// states), `kept` (the trees, route histories and branch pages kept
    /// between commands); false for another name. The session is of no
    /// use afterwards. Behind the feature `measure`, as
    /// [`Session::objects_measured`].
    #[cfg(any(test, feature = "measure"))]
    #[doc(hidden)]
    pub fn let_go_for_measuring(&mut self, what: &str) -> bool {
        match what {
            "objects" => self.objects = BTreeMap::new(),
            "line" => {
                let l = &mut self.line;
                (l.structures, l.sections, l.jumpers, l.spacers) =
                    (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                (l.routes, l.alignments, l.alignment_points) = (Vec::new(), Vec::new(), Vec::new());
            }
            "spatial" => self.spatial = BTreeMap::new(),
            "index" => self.index = None,
            "places" => self.places = None,
            "sides" => self.sides = None,
            "others" => self.others = BTreeMap::new(),
            "kept" => {
                *self.trees.lock().expect("trees") = Default::default();
                *self.route_trees.lock().expect("route trees") = Default::default();
                *self.pages.lock().expect("pages") = Default::default();
            }
            _ => return false,
        }
        true
    }

    /// Opens a project file (created if missing; an empty project has no
    /// line until [`Session::import`]).
    pub fn open(path: &Path) -> Result<Self, SessionError> {
        Self::open_store(Box::new(SqliteStore::open(path)?), path, true)
    }

    /// Opens an existing project file to read it only (decided 2026-11-15:
    /// commands that compute leave the file as it is): read-only
    /// (`SQLITE_OPEN_READ_ONLY`), no journal mode set, no table made, no
    /// upgrade written — its bytes and modification time stay as they
    /// were. A file no program has open (no `-wal` beside it) is read as
    /// immutable, so that no `-wal` or `-shm` file is made beside it; one
    /// open elsewhere is read through its write-ahead log, as a reader
    /// beside the program writing it. A file that needs something written
    /// to be read (an older build's, upgraded on opening) is copied into
    /// memory, all but its LiDAR points, and upgraded there, the file
    /// untouched ([`SqliteStore::copy_in_memory`]: points are read from the
    /// file, [`ohl_pointcloud::Store::open_read_only`]). A missing file is
    /// refused (never created). A command that writes fails on such a
    /// session ("attempt to write a readonly database"), or changes only
    /// the copy in memory.
    pub fn open_read_only(path: &Path) -> Result<Self, SessionError> {
        if !path.is_file() {
            return Err(SessionError::Store(format!(
                "{}: no such project file",
                path.display()
            )));
        }
        match Self::open_store(Box::new(SqliteStore::open_read_only(path)?), path, false) {
            Err(SessionError::Store(m)) if m.contains("readonly database") => {
                // Something to write before it can be read (an upgrade):
                // done on a copy in memory, without its points.
                Self::open_store(Box::new(SqliteStore::copy_in_memory(path)?), path, true)
            }
            other => other,
        }
    }

    /// Opens the project kept in `store`, any [`Store`] (a model of a
    /// country server's database, ADR-0013): as [`Session::open`] opens a
    /// project file — what the store needs made ([`Store::prepare`]), its
    /// objects read. `label` names it in messages.
    pub fn open_on(store: Box<dyn Store>, label: &str) -> Result<Self, SessionError> {
        Self::open_store(store, Path::new(label), true)
    }

    /// Opens the project kept in `conn` (the file at `path`): its tables
    /// made and upgraded ([`Store::prepare`]), its objects read.
    /// `writable`: false for a read-only store — anything that would
    /// write fails with the store's "readonly database" error
    /// ([`Session::open_read_only`]).
    fn open_store(conn: Box<dyn Store>, path: &Path, writable: bool) -> Result<Self, SessionError> {
        let grid = conn.prepare(path, writable)?;
        let mut by_line: BTreeMap<String, BTreeMap<(Kind, String), Object>> = BTreeMap::new();
        // Tombstones of lines kept as differences ([`lines`]).
        let mut gone: BTreeMap<String, BTreeSet<(Kind, String)>> = BTreeMap::new();
        // Their base's objects at a place of their own (`gone` = 2).
        let mut placed: lines::Places = BTreeMap::new();
        {
            let rows = conn.object_rows()?;
            // Their values read on every core (some 230 MB of text on a
            // country network: each read and written again,
            // [`Json::read`]).
            let mut values =
                json::read_all(rows.iter().map(|r| (r.gone == 0).then_some(&r.json))).into_iter();
            for row in rows {
                let value = values.next().expect("one per row");
                let store::ObjectRow {
                    line,
                    kind,
                    id,
                    ord,
                    version,
                    gone: gone_as,
                    ..
                } = row;
                if gone_as == 2 {
                    placed
                        .entry(line)
                        .or_default()
                        .insert((Kind::parse(&kind)?, id), (ord, version));
                    continue;
                }
                if gone_as == 1 {
                    gone.entry(line)
                        .or_default()
                        .insert((Kind::parse(&kind)?, id));
                    continue;
                }
                let value = value
                    .expect("read for a row kept")
                    .map_err(|e| SessionError::Store(e.to_string()))?;
                by_line.entry(line).or_default().insert(
                    (Kind::parse(&kind)?, id),
                    Object {
                        ord,
                        version,
                        value,
                    },
                );
            }
        }
        // Older projects: read into routes, alignments and alignment
        // points once (the objects rewritten in place; not a logged edit).
        let done = |key: &str| -> Result<bool, SessionError> { Ok(conn.meta(key)?.is_some()) };
        let before_routes = !done("routes_alignments")?;
        // `Some(before_routes)`: the objects still to be upgraded.
        let upgrade = (before_routes || !done("alignment_points")? || !done("structure_groups")?)
            .then_some(before_routes);
        if let Some(before_routes) = upgrade {
            let tx = Step::begin(&*conn)?;
            for (name, objects) in &mut by_line {
                // A line kept as differences holds only what it changed
                // (its rows alone are not a line): upgraded once laid
                // over its base ([`Session::load_lines`], 2026-11-21).
                if conn.line_base(name)?.is_some() {
                    continue;
                }
                upgrade_line_objects(&*tx, name, objects, None, before_routes)?;
            }
            tx.commit()?;
        }
        let mut session = Self {
            conn,
            points_watch: None,
            objects: BTreeMap::new(),
            line: lines::empty_line(),
            grid,
            spatial: BTreeMap::new(),
            current: versions::MAIN.to_owned(),
            others: BTreeMap::new(),
            renamed: None,
            unit: None,
            index: None,
            places: None,
            offered: None,
            roll_back_said: None,
            told: None,
            whole_scan: false,
            whole_only: false,
            sides: None,
            part: None,
            working_sets: BTreeMap::new(),
            part_users: BTreeMap::new(),
            exported: std::sync::OnceLock::new(),
            shared_pending: std::sync::Mutex::new(None),
            files_following: BTreeSet::new(),
            files_followed: None,
            routes_pending: std::sync::Mutex::new(None),
            routes_went: None,
            same_routes: None,
            release_names: Default::default(),
            next_seq: std::sync::Mutex::new(None),
            lean_import: std::sync::atomic::AtomicBool::new(false),
            role_source: None,
            branch_scopes: BTreeMap::new(),
            merge_routes: None,
            member_grants: None,
            route_parents: None,
            command_routes: None,
            approved_merge: false,
            split: false,
            trees: std::sync::Mutex::new(std::collections::HashMap::new()),
            route_trees: std::sync::Mutex::new(std::collections::HashMap::new()),
            route_ms: std::sync::Mutex::new(0.0),
            pages: std::sync::Mutex::new(branch_page::Pages::default()),
        };
        session.split = session.conn.split_trees();
        session.load_lines(by_line, gone, placed, upgrade)?;
        if upgrade.is_some() {
            // Marked done once every line, those kept as differences too,
            // is upgraded (an open failing before that upgrades again).
            session.conn.mark_object_upgrades_done()?;
        }
        session.read_part()?;
        session.read_shared()?;
        // The route histories of revisions without them (a project of
        // before session schema 8, session schema 8: derived once).
        session.sync_route_histories()?;
        // The reference index of the line worked on, made now: the first
        // edit then costs what it touches too.
        session.line_index();
        if !session.line.alignments.is_empty() {
            session.sides = Some(ohl_line::solve::Sides::of(&session.line));
        }
        Ok(session)
    }

    /// The current line.
    pub fn line(&self) -> &Line {
        &self.line
    }

    /// The store the project is kept in, to read it (a network's import
    /// reads the rows of a project file through it, ADR-0013). Changes
    /// go through commands, never through the store.
    pub fn store(&self) -> &dyn Store {
        &*self.conn
    }

    /// Every command the whole way (`true`: the line made again from its
    /// objects and validated whole, as before the commands were applied in
    /// place): for tests and measurements comparing both ways; the
    /// results are the same.
    #[doc(hidden)]
    pub fn set_whole_only(&mut self, whole: bool) {
        self.whole_only = whole;
    }

    /// Working sets' extents by the whole scan (`true`: every object
    /// looked at, every structure's routes worked out, no place index —
    /// as before the place index): for tests and measurements comparing
    /// both ways; the results are the same.
    #[doc(hidden)]
    pub fn set_whole_scan(&mut self, whole: bool) {
        self.whole_scan = whole;
    }

    /// Writes revisions as split trees (`true`) or flat ones
    /// ([`trees`]): the store decides when a session opens (a network's
    /// models split, a project file flat); for tests and measurements
    /// comparing both. Both kinds are always read.
    #[doc(hidden)]
    pub fn set_split_trees(&mut self, split: bool) {
        self.split = split;
    }

    /// Whether revisions are written as split trees ([`trees`]).
    pub fn split_trees(&self) -> bool {
        self.split
    }

    /// On a network (phase 7): the users' roles from `source` (the
    /// network's rights) instead of the project's users; `None`: the
    /// project's users again.
    pub fn set_role_source(&mut self, source: Option<Arc<dyn RoleSource>>) {
        self.role_source = source;
    }

    /// Runs `f` as one unit of work: what it writes and changes in memory
    /// stays, or — when it fails — nothing does (the store's savepoint
    /// rolled back, the line put back as it was). The network's server
    /// runs each command so, deciding its objects' rights after it ran.
    pub fn atomically<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, SessionError>,
    ) -> Result<T, SessionError> {
        self.unit(f)
    }

    /// [`Session::atomically`], giving on success what the unit replaced in
    /// memory: should the store's larger unit it is part of not be kept
    /// (the network server's commit failing), [`Session::put_back`] puts
    /// the session back as it was (O17, C3's question 17).
    pub fn atomically_held<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, SessionError>,
    ) -> Result<(T, Held), SessionError> {
        self.unit_holding(f)
    }

    /// Whether object `kind`/`id` exists in the line worked on (a library
    /// file by `kind/name`).
    pub fn has_object(&self, kind: Kind, id: &str) -> bool {
        self.objects.contains_key(&(kind, id.to_owned()))
    }

    /// Every object of the line worked on, by kind and id (line
    /// elements, settings, library files, reports, annotations).
    pub fn object_keys(&self) -> impl Iterator<Item = &(Kind, String)> {
        self.objects.keys()
    }

    /// The JSON of object `kind`/`id` of the line worked on, as kept.
    pub fn object_value(&self, kind: Kind, id: &str) -> Option<crate::Json> {
        self.objects
            .get(&(kind, id.to_owned()))
            .map(|o| o.value.clone())
    }

    /// The project's chunk grid.
    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// The spatial index entry of an object (bounds and home tile).
    pub fn spatial_entry(&self, kind: Kind, id: &str) -> Option<spatial::Entry> {
        self.spatial.get(&(kind, id.to_owned())).copied()
    }

    /// Objects whose plan bounds touch `area`, from the index in the
    /// project file (by tile ranges, without reading the objects).
    pub fn objects_in(
        &self,
        area: &Bounds,
    ) -> Result<Vec<(Kind, String, spatial::Entry)>, SessionError> {
        if !self.conn.spatial_kept(&self.current) {
            // A network's branch: its index in memory only.
            return Ok(self
                .spatial
                .iter()
                .filter(|(_, e)| {
                    e.bounds.max[0] >= area.min[0]
                        && e.bounds.min[0] <= area.max[0]
                        && e.bounds.max[1] >= area.min[1]
                        && e.bounds.min[1] <= area.max[1]
                })
                .map(|((k, id), e)| (*k, id.clone(), *e))
                .collect());
        }
        self.conn.spatial_query(&self.current, &self.grid, area)
    }

    /// Number of objects of each kind by home tile.
    pub fn home_tiles(&self) -> BTreeMap<Tile, BTreeMap<Kind, usize>> {
        let mut out: BTreeMap<Tile, BTreeMap<Kind, usize>> = BTreeMap::new();
        for ((kind, _), e) in &self.spatial {
            *out.entry(e.tile).or_default().entry(*kind).or_default() += 1;
        }
        out
    }

    /// Whether the project holds a line.
    pub fn has_line(&self) -> bool {
        !self.objects.is_empty()
    }

    /// Version of an object (0 if it does not exist).
    pub fn version(&self, kind: Kind, id: &str) -> i64 {
        self.objects
            .get(&(kind, id.to_owned()))
            .map_or(0, |o| o.version)
    }

    /// Adds or changes a user. The first user of a project may be added
    /// by anyone and becomes the reference admin; afterwards only admins
    /// manage users.
    pub fn set_user(&self, by: &str, name: &str, role: Role) -> Result<(), SessionError> {
        let users: i64 = self.conn.user_count()?;
        if users > 0 && self.role(by)? != Some(Role::Admin) {
            return Err(refused(format!("{by} is not an admin")));
        }
        let role = if users == 0 { Role::Admin } else { role };
        self.conn.put_user(name, role.as_str())
    }

    /// The library files kept with the current project line of one kind
    /// (e.g. `cables`, `structures`, `insulators`, `weather`): file name and
    /// text, by name.
    pub fn library_files(&self, kind: &str) -> Result<Vec<(String, String)>, SessionError> {
        // Only the library objects are looked at, and the kind is
        // compared before anything is copied: asked for each kind in
        // turn, every file's text was copied for each of them
        // (2026-11-10).
        let mut out: Vec<(String, String)> = self
            .objects
            .range((Kind::Library, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Library)
            .filter(|(_, o)| library_kind_of(&o.value).as_deref() == Some(kind))
            .filter_map(|(_, o)| library_entry_of(&o.value))
            .map(|(_, name, text)| (name, text))
            .collect();
        out.sort();
        Ok(out)
    }

    /// The texts of the library files of `kind` kept with the current
    /// project line ([`Session::library_files`]), by name, each shared
    /// with the session, not copied: what a library's items let go are read
    /// again from ([`ohl_structures::Library::light`]). Each stays the text
    /// it is when the file is changed or removed later.
    pub fn library_texts(&self, kind: &str) -> BTreeMap<String, LibraryText> {
        self.objects
            .range((Kind::Library, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Library)
            .filter(|(_, o)| library_kind_of(&o.value).as_deref() == Some(kind))
            .filter_map(|(_, o)| {
                let name = o.value.str_in("name")?.into_owned();
                o.value.str_in("text")?;
                safe_library_name(kind, &name).then(|| (name, LibraryText(o.value.clone())))
            })
            .collect()
    }

    /// Keeps library file `name` of `kind` with the current project line
    /// (replacing one of that name): a logged command, undone as any.
    pub fn put_library_file(
        &mut self,
        user: &str,
        kind: &str,
        name: &str,
        text: &str,
    ) -> Result<(), SessionError> {
        self.require(user, Role::Designer)?;
        self.check_library_edit(user)?;
        if kind.is_empty() || kind.contains('/') || !safe_file_name(name) {
            return Err(refused(format!(
                "library file \"{name}\" of \"{kind}\": bad name"
            )));
        }
        let id = library_id(kind, name);
        let value = library_value(kind, name, text);
        if self
            .objects
            .get(&(Kind::Library, id.clone()))
            .is_some_and(|o| o.value == value)
        {
            return Ok(());
        }
        self.apply(
            user,
            Command::Put {
                kind: Kind::Library,
                id,
                value,
                ord: None,
            },
        )?;
        Ok(())
    }

    /// The puts of library files changed by `user` (kind, name, text),
    /// for a command of several changes (one log entry, undone as one):
    /// checked as [`Session::put_library_file`] checks one (the role, the
    /// "library" edit grant, the names); files unchanged left out.
    pub fn library_puts(
        &self,
        user: &str,
        changes: &[(String, String, String)],
    ) -> Result<Vec<Command>, SessionError> {
        self.require(user, Role::Designer)?;
        self.check_library_edit(user)?;
        let mut out = Vec::new();
        for (kind, name, text) in changes {
            if kind.is_empty() || kind.contains('/') || !safe_file_name(name) {
                return Err(refused(format!(
                    "library file \"{name}\" of \"{kind}\": bad name"
                )));
            }
            let id = library_id(kind, name);
            let value = library_value(kind, name, text);
            if self
                .objects
                .get(&(Kind::Library, id.clone()))
                .is_none_or(|o| o.value != value)
            {
                out.push(Command::Put {
                    kind: Kind::Library,
                    id,
                    value,
                    ord: None,
                });
            }
        }
        Ok(out)
    }

    /// Keeps library files with the current project line as one log entry
    /// of kind `library` — what a program does on its own (files next to
    /// the project copied in when it opens, an older form converted):
    /// in the history, not undone by the user's Undo. Each change: kind,
    /// name and text (`None`: removed).
    pub fn keep_library_files(
        &mut self,
        user: &str,
        changes: &[(String, String, Option<String>)],
    ) -> Result<(), SessionError> {
        self.require(user, Role::Designer)?;
        self.check_library_edit(user)?;
        let mut commands = Vec::new();
        for (kind, name, text) in changes {
            if kind.is_empty() || kind.contains('/') || !safe_file_name(name) {
                return Err(refused(format!(
                    "library file \"{name}\" of \"{kind}\": bad name"
                )));
            }
            let id = library_id(kind, name);
            let current = self.objects.get(&(Kind::Library, id.clone()));
            match text {
                Some(t) => {
                    let value = library_value(kind, name, t);
                    if current.is_none_or(|o| o.value != value) {
                        commands.push(Command::Put {
                            kind: Kind::Library,
                            id,
                            value,
                            ord: None,
                        });
                    }
                }
                None if current.is_some() => commands.push(Command::Delete {
                    kind: Kind::Library,
                    id,
                    confirm: false,
                }),
                None => {}
            }
        }
        if commands.is_empty() {
            return Ok(());
        }
        self.apply_as(
            user,
            Command::Batch { commands },
            "library",
            None,
            false,
            true,
        )?;
        Ok(())
    }

    /// Removes library file `name` of `kind` from the current project
    /// line (a logged command).
    pub fn delete_library_file(
        &mut self,
        user: &str,
        kind: &str,
        name: &str,
    ) -> Result<(), SessionError> {
        self.require(user, Role::Designer)?;
        self.check_library_edit(user)?;
        let id = library_id(kind, name);
        if !self.objects.contains_key(&(Kind::Library, id.clone())) {
            return Ok(());
        }
        self.apply(
            user,
            Command::Delete {
                kind: Kind::Library,
                id,
                confirm: false,
            },
        )?;
        Ok(())
    }

    /// The library files kept with project line `line` of every kind:
    /// (kind, name, text), by kind and name.
    pub fn line_library_all(
        &self,
        line: &str,
    ) -> Result<Vec<(String, String, String)>, SessionError> {
        let objects = if line == self.current {
            &self.objects
        } else {
            &self.other(line)?.objects
        };
        let mut out: Vec<(String, String, String)> = objects
            .range((Kind::Library, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Library)
            .filter_map(|(_, o)| library_entry_of(&o.value))
            .collect();
        out.sort();
        Ok(out)
    }

    /// The entries of the routes' library sets that differ from the
    /// model's files, kept with the current project line (O17, C3's
    /// question 16; [`country::RouteEntry`]): each once, naming its
    /// routes, in the order of their ids.
    /// Those of a deleted route are left out, until it is back
    /// ([`Session::route_entries_kept`]).
    pub fn route_library_entries(&self) -> Vec<country::RouteEntry> {
        route_entries_of(&self.objects)
    }

    /// The library objects (files and routes' entries) as they are now, to
    /// tell later whether one changed ([`Session::holds_library`]).
    pub fn library_held(&self) -> LibraryHeld {
        LibraryHeld(
            (self.library_objects())
                .map(|(id, v)| (id.to_owned(), v.clone()))
                .collect(),
        )
    }

    /// Whether the library objects are those of `held`, whatever changed
    /// them meanwhile and back. No text is read where a value is the one
    /// shared then.
    pub fn holds_library(&self, held: &LibraryHeld) -> bool {
        let mut then = held.0.iter();
        self.library_objects().all(|(id, v)| {
            then.next()
                .is_some_and(|(was, w)| was == id && Json::same(w, v))
        }) && then.next().is_none()
    }

    fn library_objects(&self) -> impl Iterator<Item = (&str, &Json)> {
        self.objects
            .range((Kind::Library, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Library)
            .map(|((_, id), o)| (id.as_str(), &o.value))
    }

    /// [`Session::route_library_entries`] as they are kept: with those of
    /// routes deleted, which find them when they come back.
    pub fn route_entries_kept(&self) -> Vec<country::RouteEntry> {
        route_entries_kept_of(&self.objects)
    }

    /// The library files of `kind` the engine reads (O17, C3's question
    /// 16): the model's own ([`Session::library_files`]) and, for each
    /// entry of a route's library set of that kind, a file holding it
    /// under its qualified id ([`country::RouteEntry::engine_file`]) —
    /// the sections and structures of those routes are solved with it.
    pub fn engine_library_files(&self, kind: &str) -> Result<Vec<(String, String)>, SessionError> {
        let mut out = self.library_files(kind)?;
        for e in self.route_library_entries() {
            if e.kind == kind {
                out.push(e.engine_file().map_err(refused)?);
            }
        }
        out.sort();
        Ok(out)
    }

    /// The kinds and names of [`Session::engine_library_files`] of every
    /// kind, told by the objects' ids and the entries' routes: no text is
    /// read. Names that could leave their folder are left out, as there.
    pub fn engine_library_names(&self) -> Vec<(String, String)> {
        self.objects
            .range((Kind::Library, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Library)
            .filter(|((_, id), o)| {
                // (Kept for a deleted route: not read.)
                let there = |r: &Value| {
                    let r = r.as_str().unwrap_or_default().to_owned();
                    self.objects.contains_key(&(Kind::Route, r))
                };
                !country::is_route_entry_id(id)
                    || (o.value.get("routes"))
                        .is_some_and(|v| v.as_array().is_some_and(|v| v.iter().any(there)))
            })
            .filter_map(|((_, id), _)| country::engine_file_of(id))
            .filter(|(kind, name)| safe_library_name(kind, name))
            .collect()
    }

    /// **Update library pins** (country server, phase 9): the library
    /// files of the current project line changed to a release's (`changes`:
    /// kind, name, text — `None`: removed) as **one** log entry of kind
    /// `library_pins` with `note`, and the routes in `stale` marked out of
    /// date with their notice (route → what changed), as the shared
    /// towers' rule marks them ([`shared`]). Not undone by the user's Undo:
    /// the pin lives with the network, so the files go back by updating
    /// the pins again (to the release before). Checked as
    /// [`Session::put_library_file`] (the role, the "library" edit grant,
    /// the names). `None`: nothing to change.
    pub fn library_pins_update(
        &mut self,
        user: &str,
        changes: &[(String, String, Option<String>)],
        stale: &BTreeMap<String, String>,
        note: &str,
    ) -> Result<Option<Applied>, SessionError> {
        self.library_pins_update_with(user, changes, &[], stale, note)
    }

    /// [`Session::library_pins_update`] changing the routes' library
    /// entries too (O17, C3's question 16): `entries` — each route
    /// entry's object id with the entry after (`None`: removed) — in the
    /// same log entry.
    pub fn library_pins_update_with(
        &mut self,
        user: &str,
        changes: &[(String, String, Option<String>)],
        entries: &[(String, Option<country::RouteEntry>)],
        stale: &BTreeMap<String, String>,
        note: &str,
    ) -> Result<Option<Applied>, SessionError> {
        self.require(user, Role::Designer)?;
        self.check_library_edit(user)?;
        let mut commands = Vec::new();
        for (kind, name, text) in changes {
            if kind.is_empty() || kind.contains('/') || !safe_file_name(name) {
                return Err(refused(format!(
                    "library file \"{name}\" of \"{kind}\": bad name"
                )));
            }
            let id = library_id(kind, name);
            let current = self.objects.get(&(Kind::Library, id.clone()));
            match text {
                Some(t) => {
                    let value = library_value(kind, name, t);
                    if current.is_none_or(|o| o.value != value) {
                        commands.push(Command::Put {
                            kind: Kind::Library,
                            id,
                            value,
                            ord: None,
                        });
                    }
                }
                None if current.is_some() => commands.push(Command::Delete {
                    kind: Kind::Library,
                    id,
                    confirm: false,
                }),
                None => {}
            }
        }
        for (id, entry) in entries {
            if !country::is_route_entry_id(id) || entry.as_ref().is_some_and(|e| e.id() != *id) {
                return Err(refused(format!("route library entry \"{id}\": bad id")));
            }
            let current = self.objects.get(&(Kind::Library, id.clone()));
            match entry {
                Some(e) => {
                    let value = e.value();
                    if current.is_none_or(|o| o.value != value) {
                        commands.push(Command::Put {
                            kind: Kind::Library,
                            id: id.clone(),
                            value,
                            ord: None,
                        });
                    }
                }
                None if current.is_some() => commands.push(Command::Delete {
                    kind: Kind::Library,
                    id: id.clone(),
                    confirm: false,
                }),
                None => {}
            }
        }
        if commands.is_empty() {
            return Ok(None);
        }
        let mut prims = Vec::new();
        let mut notes = vec![note.to_owned()];
        self.primitives(Command::Batch { commands }, &mut prims, &mut notes, true)?;
        deleted_once(&mut prims);
        let routes: Vec<String> = stale.keys().cloned().collect();
        if !routes.is_empty() {
            notes.push(format!(
                "results out of date on route{} {}",
                if routes.len() == 1 { "" } else { "s" },
                routes.join(", ")
            ));
        }
        *self.shared_pending.lock().expect("not poisoned") =
            (!stale.is_empty()).then(|| stale.clone());
        let applied = self.apply_prims(
            user,
            prims,
            Some(notes.join("; ")),
            "library_pins",
            None,
            false,
            true,
        );
        self.shared_pending.lock().expect("not poisoned").take();
        applied.map(Some)
    }

    /// Writes a consistent copy of the project file to `path` (which must
    /// not exist): what a client joining a server receives. Takes about as
    /// long as reading the file.
    pub fn copy_to(&self, path: &Path) -> Result<(), SessionError> {
        self.conn.copy_to(path)
    }

    /// [`Session::copy_to`] for another computer: the settings that hold
    /// a path of this one (e.g. `app.weather`, the weather case file used
    /// last) keep only its file name (security review 2026-10-26, M5).
    pub fn copy_for_others(&self, path: &Path) -> Result<(), SessionError> {
        self.conn.copy_for_others(path)
    }

    /// The last log entry's sequence number (0: none).
    pub fn last_seq(&self) -> Result<i64, SessionError> {
        self.conn.last_seq()
    }

    /// Writes everything into the project file itself (no change is ever
    /// waiting: every command is stored as it is applied).
    pub fn checkpoint(&self) -> Result<(), SessionError> {
        self.conn.checkpoint()
    }

    /// A setting of the project kept for the applications (not part of the
    /// line, not logged), e.g. `app.weather` — the weather case file used.
    pub fn setting(&self, key: &str) -> Result<Option<String>, SessionError> {
        self.conn.meta(&format!("setting.{key}"))
    }

    /// Sets (or, with `None`, removes) a setting ([`Session::setting`]).
    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<(), SessionError> {
        let key = format!("setting.{key}");
        match value {
            Some(v) => self.conn.set_meta(&key, v),
            None => self.conn.delete_meta(&key),
        }
    }

    /// O17, R5: the routes needing an approval when the rights on
    /// branches over routes are decided outside ([`RoleSource::branch_rules`];
    /// `None`: by the project's own rules).
    pub fn branch_rules_outside(&self) -> Option<std::collections::BTreeSet<String>> {
        self.role_source.as_ref().and_then(|s| s.branch_rules())
    }

    /// A user's role (`None`: unknown user).
    pub fn role(&self, user: &str) -> Result<Option<Role>, SessionError> {
        if let Some(source) = &self.role_source {
            return Ok(source.role(user));
        }
        let r: Option<String> = self.conn.user_role(user)?;
        r.map(|r| Role::parse(&r)).transpose()
    }

    /// Users and roles.
    pub fn users(&self) -> Result<Vec<(String, Role)>, SessionError> {
        self.conn
            .users()?
            .into_iter()
            .map(|(n, role)| Ok((n, Role::parse(&role)?)))
            .collect()
    }

    /// Refuses unless `user` has at least the role `at_least`.
    pub fn require(&self, user: &str, at_least: Role) -> Result<(), SessionError> {
        match self.role(user)? {
            Some(r) if r >= at_least => Ok(()),
            Some(r) => Err(refused(format!(
                "{user} is a {} and may not do this ({} needed)",
                r.as_str(),
                at_least.as_str()
            ))),
            None => Err(refused(format!("unknown user {user}"))),
        }
    }

    /// Loads a line into an empty project, as user `user` (who becomes its
    /// admin if the project has no user yet).
    pub fn import(&mut self, line: &Line, user: &str) -> Result<Applied, SessionError> {
        if self.has_line() {
            return Err(refused("the project already holds a line"));
        }
        if self.users()?.is_empty() {
            self.set_user(user, user, Role::Admin)?;
        }
        self.require(user, Role::Designer)?;
        spatial::check_places(&spatial::object_bounds(line), |_| None)?;
        let commands = objects_of(line)
            .into_iter()
            .map(|(kind, id, value)| Command::Put {
                kind,
                id,
                value,
                ord: None,
            })
            .collect();
        self.apply_as(
            user,
            Command::Batch { commands },
            "import",
            None,
            true,
            false,
        )
    }

    /// The line as a line file.
    pub fn export(&self) -> Line {
        self.line.clone()
    }

    /// Applies a command of `user`.
    pub fn apply(&mut self, user: &str, command: Command) -> Result<Applied, SessionError> {
        self.require_to_apply(user, &command)?;
        refuse_route_entries(&command)?;
        self.check_line_write(user)?;
        self.check_part_command(&command)?;
        self.apply_as(user, command, "do", None, false, true)
    }

    /// A designer (or an admin) applies any command; a viewer only one
    /// that adds, changes or deletes annotations of their own — notes and
    /// kept measurements (decided 2026-11-14: a viewer may write notes).
    fn require_to_apply(&self, user: &str, command: &Command) -> Result<(), SessionError> {
        if self.role(user)? == Some(Role::Viewer) {
            let existing = |id: &str| {
                self.objects
                    .get(&(Kind::Annotation, id.to_owned()))
                    .map(|o| o.value.value())
            };
            if annotations::own_only(command, user, &existing) {
                return Ok(());
            }
        }
        self.require(user, Role::Designer)
    }

    /// The same for undoing or redoing `user`'s log entry `seq`: a viewer
    /// only an entry that changed annotations alone (theirs: a viewer's
    /// entries are of nothing else).
    fn require_to_reverse(&self, user: &str, seq: Option<i64>) -> Result<(), SessionError> {
        if self.role(user)? == Some(Role::Viewer)
            && let Some(seq) = seq
        {
            let objects: Option<String> = self.conn.entry_objects(seq)?;
            let changed: Vec<(Kind, String, i64)> = objects
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            if !changed.is_empty() && changed.iter().all(|(k, ..)| *k == Kind::Annotation) {
                return Ok(());
            }
        }
        self.require(user, Role::Designer)
    }

    /// Alignment `id` (`"line"`, the line's own alignment of older
    /// commands: `main`).
    fn alignment_of(&self, id: &str) -> Result<&ohl_line::Alignment, SessionError> {
        let id = if id == "line" { "main" } else { id };
        self.line
            .alignment_by_id(id)
            .ok_or_else(|| refused(format!("no alignment {id}")))
    }

    /// Point `index` of alignment `id`.
    fn point_of(&self, id: &str, index: usize) -> Result<ohl_line::AlignmentPoint, SessionError> {
        let a = self.alignment_of(id)?;
        let p = a.points.get(index).ok_or_else(|| {
            refused(format!(
                "alignment {} has no point {index} ({} points)",
                a.id,
                a.points.len()
            ))
        })?;
        self.line
            .alignment_point(p)
            .cloned()
            .ok_or_else(|| refused(format!("no alignment point {p}")))
    }

    /// The command setting the line's creep-stretch criteria (Criteria ›
    /// Creep-Stretch): one logged, undoable put of the line's settings.
    pub fn creep_stretch_command(
        &self,
        creep_stretch: ohl_line::condition::CreepStretch,
    ) -> Command {
        let mut line = self.line.clone();
        line.creep_stretch = creep_stretch;
        line_settings_change(&self.line, &line)
    }

    /// The command setting the line's bimetallic conductor model
    /// (Criteria › Bimetallic conductor model): one logged, undoable put of
    /// the line's settings.
    pub fn bimetallic_command(&self, bimetallic: ohl_cables::BimetallicModel) -> Command {
        let mut line = self.line.clone();
        line.bimetallic = bimetallic;
        line_settings_change(&self.line, &line)
    }

    /// The command setting the line's calculation options (Criteria ›
    /// Calculation options): one logged, undoable put of the line's
    /// settings.
    pub fn solver_command(&self, solver: ohl_line::SolverOptions) -> Command {
        let mut line = self.line.clone();
        line.solver = solver;
        line_settings_change(&self.line, &line)
    }

    /// The command setting the line's reference case of the structures and
    /// its solved state (Criteria › Calculation options, plan of
    /// 2026-11-15, phase 5b; none: as drawn): one logged, undoable put of
    /// its settings row (`reference`). The sections are solved again by
    /// the program once it has checked the state current.
    pub fn reference_command(
        &self,
        reference: Option<ohl_line::reference::StructureReference>,
    ) -> Command {
        let mut line = self.line.clone();
        line.reference = reference;
        line_settings_change(&self.line, &line)
    }

    /// The command setting the line's structure groups (Structures › Load
    /// cases per group, 2026-11-15: which load cases each structure takes):
    /// one logged, undoable put of their settings row
    /// (`structure_groups`); no section is solved again. A line still
    /// holding the load case sets of before 2026-11-15 (own sets, types'
    /// sets: read into groups in memory) has them emptied in the same
    /// command, so they are not read into groups again.
    pub fn structure_groups_command(&self, groups: Vec<ohl_line::StructureGroup>) -> Command {
        let mut line = self.line.clone();
        line.structure_groups = groups;
        let mut commands = vec![line_settings_change(&self.line, &line)];
        let stored = self
            .objects
            .iter()
            .filter(|((k, _), _)| *k == Kind::Structure)
            .filter_map(|(_, o)| o.value.parse::<Structure>().ok())
            .filter(|s| !s.load_cases.is_empty() || s.no_load_cases);
        for mut s in stored {
            s.load_cases.clear();
            s.no_load_cases = false;
            commands.push(Command::Put {
                kind: Kind::Structure,
                id: s.id.clone(),
                value: json(&s),
                ord: None,
            });
        }
        if let Ok(Some(meta)) = meta_of(&self.objects)
            && !meta.structure_loads.type_load_cases.is_empty()
        {
            let mut sl = meta.structure_loads;
            sl.type_load_cases.clear();
            commands.push(Command::Put {
                kind: Kind::Meta,
                id: "structure_loads".into(),
                value: serde_json::json!({ "structure_loads": sl }),
                ord: None,
            });
        }
        match commands.len() {
            1 => commands.remove(0),
            _ => Command::Batch { commands },
        }
    }

    /// The command setting the line's electrical settings (soil
    /// resistivity, earth return method, the wires' height in a span;
    /// Checks › Electrical › Line parameters): one logged, undoable put
    /// of its settings row (`electrical`); no section is solved again.
    pub fn electrical_command(
        &self,
        settings: ohl_line::electrical::ElectricalSettings,
    ) -> Command {
        let mut line = self.line.clone();
        line.electrical = settings;
        line_settings_change(&self.line, &line)
    }

    /// The alignment points tied to structure `id`.
    fn points_tied_to(&self, id: &str) -> Vec<ohl_line::AlignmentPoint> {
        self.line
            .alignment_points
            .iter()
            .filter(|p| p.structure.as_deref() == Some(id))
            .cloned()
            .collect()
    }

    /// Deleting alignment point `id`: the alignments it is on without it
    /// (their other points in order), then the point.
    fn delete_point(&self, id: &str, out: &mut Vec<Command>) {
        for a in &self.line.alignments {
            if a.points.iter().any(|p| p == id) {
                let mut a = a.clone();
                a.points.retain(|p| p != id);
                out.push(put(Kind::Alignment, &a.id, &a));
            }
        }
        out.push(Command::Delete {
            kind: Kind::AlignmentPoint,
            id: id.to_owned(),
            confirm: false,
        });
    }

    /// Expands commands into puts and deletes. `user`: a command given by
    /// a user (deletions cascade, with confirmation); otherwise a replayed
    /// inverse (applied as recorded).
    fn primitives(
        &self,
        command: Command,
        out: &mut Vec<Command>,
        notes: &mut Vec<String>,
        user: bool,
    ) -> Result<(), SessionError> {
        match command {
            Command::Put {
                kind: Kind::Library,
                ref id,
                ref value,
                ..
            } if !country::is_route_entry_id(id)
                && value
                    .get("kind")
                    .and_then(Value::as_str)
                    .zip(value.get("name").and_then(Value::as_str))
                    .is_none_or(|(k, n)| !safe_library_name(k, n)) =>
            {
                return Err(refused("a library file needs a kind and a plain file name"));
            }
            Command::Put {
                kind: Kind::PointCloud,
                ..
            } => {
                return Err(refused(
                    "a point cloud is not an object: its points change by change_points",
                ));
            }
            Command::Put {
                kind: Kind::Surface,
                ..
            } => {
                return Err(refused(
                    "a surface is not an object: its survey points change by change_survey",
                ));
            }
            // A settings row is read only as `{"ROW": …}` ([`meta_rows`]):
            // another value would be stored and never read (C1's bench put
            // the circuits as a bare list, 2026-12-10).
            Command::Put {
                kind: Kind::Meta,
                ref id,
                ref value,
                ..
            } if META_ROWS.contains(&id.as_str())
                && !value
                    .as_object()
                    .is_some_and(|o| o.contains_key(id.as_str())) =>
            {
                return Err(refused(format!(
                    "settings row \"{id}\": an object {{\"{id}\": …}}"
                )));
            }
            // A structure put by a user: its linked attachment points moved
            // stay on their joints, their offsets following the move (the
            // decision 2026-10-21; [`ohl_line::links::follow_moves`]).
            Command::Put {
                kind: Kind::Structure,
                ref id,
                ref value,
                ord,
            } if user => {
                let moved = self.line.structure(id).and_then(|old| {
                    let mut new: ohl_line::Structure =
                        serde_json::from_value(value.clone()).ok()?;
                    ohl_line::links::follow_moves(old, &mut new).then_some(new)
                });
                match moved {
                    Some(new) => out.push(Command::Put {
                        kind: Kind::Structure,
                        id: id.clone(),
                        value: json(&new),
                        ord,
                    }),
                    None => out.push(command),
                }
            }
            Command::Put { .. } => out.push(command),
            Command::ChangePoints {
                ref cloud,
                ref points,
            } => {
                points::check(cloud, points)?;
                out.push(command);
            }
            Command::ChangeSurvey {
                ref surface,
                ref points,
            } => {
                survey::check(surface, points)?;
                out.push(command);
            }
            Command::Delete { kind, id, confirm } => {
                if !user {
                    out.push(Command::Delete {
                        kind,
                        id,
                        confirm: false,
                    });
                    return Ok(());
                }
                let impact = self.deletion_impact(kind, &id)?;
                if impact.has_dependents() && !confirm {
                    return Err(SessionError::NeedsConfirmation(Box::new(impact)));
                }
                let del = |kind, id: &String| Command::Delete {
                    kind,
                    id: id.clone(),
                    confirm: false,
                };
                for j in &impact.jumpers {
                    out.push(del(Kind::Jumper, j));
                }
                for s in &impact.spacers {
                    out.push(del(Kind::Spacer, s));
                }
                for sec in &impact.sections {
                    out.push(del(Kind::Section, sec));
                }
                // An alignment point: taken off its alignments first.
                if kind == Kind::AlignmentPoint {
                    for a in &self.line.alignments {
                        if a.points.contains(&id) {
                            let mut a = a.clone();
                            a.points.retain(|p| *p != id);
                            out.push(put(Kind::Alignment, &a.id, &a));
                        }
                    }
                }
                for a in &impact.alignments_deleted {
                    out.push(del(Kind::Alignment, a));
                }
                // A route deleted: taken out of the structures that gave it.
                if kind == Kind::Route {
                    for s in &self.line.structures {
                        if impact.structures_changed.contains(&s.id) {
                            let mut s = s.clone();
                            s.routes.retain(|r| *r != id);
                            out.push(put(Kind::Structure, &s.id, &s));
                        }
                    }
                }
                // A structure deleted: the points tied to it detached.
                if kind == Kind::Structure {
                    for mut p in self.points_tied_to(&id) {
                        p.structure = None;
                        out.push(put(Kind::AlignmentPoint, &p.id.clone(), &p));
                    }
                }
                out.push(del(kind, &id));
                if impact.has_dependents() {
                    notes.push(impact.summary());
                } else {
                    notes.push(format!("delete {} {id}", kind.as_str()));
                }
            }
            Command::DeleteStructure { id, confirm } => self.primitives(
                Command::Delete {
                    kind: Kind::Structure,
                    id,
                    confirm,
                },
                out,
                notes,
                user,
            )?,
            Command::DeleteAttachment {
                structure,
                set,
                phase,
                confirm,
            } => {
                let set = phase.map_or(set, |p| ohl_line::assembly::set_from_v1(set, p));
                let impact = self.attachment_deletion(&structure, set)?;
                if user && impact.has_dependents() && !confirm {
                    return Err(SessionError::NeedsConfirmation(Box::new(impact)));
                }
                let del = |kind, id: &String| Command::Delete {
                    kind,
                    id: id.clone(),
                    confirm: false,
                };
                for j in &impact.jumpers {
                    out.push(del(Kind::Jumper, j));
                }
                for s in &impact.spacers {
                    out.push(del(Kind::Spacer, s));
                }
                for sec in &impact.sections {
                    out.push(del(Kind::Section, sec));
                }
                let s = self.line.structure(&structure);
                let s = without_set(s.expect("checked by the impact").clone(), set);
                out.push(Command::Put {
                    kind: Kind::Structure,
                    id: structure,
                    value: json(&s),
                    ord: None,
                });
                notes.push(impact.summary());
            }
            Command::LinkPoint {
                structure,
                label,
                joint,
                offset,
                position,
            } => {
                let old = self.own_point(&structure, &label)?;
                let point = ohl_line::StructurePoint {
                    description: old.map(|p| p.description).unwrap_or_default(),
                    label: label.clone(),
                    position,
                    joint: Some(joint),
                    offset,
                    unlinked: false,
                };
                out.push(self.with_points(&structure, vec![point])?);
                notes.push(format!("link attachment point {label} of {structure}"));
            }
            Command::UnlinkPoint {
                structure,
                label,
                position,
            } => {
                let old = self.own_point(&structure, &label)?;
                let point = ohl_line::StructurePoint {
                    description: old.map(|p| p.description).unwrap_or_default(),
                    label: label.clone(),
                    position,
                    joint: None,
                    offset: [0.0; 3],
                    unlinked: true,
                };
                out.push(self.with_points(&structure, vec![point])?);
                notes.push(format!("unlink attachment point {label} of {structure}"));
            }
            Command::RelinkPoints { structure, points } => {
                let labels: Vec<String> = points.iter().map(|p| p.label.clone()).collect();
                out.push(self.with_points(&structure, points)?);
                notes.push(format!(
                    "relink attachment points of {structure}: {}",
                    labels.join(", ")
                ));
            }
            Command::ReplaceStructure {
                id,
                structure,
                wires,
                sets,
                points,
                confirm,
            } => {
                let plan = self.replacement(&id, &structure, &wires, &sets, &points)?;
                if user && plan.impact.has_dependents() && !confirm {
                    return Err(SessionError::NeedsConfirmation(Box::new(plan.impact)));
                }
                self.replace_primitives(plan, out, notes);
            }
            Command::Rename { kind, id, new_id } => {
                let new_id = new_id.trim().to_owned();
                if new_id.is_empty() || new_id == id {
                    return Err(refused(format!("{} {id}: give a new id", kind.as_str())));
                }
                let old = self
                    .objects
                    .get(&(kind, id.clone()))
                    .ok_or_else(|| refused(format!("no {} {id}", kind.as_str())))?;
                if self.objects.contains_key(&(kind, new_id.clone())) {
                    return Err(refused(format!(
                        "{} {new_id} exists already",
                        kind.as_str()
                    )));
                }
                let mut value = old.value.value();
                value["id"] = Value::String(new_id.clone());
                out.push(Command::Put {
                    kind,
                    id: new_id.clone(),
                    value,
                    ord: Some(old.ord),
                });
                rename_references(&self.line, kind, &id, &new_id, out)?;
                out.push(Command::Delete {
                    kind,
                    id: id.clone(),
                    confirm: false,
                });
                notes.push(format!("rename {} {id} to {new_id}", kind.as_str()));
            }
            Command::RenameAttachment {
                structure,
                set,
                phase,
                new_set,
                new_phase,
            } => {
                let set = phase.map_or(set, |p| ohl_line::assembly::set_from_v1(set, p));
                let new_set =
                    new_phase.map_or(new_set, |p| ohl_line::assembly::set_from_v1(new_set, p));
                let mut s = self
                    .line
                    .structure(&structure)
                    .ok_or_else(|| refused(format!("no structure {structure}")))?
                    .clone();
                if set == new_set {
                    return Err(refused("give another set"));
                }
                if s.wire_at_set(new_set).is_some() {
                    return Err(refused(format!(
                        "{structure} has a wire point with set {new_set} already"
                    )));
                }
                let w = s
                    .wires
                    .iter_mut()
                    .find(|w| w.set == Some(set))
                    .ok_or_else(|| {
                        refused(format!(
                            "{structure} set {set} is not a wire point of its own (one of its type: change it first, it then becomes its own)"
                        ))
                    })?;
                w.set = Some(new_set);
                if s.structure_type.is_some() && !s.omit_sets.contains(&set) {
                    // The type's wire point of the old number stays out.
                    s.omit_sets.push(set);
                }
                out.push(Command::Put {
                    kind: Kind::Structure,
                    id: structure.clone(),
                    value: json(&s),
                    ord: None,
                });
                let old = ohl_line::SectionPoint::new(structure.clone(), set);
                let new = ohl_line::SectionPoint::new(structure.clone(), new_set);
                for sec in &self.line.sections {
                    if sec.points.contains(&old) {
                        let mut sec = sec.clone();
                        for p in &mut sec.points {
                            if *p == old {
                                *p = new.clone();
                            }
                        }
                        out.push(Command::Put {
                            kind: Kind::Section,
                            id: sec.id.clone(),
                            value: json(&sec),
                            ord: None,
                        });
                    }
                }
                for j in &self.line.jumpers {
                    if j.is_at(&old) {
                        let mut j = j.clone();
                        for p in [&mut j.from, &mut j.to]
                            .into_iter()
                            .filter_map(ohl_line::JumperEnd::point_mut)
                        {
                            if *p == old {
                                *p = new.clone();
                            }
                        }
                        out.push(Command::Put {
                            kind: Kind::Jumper,
                            id: j.id.clone(),
                            value: json(&j),
                            ord: None,
                        });
                    }
                }
                out.extend(self.starts_renamed(|p| (*p == old).then(|| new.clone())));
                notes.push(format!(
                    "renumber wire point {structure} set {set} to {new_set}"
                ));
            }
            Command::RenamePoint {
                kind,
                id,
                label,
                new_label,
            } => {
                if !matches!(kind, Kind::Section | Kind::Jumper) {
                    return Err(refused(format!(
                        "a {} has no points to relabel",
                        kind.as_str()
                    )));
                }
                let mut line = self.line.clone();
                line.relabel_point(kind == Kind::Jumper, &id, &label, &new_label)
                    .map_err(refused)?;
                // The objects that changed.
                for (a, b) in self.line.sections.iter().zip(&line.sections) {
                    if a != b {
                        out.push(put(Kind::Section, &b.id, b));
                    }
                }
                for (a, b) in self.line.jumpers.iter().zip(&line.jumpers) {
                    if a != b {
                        out.push(put(Kind::Jumper, &b.id, b));
                    }
                }
                for (a, b) in self.line.spacers.iter().zip(&line.spacers) {
                    if a != b {
                        out.push(put(Kind::Spacer, &b.id, b));
                    }
                }
                notes.push(format!(
                    "relabel point {label} of {} {id} to {}",
                    kind.as_str(),
                    new_label.trim()
                ));
            }
            Command::RenameSystem { id, new_id } => {
                let new_id = new_id.trim().to_owned();
                let mut systems = self.line.systems.clone();
                if new_id.is_empty() || systems.iter().any(|s| s.id == new_id) {
                    return Err(refused(format!("system {new_id}: empty or taken")));
                }
                systems
                    .iter_mut()
                    .find(|s| s.id == id)
                    .ok_or_else(|| refused(format!("no system {id}")))?
                    .id = new_id.clone();
                let mut line = self.line.clone();
                line.systems = systems;
                // The circuits of the system follow.
                for c in &mut line.circuits {
                    if c.system.as_deref() == Some(&id) {
                        c.system = Some(new_id.clone());
                    }
                }
                self.primitives(line_settings_change(&self.line, &line), out, notes, user)?;
                for sec in &self.line.sections {
                    if sec.system.as_deref() == Some(&id) {
                        let mut sec = sec.clone();
                        sec.system = Some(new_id.clone());
                        out.push(Command::Put {
                            kind: Kind::Section,
                            id: sec.id.clone(),
                            value: json(&sec),
                            ord: None,
                        });
                    }
                }
                notes.push(format!("rename system {id} to {new_id}"));
            }
            Command::ReplaceLine { line } => {
                let new = objects_of(&line);
                let keep: std::collections::BTreeSet<(Kind, String)> =
                    new.iter().map(|(k, id, _)| (*k, id.clone())).collect();
                for (k, id) in self.objects.keys() {
                    // The reports stay: they are not part of the line.
                    if !matches!(k, Kind::Report | Kind::Library | Kind::Annotation)
                        && !keep.contains(&(*k, id.clone()))
                    {
                        out.push(Command::Delete {
                            kind: *k,
                            id: id.clone(),
                            confirm: false,
                        });
                    }
                }
                // In the replacing line's order, each object keeping its
                // place among its kind where that order allows
                // ([`places_kept`]): an object only after one deleted or
                // before one added is not put again (an order-only change).
                let mut was: BTreeMap<Kind, Vec<Option<i64>>> = BTreeMap::new();
                for (kind, id, _) in &new {
                    let ord = self.objects.get(&(*kind, id.clone())).map(|o| o.ord);
                    was.entry(*kind).or_default().push(ord);
                }
                let mut places: BTreeMap<Kind, std::vec::IntoIter<i64>> = was
                    .into_iter()
                    .map(|(k, w)| (k, places_kept(&w).into_iter()))
                    .collect();
                for (kind, id, value) in new {
                    let place = places
                        .get_mut(&kind)
                        .and_then(Iterator::next)
                        .expect("a place per object");
                    if self
                        .objects
                        .get(&(kind, id.clone()))
                        .is_some_and(|o| o.value == value && o.ord == place)
                    {
                        continue;
                    }
                    out.push(Command::Put {
                        kind,
                        id,
                        value,
                        ord: Some(place),
                    });
                }
                notes.push(format!("replace the line by \"{}\"", line.name));
            }
            Command::Batch { commands } => {
                for c in commands {
                    self.primitives(c, out, notes, user)?;
                }
            }
            Command::MoveStructure { id, position } => {
                let s = self
                    .line
                    .structure(&id)
                    .ok_or_else(|| refused(format!("no structure {id}")))?;
                let moved = s.moved_to(position);
                out.push(Command::Put {
                    kind: Kind::Structure,
                    id: id.clone(),
                    value: json(&moved),
                    ord: None,
                });
                // Alignment points tied to it follow.
                for mut p in self.points_tied_to(&id) {
                    p.position = position;
                    out.push(put(Kind::AlignmentPoint, &p.id.clone(), &p));
                }
            }
            Command::SetWindFactor {
                section,
                spans: [first, last],
                factor,
            } => {
                let mut s = self
                    .line
                    .sections
                    .iter()
                    .find(|s| s.id == section)
                    .ok_or_else(|| refused(format!("no section {section}")))?
                    .clone();
                let n = s.points.len().saturating_sub(1);
                if first > last || last >= n {
                    return Err(refused(format!(
                        "section {section} has spans 1 to {n}: not {} to {}",
                        first + 1,
                        last + 1
                    )));
                }
                if !(factor.is_finite() && (0.0..=ohl_line::MAX_WIND_FACTOR).contains(&factor)) {
                    return Err(refused(format!(
                        "local wind factor {factor}: 0 to {}",
                        ohl_line::MAX_WIND_FACTOR
                    )));
                }
                s.set_wind_factor(first, last, factor);
                out.push(Command::Put {
                    kind: Kind::Section,
                    id: section,
                    value: json(&s),
                    ord: None,
                });
            }
            Command::SetStringing { section, stringing } => {
                let mut s = self
                    .line
                    .sections
                    .iter()
                    .find(|s| s.id == section)
                    .ok_or_else(|| refused(format!("no section {section}")))?
                    .clone();
                s.stringing = stringing;
                out.push(Command::Put {
                    kind: Kind::Section,
                    id: section,
                    value: json(&s),
                    ord: None,
                });
            }
            Command::MoveAlignmentPoint {
                route,
                index,
                position,
            } => {
                let mut p = self.point_of(&route, index)?;
                if let Some(s) = p.structure.take() {
                    notes.push(format!(
                        "alignment point {} detached from {s} and moved",
                        p.id
                    ));
                }
                p.position = position;
                out.push(put(Kind::AlignmentPoint, &p.id.clone(), &p));
            }
            Command::InsertAlignmentPoint {
                route,
                index,
                position,
                point,
            } => {
                let mut a = self.alignment_of(&route)?.clone();
                if index > a.points.len() {
                    return Err(refused(format!(
                        "alignment {} has {} points: cannot insert before {index}",
                        a.id,
                        a.points.len()
                    )));
                }
                let id = match point {
                    Some(id) => {
                        if self.line.alignment_point(&id).is_none() {
                            return Err(refused(format!("no alignment point {id}")));
                        }
                        if a.points.contains(&id) {
                            return Err(refused(format!(
                                "alignment {}: point {id} is on it already",
                                a.id
                            )));
                        }
                        id
                    }
                    None => {
                        let id = self.line.new_point_id();
                        let p = ohl_line::AlignmentPoint::free(&id, position);
                        out.push(put(Kind::AlignmentPoint, &id, &p));
                        id
                    }
                };
                a.points.insert(index, id);
                out.push(put(Kind::Alignment, &a.id.clone(), &a));
            }
            Command::RemoveAlignmentPoint { route, index } => {
                let p = self.point_of(&route, index)?;
                self.delete_point(&p.id, out);
            }
            Command::TieAlignmentPoint {
                route,
                index,
                structure,
            } => {
                let mut p = self.point_of(&route, index)?;
                let s = self
                    .line
                    .structure(&structure)
                    .ok_or_else(|| refused(format!("no structure {structure}")))?;
                // Its description stays.
                p.position = s.position;
                p.structure = Some(structure);
                out.push(put(Kind::AlignmentPoint, &p.id.clone(), &p));
            }
            Command::DetachAlignmentPoint { route, index } => {
                let mut p = self.point_of(&route, index)?;
                p.structure = None;
                out.push(put(Kind::AlignmentPoint, &p.id.clone(), &p));
            }
            Command::AlignUnderStructures { route } => {
                let mut a = self.alignment_of(&route)?.clone();
                let r = self
                    .line
                    .alignment_views()
                    .into_iter()
                    .find(|r| r.id == a.id)
                    .ok_or_else(|| refused(format!("no alignment {route}")))?;
                let points = self.line.alignment_under_structures(&r);
                if points.is_empty() {
                    return Err(refused(format!("alignment {}: no structure on it", a.id)));
                }
                for p in &points {
                    if self.line.alignment_point(&p.id) != Some(p) {
                        out.push(put(Kind::AlignmentPoint, &p.id, p));
                    }
                }
                let old =
                    std::mem::replace(&mut a.points, points.iter().map(|p| p.id.clone()).collect());
                out.push(put(Kind::Alignment, &a.id.clone(), &a));
                // Its old points on no other alignment.
                for p in old {
                    let elsewhere = self
                        .line
                        .alignments
                        .iter()
                        .any(|b| b.id != a.id && b.points.contains(&p));
                    if !elsewhere && !a.points.contains(&p) {
                        out.push(Command::Delete {
                            kind: Kind::AlignmentPoint,
                            id: p,
                            confirm: false,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// What the deletions of `command` take with them, whether confirmed or
    /// not: one for each that takes others, in their order; what `command`
    /// deletes by itself, and what one before takes, is not listed again
    /// (nothing is changed).
    pub fn deletions_impact(&self, command: &Command) -> Result<Vec<Impact>, SessionError> {
        fn flat<'a>(c: &'a Command, out: &mut Vec<&'a Command>) {
            match c {
                Command::Batch { commands } => commands.iter().for_each(|c| flat(c, out)),
                c => out.push(c),
            }
        }
        let mut steps = Vec::new();
        flat(command, &mut steps);
        let mut gone: std::collections::BTreeSet<(Kind, String)> = (steps.iter())
            .filter_map(|c| match c {
                Command::Delete { kind, id, .. } => Some((*kind, id.clone())),
                Command::DeleteStructure { id, .. } => Some((Kind::Structure, id.clone())),
                _ => None,
            })
            .collect();
        let mut out = Vec::new();
        for c in steps {
            let impact = match c {
                Command::Delete { kind, id, .. } => self.deletion_impact(*kind, id)?,
                Command::DeleteStructure { id, .. } => self.structure_deletion(id)?,
                Command::DeleteAttachment {
                    structure,
                    set,
                    phase,
                    ..
                } => {
                    let set = phase.map_or(*set, |p| ohl_line::assembly::set_from_v1(*set, p));
                    self.attachment_deletion(structure, set)?
                }
                _ => continue,
            };
            let impact = impact.without(&gone);
            gone.extend(impact.deleted());
            if impact.has_dependents() {
                out.push(impact);
            }
        }
        Ok(out)
    }

    /// What deleting object `kind`/`id` takes with it (nothing is
    /// changed).
    pub fn deletion_impact(&self, kind: Kind, id: &str) -> Result<Impact, SessionError> {
        let mut impact = Impact::new(kind, id);
        match kind {
            Kind::Meta => return Err(refused("the line settings cannot be deleted")),
            Kind::PointCloud => {
                return Err(refused(
                    "a point cloud is not deleted by a command (Terrain › point clouds)",
                ));
            }
            Kind::Surface => {
                return Err(refused(
                    "a surface is not deleted by a command (Terrain › Surfaces)",
                ));
            }
            Kind::Structure => return self.structure_deletion(id),
            Kind::Section => {
                let sec = self
                    .line
                    .sections
                    .iter()
                    .find(|s| s.id == id)
                    .ok_or_else(|| refused(format!("no section {id}")))?;
                let at_ends: Vec<String> = self
                    .line
                    .jumpers
                    .iter()
                    .filter(|j| j.points().any(|p| sec.points.contains(p)))
                    .map(|j| j.id.clone())
                    .collect();
                // With the jumpers hanging on taps on it (and on those).
                impact.jumpers = self.jumpers_hanging(&[id.to_owned()], &at_ends);
            }
            Kind::Route => {
                if !self.line.routes.iter().any(|r| r.id == id) {
                    return Err(refused(format!("no route {id}")));
                }
                let gone: Vec<&ohl_line::Alignment> = self
                    .line
                    .alignments
                    .iter()
                    .filter(|a| a.route == id)
                    .collect();
                impact.alignments_deleted = gone.iter().map(|a| a.id.clone()).collect();
                impact.structures_changed = self
                    .line
                    .structures
                    .iter()
                    .filter(|s| s.routes.iter().any(|r| r == id))
                    .map(|s| s.id.clone())
                    .collect();
            }
            Kind::Alignment => {
                // Its points stay (on no alignment, they wait for another).
                if self.line.alignment_by_id(id).is_none() {
                    return Err(refused(format!("no alignment {id}")));
                }
            }
            Kind::AlignmentPoint => {
                if self.line.alignment_point(id).is_none() {
                    return Err(refused(format!("no alignment point {id}")));
                }
                let on = self.line.point_alignments(id);
                if on.len() > 1 {
                    impact.alignments_changed = on;
                }
            }
            Kind::Jumper => {
                if !self.line.jumpers.iter().any(|j| j.id == id) {
                    return Err(refused(format!("no jumper {id}")));
                }
                // The jumpers hanging on taps on its points (and on those).
                impact.jumpers = self
                    .jumpers_hanging(&[], &[id.to_owned()])
                    .into_iter()
                    .filter(|j| j != id)
                    .collect();
            }
            Kind::Report
            | Kind::Spacer
            | Kind::Library
            | Kind::Annotation
            | Kind::System
            | Kind::Circuit
            | Kind::StructureGroup
            | Kind::CircuitStart => {
                if !self.objects.contains_key(&(kind, id.to_owned())) {
                    return Err(refused(format!("no {} {id}", kind.as_str())));
                }
            }
        }
        if kind == Kind::Section {
            impact.spacers = self.spacers_on(&[id.to_owned()]);
        }
        Ok(impact)
    }

    /// What deleting string `set`:`phase` of structure `id` takes with it
    /// (nothing is changed): the sections through it, the jumpers at it
    /// and at those sections' points.
    pub fn attachment_deletion(&self, id: &str, set: u32) -> Result<Impact, SessionError> {
        let s = self
            .line
            .structure(id)
            .ok_or_else(|| refused(format!("no structure {id}")))?;
        if s.wire_at_set(set).is_none() && s.structure_type.is_none() {
            return Err(refused(format!(
                "structure {id} has no wire point with set {set}"
            )));
        }
        let mut impact = Impact::new(Kind::Structure, id);
        impact.part = Some(format!("set {set}"));
        let point = ohl_line::SectionPoint::new(id, set);
        let sections: Vec<&ohl_line::Section> = self
            .line
            .sections
            .iter()
            .filter(|sec| sec.points.contains(&point))
            .collect();
        impact.sections = sections.iter().map(|sec| sec.id.clone()).collect();
        let at_ends: Vec<String> = self
            .line
            .jumpers
            .iter()
            .filter(|j| {
                j.points()
                    .any(|end| *end == point || sections.iter().any(|sec| sec.points.contains(end)))
            })
            .map(|j| j.id.clone())
            .collect();
        // With the jumpers hanging on taps on those sections (and on those).
        impact.jumpers = self.jumpers_hanging(&impact.sections, &at_ends);
        impact.spacers = self.spacers_on(&impact.sections);
        Ok(impact)
    }

    /// What deleting structure `id` takes with it (nothing is changed).
    pub fn structure_deletion(&self, id: &str) -> Result<Impact, SessionError> {
        let s = self
            .line
            .structure(id)
            .ok_or_else(|| refused(format!("no structure {id}")))?;
        let mut impact = Impact::new(Kind::Structure, id);
        impact.attachments = s
            .wires
            .iter()
            .map(|w| {
                let mut t = match w.set {
                    Some(set) => format!("set {set} {}", w.label),
                    None => w.label.clone(),
                };
                let strings: Vec<String> = s
                    .strings_to(&w.label)
                    .map(|x| match &x.insulator {
                        Some(i) => format!("{} from {} ({i})", x.label, x.top),
                        None => format!("{} from {}", x.label, x.top),
                    })
                    .collect();
                if !strings.is_empty() {
                    t.push_str(&format!(" [{}]", strings.join(", ")));
                }
                t
            })
            .collect();
        let sections: Vec<&ohl_line::Section> = self
            .line
            .sections
            .iter()
            .filter(|sec| sec.points.iter().any(|p| p.structure == id))
            .collect();
        impact.sections = sections.iter().map(|sec| sec.id.clone()).collect();
        // Jumpers at its attachments, and at points of the deleted sections.
        let at_ends: Vec<String> = self
            .line
            .jumpers
            .iter()
            .filter(|j| {
                j.points().any(|end| {
                    end.structure == id || sections.iter().any(|sec| sec.points.contains(end))
                }) || j.supports().iter().any(|c| c.structure_id(j) == id)
            })
            .map(|j| j.id.clone())
            .collect();
        // With the jumpers hanging on taps on those sections (and on those).
        impact.jumpers = self.jumpers_hanging(&impact.sections, &at_ends);
        impact.alignment_detached = self.points_tied_to(id).into_iter().map(|p| p.id).collect();
        impact.spacers = self.spacers_on(&impact.sections);
        Ok(impact)
    }

    /// `jumpers` and the jumpers hanging on taps on span points of
    /// `sections` or on their points, and so on — those hanging first
    /// (deleted before what they hang on).
    fn jumpers_hanging(&self, sections: &[String], jumpers: &[String]) -> Vec<String> {
        let mut out: Vec<String> = jumpers.to_vec();
        let mut k = 0;
        let hangs_on = |j: &ohl_line::Jumper, ids: &[String]| {
            j.taps().any(|t| match t {
                ohl_line::Tap::Span(r) => sections.contains(&r.section),
                ohl_line::Tap::Jumper { jumper, .. } => ids.contains(jumper),
            })
        };
        loop {
            let more: Vec<String> = self
                .line
                .jumpers
                .iter()
                .filter(|j| !out.contains(&j.id) && hangs_on(j, &out))
                .map(|j| j.id.clone())
                .collect();
            if more.is_empty() || k > self.line.jumpers.len() {
                break;
            }
            out.extend(more);
            k += 1;
        }
        // Those hanging first.
        out.reverse();
        out
    }

    /// The spacers on any of `sections`.
    fn spacers_on(&self, sections: &[String]) -> Vec<String> {
        self.line
            .spacers
            .iter()
            .filter(|s| sections.contains(&s.a.section) || sections.contains(&s.b.section))
            .map(|s| s.id.clone())
            .collect()
    }

    /// The circuit starts no longer a section's point after `prims` (a
    /// structure, a set or a section deleted, a section's points
    /// changed) taken out of the line's settings: out of the settings
    /// `prims` put, else by a put added.
    fn starts_follow(&self, prims: &mut Vec<Command>) {
        // No start and none put: nothing to follow (without reading every
        // section's points).
        let starts_given = prims.iter().any(
            |p| matches!(p, Command::Put { kind: Kind::Meta, id, .. } if id == "circuit_starts"),
        );
        if self.line.circuit_starts.is_empty() && !starts_given {
            return;
        }
        // Starts given as objects (session schema 7): as given (a start
        // left on no section's point is not read, [`Line::read_older`]).
        if prims.iter().any(|p| {
            matches!(
                p,
                Command::Put {
                    kind: Kind::CircuitStart,
                    ..
                } | Command::Delete {
                    kind: Kind::CircuitStart,
                    ..
                }
            )
        }) {
            return;
        }
        let mut sections: BTreeMap<String, Vec<ohl_line::SectionPoint>> = self
            .line
            .sections
            .iter()
            .map(|s| (s.id.clone(), s.points.clone()))
            .collect();
        let mut meta_at = None;
        for (k, p) in prims.iter().enumerate() {
            match p {
                Command::Put {
                    kind: Kind::Section,
                    id,
                    value,
                    ..
                } => {
                    if let Ok(s) = serde_json::from_value::<Section>(value.clone()) {
                        sections.insert(id.clone(), s.points);
                    }
                }
                Command::Delete {
                    kind: Kind::Section,
                    id,
                    ..
                } => {
                    sections.remove(id);
                }
                Command::Put {
                    kind: Kind::Meta,
                    id,
                    ..
                } if id == "circuit_starts" => meta_at = Some(k),
                _ => {}
            }
        }
        let on = |p: &ohl_line::SectionPoint| sections.values().any(|pts| pts.contains(p));
        let starts_of = |v: &Value| -> Vec<ohl_line::SectionPoint> {
            v.get("circuit_starts")
                .and_then(|x| serde_json::from_value(x.clone()).ok())
                .unwrap_or_default()
        };
        let mut starts = match meta_at {
            Some(k) => match &prims[k] {
                Command::Put { value, .. } => starts_of(value),
                _ => unreachable!("a put"),
            },
            None => self.line.circuit_starts.clone(),
        };
        let n = starts.len();
        starts.retain(on);
        if starts.len() == n {
            return;
        }
        let put = starts_put(&starts);
        match meta_at {
            Some(k) => prims[k] = put,
            None => prims.push(put),
        }
    }

    /// The put of the line's settings with the circuit starts renamed by
    /// `rename` (none when no start changes).
    fn starts_renamed(
        &self,
        rename: impl Fn(&ohl_line::SectionPoint) -> Option<ohl_line::SectionPoint>,
    ) -> Option<Command> {
        starts_renamed_in(&self.line, rename)
    }

    /// The command setting the project's default values (Criteria ›
    /// Default values): one logged, undoable put of the line's settings.
    pub fn defaults_command(&self, defaults: ohl_line::Defaults) -> Command {
        let mut line = self.line.clone();
        line.defaults = defaults;
        line_settings_change(&self.line, &line)
    }

    /// `command` with the routes following the model's locked parameters
    /// (O17, C3's question 13, decided 2026-12-10): for each parameter of
    /// `locked` (the network's locks, [`ohl_line::parameters::PARAMETER_NAMES`])
    /// whose settings row `command` puts, every route whose own set holds
    /// another value of it given the model's new one — in the same command
    /// (a network admin's change; else a designer's next change to such a
    /// route would be refused by the lock). `command` as it is when it
    /// puts none.
    pub fn with_locked_followed(&self, command: Command, locked: &BTreeSet<String>) -> Command {
        fn rows(c: &Command, locked: &BTreeSet<String>, out: &mut BTreeMap<String, Value>) {
            match c {
                Command::Put {
                    kind: Kind::Meta,
                    id,
                    value,
                    ..
                } if locked.contains(id) => {
                    if let Some(v) = value.get(id.as_str()) {
                        out.insert(id.clone(), v.clone());
                    }
                }
                Command::Batch { commands } => {
                    for c in commands {
                        rows(c, locked, out);
                    }
                }
                _ => {}
            }
        }
        let mut given = BTreeMap::new();
        rows(&command, locked, &mut given);
        if given.is_empty() {
            return command;
        }
        let mut commands = vec![command];
        for r in &self.line.routes {
            let Some(own) = &r.parameters else { continue };
            let Value::Object(mut fields) = json(own) else {
                continue;
            };
            for (name, v) in &given {
                fields.insert(name.clone(), v.clone());
            }
            let Ok(new) =
                serde_json::from_value::<ohl_line::parameters::Parameters>(Value::Object(fields))
            else {
                continue;
            };
            if new != *own {
                let mut route = r.clone();
                route.parameters = Some(new);
                commands.push(put(Kind::Route, &r.id, &route));
            }
        }
        Command::Batch { commands }
    }

    /// The command giving route `id` its own parameters (none: the line's;
    /// roadmap O17, the one country-wide model's C3): one logged, undoable
    /// put of the route — its history keeps them; its sections are solved
    /// again under them ([`ohl_line::parameters`]).
    pub fn route_parameters_command(
        &self,
        id: &str,
        parameters: Option<ohl_line::parameters::Parameters>,
    ) -> Result<Command, SessionError> {
        let mut route = self
            .line
            .routes
            .iter()
            .find(|r| r.id == id)
            .cloned()
            .ok_or_else(|| refused(format!("no route {id}")))?;
        route.parameters = parameters;
        Ok(Command::Put {
            kind: Kind::Route,
            id: id.to_owned(),
            value: json(&route),
            ord: None,
        })
    }

    /// Runs `f` as one unit of work: everything it writes to the file and
    /// changes in memory stays, or — when it fails — nothing does (a merge
    /// is a logged command, its note and a revision; a refusal or an error
    /// half-way must not leave the first without the last). In the file: a
    /// savepoint around the steps. In memory: the states the unit's
    /// commands replaced are kept as they are replaced (moved, nothing is
    /// copied) and put back on failure. A unit inside a unit is part of it.
    pub(crate) fn unit<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, SessionError>,
    ) -> Result<T, SessionError> {
        self.unit_holding(f).map(|(v, _)| v)
    }

    /// [`Session::unit`], giving on success what its commands replaced in
    /// memory ([`Held`]; empty for a unit inside a unit, which its outer
    /// unit keeps).
    fn unit_holding<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, SessionError>,
    ) -> Result<(T, Held), SessionError> {
        if self.unit.is_some() {
            return f(self).map(|v| (v, Held(UnitKept::default())));
        }
        self.conn.savepoint("ohl_unit")?;
        self.unit = Some(UnitKept::default());
        // A panic inside is rolled back like an error, then goes on: else
        // the store would stay in the unit's transaction, and what is
        // written after it would never be kept (the server goes on after a
        // panic of one request).
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)));
        let kept = self.unit.take().expect("set above");
        let out = out.map(|out| {
            out.and_then(|v| {
                self.conn.release("ohl_unit")?;
                Ok(v)
            })
        });
        let failed = match out {
            Ok(Ok(v)) => return Ok((v, Held(kept))),
            Ok(Err(e)) => Ok(e),
            Err(panic) => Err(panic),
        };
        {
            // (After a failed RELEASE the savepoint is still there.)
            let _ = self.conn.roll_back_to("ohl_unit");
            if let Some(lists) = kept.lists {
                (self.working_sets, self.branch_scopes) = *lists;
            }
            for (name, kept) in kept.replaced.into_iter().rev() {
                match kept {
                    Kept::State(state) => {
                        let state = *state;
                        if name == self.current {
                            self.objects = state.objects;
                            self.line = state.line;
                            self.spatial = state.spatial;
                            self.index = state.index;
                            self.places = state.places;
                            self.sides = None;
                        } else if let Some(other) = self.other_mut(&name) {
                            let indexed = other.indexed;
                            *other = lines::LineState { indexed, ..state };
                        }
                    }
                    Kept::Journal(j) => {
                        if name == self.current {
                            self.sides = None;
                            self.places = None;
                            in_place::revert(
                                &mut self.objects,
                                &mut self.line,
                                &mut self.index,
                                &mut self.spatial,
                                j,
                            );
                        } else if let Some(other) = self.other_mut(&name) {
                            other.places = None;
                            in_place::revert(
                                &mut other.objects,
                                &mut other.line,
                                &mut other.index,
                                &mut other.spatial,
                                j,
                            );
                        }
                    }
                }
            }
            // An index written by the unit is not in the file any more.
            for name in kept.indexed {
                if let Some(other) = self.other_mut(&name) {
                    other.indexed = false;
                }
            }
        }
        match failed {
            Ok(e) => Err(e),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    /// Puts back in memory what a unit of work that succeeded here but was
    /// not kept by the store it is part of (the network server's unit: its
    /// commit failed, and rolled back) changed (O17, C3's question 17,
    /// decided 2026-12-10): each command applied in place undone from its
    /// journal, newest first — the objects, the line, its reference and
    /// spatial indexes, the wind sides kept (brought back by the same
    /// update as an edit's) and the index by place — the same state as the
    /// project read again from the store, at the cost of what the unit
    /// changed. `Err(held)`, nothing changed: the unit holds a command
    /// applied the whole way, or wrote a line's spatial index to the store
    /// — the project is to be read again.
    pub fn put_back(&mut self, held: Held) -> Result<(), Held> {
        let kept = held.0;
        let journals_only = kept.indexed.is_empty()
            && kept.replaced.iter().all(|(name, k)| {
                matches!(k, Kept::Journal(_))
                    && (*name == self.current || self.others.contains_key(name))
            });
        if !journals_only {
            return Err(Held(kept));
        }
        if let Some(lists) = kept.lists {
            (self.working_sets, self.branch_scopes) = *lists;
        }
        for (name, kept) in kept.replaced.into_iter().rev() {
            let Kept::Journal(j) = kept else {
                unreachable!("checked above")
            };
            if name == self.current {
                self.put_back_journal(j);
            } else if let Some(other) = self.other_mut(&name) {
                other.places = None;
                in_place::revert(
                    &mut other.objects,
                    &mut other.line,
                    &mut other.index,
                    &mut other.spatial,
                    j,
                );
            }
        }
        Ok(())
    }

    /// Applies `command` (validated, atomic), logs it as `entry_kind`.
    /// `cascade`: a user's command (deletions take their dependents, after
    /// a confirmation); otherwise puts and deletes are applied as given.
    fn apply_as(
        &mut self,
        user: &str,
        command: Command,
        entry_kind: &str,
        undoes: Option<i64>,
        import: bool,
        cascade: bool,
    ) -> Result<Applied, SessionError> {
        // A member of the branch over routes worked on (O17, R4): by their
        // grants on it; a user who may not work on it refused.
        let member = if import || !matches!(entry_kind, "do" | "undo" | "redo" | "rollback") {
            None
        } else {
            self.member_grants_here(user)?
        };
        let applied = match member {
            None => self.apply_as_marked(user, command, entry_kind, undoes, import, cascade)?,
            Some(grants) => {
                self.apply_as_member(user, grants, command, entry_kind, undoes, cascade)?
            }
        };
        // The branch pages kept current (R3): the objects it changed marked.
        self.note_applied(&applied);
        Ok(applied)
    }

    /// [`Session::apply_as_marked`] for a member of the branch over routes
    /// worked on: the objects the command changes, their kinds, objects
    /// and areas decided by the member's grants as it runs; their routes
    /// before and after it — read from a trial taken back — on the routes
    /// of those grants (O17, R4).
    fn apply_as_member(
        &mut self,
        user: &str,
        grants: Vec<branch_rights::BranchGrantEntry>,
        command: Command,
        entry_kind: &str,
        undoes: Option<i64>,
        cascade: bool,
    ) -> Result<Applied, SessionError> {
        self.member_grants = Some(grants.clone());
        // The command's objects and their routes after it.
        type Seen = (Vec<(Kind, String)>, Vec<BTreeSet<String>>);
        let mut seen: Option<Seen> = None;
        // The place index and the wind sides kept as they are: a unit taken
        // back drops them (it put back the line they were made of), and
        // making them whole again costs far more than the command.
        let places = self.places.clone();
        let sides = self.sides.clone();
        let trial = self.unit(|s| {
            let a = s.apply_as_marked(user, command.clone(), entry_kind, undoes, false, cascade)?;
            let after = s.routes_now_of(&a.objects);
            seen = Some((a.objects, after));
            Err(refused("trial"))
        });
        if self.places.is_none() {
            self.places = places;
        }
        if self.sides.is_none() {
            self.sides = sides;
        }
        let out = match (trial, seen) {
            (_, Some((keys, after))) => {
                let before = self.routes_now_of(&keys);
                let routes: Vec<BTreeSet<String>> = before
                    .into_iter()
                    .zip(after)
                    .map(|(mut b, a)| {
                        b.extend(a);
                        b
                    })
                    .collect();
                self.check_member_routes(user, &grants, &keys, &routes)
                    .and_then(|()| {
                        self.apply_as_marked(user, command, entry_kind, undoes, false, cascade)
                    })
            }
            (Err(e), None) => Err(e),
            (Ok(()), None) => unreachable!("the trial is always taken back"),
        };
        self.member_grants = None;
        out
    }

    fn apply_as_marked(
        &mut self,
        user: &str,
        command: Command,
        entry_kind: &str,
        undoes: Option<i64>,
        import: bool,
        cascade: bool,
    ) -> Result<Applied, SessionError> {
        let mut prims = Vec::new();
        let mut notes = Vec::new();
        let steps = (cascade && !import).then(|| rights_renamed::Steps::of(&command));
        if cascade {
            self.primitives_one_id(command, &mut prims, &mut notes)?;
        } else {
            self.primitives(command, &mut prims, &mut notes, false)?;
        }
        let mut following = placed_files::Following::default();
        if cascade {
            deleted_once(&mut prims);
            self.starts_follow(&mut prims);
            self.check_part_objects(&prims)?;
            if let Some(steps) = &steps {
                following = self.placed_files_follow(steps, &mut prims);
            }
        } else if undoes.is_some() {
            following.keys = placed_files::files_with_their_structure(&prims);
        }
        // What belongs to a route follows it ([`routes_moved`]); an import
        // and the state after a log entry bring their own.
        let exact = entry_kind == "rollback" && undoes.is_none();
        let mut moved = match import {
            true => routes_moved::RoutesMoved::default(),
            false => self.routes_moved(steps.as_ref(), &prims),
        };
        moved.undoes = undoes;
        if let Some(seq) = undoes {
            self.only_as_then(&mut moved, seq, &prims)?;
        }
        if !exact {
            if let Some(same) = self.same_routes.as_ref().filter(|_| steps.is_none()) {
                moved.only_certain(same);
                moved.new = moved.came.difference(same).cloned().collect();
            }
            let (keys, said) = self.route_entries_follow(&moved, &mut prims);
            following.keys.extend(keys);
            // (A merge says it itself: [`held_releases`].)
            if let Some(said) = said {
                if steps.is_some() {
                    following.not_taken.push(said.clone());
                }
                following.notes.push(said);
            }
        }
        notes.extend(following.notes.iter().cloned());
        // The settings rows kept as objects (session schema 7).
        let mut prims = self.setting_objects(prims, cascade);
        // Settings rows unchanged are left out: a setting changed touches
        // its own row only ([`META_ROWS`]).
        let same = |c: &Command| {
            matches!(c, Command::Put { kind: Kind::Meta, id, value, .. }
                if self.objects.get(&(Kind::Meta, id.clone())).is_some_and(|o| o.value == *value))
        };
        if prims.iter().any(|c| !same(c)) {
            prims.retain(|c| !same(c));
        }
        if prims.is_empty() {
            return Err(refused("empty command"));
        }
        // Towers shared with routes outside the user's working set
        // ([`shared`]; nothing without one).
        let mut shared = if matches!(entry_kind, "do" | "undo" | "redo" | "rollback") {
            self.check_shared(user, &prims)?
        } else {
            None
        };
        // On a branch over a working set (phase 11) its changes reach the
        // other routes when it is merged: their stale marks come then.
        if self.merge_routes.is_none()
            && self.branch_scopes.contains_key(&self.current)
            && let Some(o) = &mut shared
        {
            o.notices.clear();
        }
        if let Some(n) = shared.as_ref().and_then(shared::Outcome::note) {
            notes.push(n);
        }
        let note = (!notes.is_empty()).then(|| notes.join("; "));
        *self.shared_pending.lock().expect("not poisoned") = shared
            .as_ref()
            .filter(|o| !o.notices.is_empty())
            .map(|o| o.notices.clone());
        // (A merge marks them itself: [`held_releases`].)
        if steps.is_some() && self.current == versions::MAIN && !moved.unsure.is_empty() {
            let mut marks = self.shared_pending.lock().expect("not poisoned");
            let marks = marks.get_or_insert_default();
            for to in self.unsure_kinds(&moved).into_keys() {
                marks
                    .entry(to)
                    .or_insert_with(|| held_releases::UNSURE.to_owned());
            }
        }
        self.files_following = following.keys;
        let lists = (moved.renames()).then(|| moved.clone());
        *self.routes_pending.lock().expect("not poisoned") = lists;
        let applied = self.apply_prims(user, prims, note, entry_kind, undoes, import, cascade);
        let followed = std::mem::take(&mut self.files_following);
        self.files_followed = applied.as_ref().ok().map(|a| (a.seq, followed));
        self.shared_pending.lock().expect("not poisoned").take();
        self.routes_pending.lock().expect("not poisoned").take();
        if let Ok(a) = &applied {
            self.route_lists_followed(&moved);
            self.routes_went = Some((a.seq, moved));
        }
        match (applied, shared) {
            (Ok(mut a), shared) => {
                let said: Vec<String> = (shared.as_ref().and_then(shared::Outcome::note))
                    .into_iter()
                    .chain(following.not_taken)
                    .collect();
                a.notice = (!said.is_empty()).then(|| said.join("; "));
                Ok(a)
            }
            (Err(e), Some(o)) => Err(o.decorate(e)),
            (Err(e), None) => Err(e),
        }
    }

    /// The library files the command logged as `seq` changed only because
    /// their structure was renamed, deleted or given back: decided with the
    /// structure, not as a change of the libraries (none for another
    /// command than the last).
    pub fn files_that_followed(&self, seq: i64) -> BTreeSet<(Kind, String)> {
        self.files_followed
            .as_ref()
            .filter(|(s, _)| *s == seq)
            .map(|(_, f)| f.clone())
            .unwrap_or_default()
    }

    /// What the command logged as `seq` did to the line's routes (none for
    /// another command than the last).
    pub fn routes_that_moved(&self, seq: i64) -> Option<&routes_moved::RoutesMoved> {
        (self.routes_went.as_ref())
            .filter(|(s, m)| *s == seq && !m.is_empty())
            .map(|(_, m)| m)
    }

    /// [`Session::apply_as`] once the command is expanded into puts and
    /// deletes (`prims`) and checked.
    #[allow(clippy::too_many_arguments)]
    fn apply_prims(
        &mut self,
        user: &str,
        prims: Vec<Command>,
        note: Option<String>,
        entry_kind: &str,
        undoes: Option<i64>,
        import: bool,
        cascade: bool,
    ) -> Result<Applied, SessionError> {
        // Points of the project's clouds and surveys: applied in the
        // transaction below.
        let (point_prims, mut prims): (Vec<Command>, Vec<Command>) =
            prims.into_iter().partition(Command::changes_points);
        // In place when it can (the same result: [`in_place`]).
        if !import
            && self.suits_in_place(&prims)
            && let Some(applied) = self.apply_in_place(
                user,
                prims.clone(),
                point_prims.clone(),
                entry_kind,
                undoes,
                cascade,
                note.clone(),
            )?
        {
            return Ok(applied);
        }
        // Apply to a copy, collect the inverse (in reverse order).
        let mut objects = self.objects.clone();
        let mut inverse = Vec::new();
        let mut changed: Vec<(Kind, String)> = Vec::new();
        let next_ord = in_place::next_ord;
        for p in &prims {
            match p {
                Command::Put {
                    kind,
                    id,
                    value,
                    ord: wanted,
                } => {
                    let key = (*kind, id.clone());
                    match objects.get_mut(&key) {
                        Some(o) => {
                            // A place given moves it among its kind (a
                            // revision checked out); the inverse moves it
                            // back.
                            let moved = wanted.filter(|w| *w != o.ord);
                            inverse.push(Command::Put {
                                kind: *kind,
                                id: id.clone(),
                                value: o.value.value(),
                                ord: moved.map(|_| o.ord),
                            });
                            o.value = crate::Json::of(value);
                            o.version += 1;
                            if let Some(w) = moved {
                                o.ord = w;
                            }
                        }
                        None => {
                            inverse.push(Command::Delete {
                                kind: *kind,
                                id: id.clone(),
                                confirm: false,
                            });
                            let ord = wanted.unwrap_or_else(|| next_ord(&objects, *kind));
                            objects.insert(
                                key,
                                Object {
                                    ord,
                                    version: 1,
                                    value: crate::Json::of(value),
                                },
                            );
                        }
                    }
                    changed.push((*kind, id.clone()));
                }
                Command::Delete { kind, id, .. } => {
                    let key = (*kind, id.clone());
                    let old = objects
                        .remove(&key)
                        .ok_or_else(|| refused(format!("no {} {id}", kind.as_str())))?;
                    // Re-created in its place by the inverse.
                    inverse.push(Command::Put {
                        kind: *kind,
                        id: id.clone(),
                        value: old.value.value(),
                        ord: Some(old.ord),
                    });
                    changed.push((*kind, id.clone()));
                }
                _ => unreachable!("expanded above"),
            }
        }
        inverse.reverse();
        // The line is checked when its objects change (a change of points
        // only leaves it as it is; a project may have none yet).
        let objects_changed = !changed.is_empty();
        for p in &point_prims {
            changed.extend(p.points_changed());
        }
        for (kind, id) in &changed {
            if *kind == Kind::Report
                && let Some(o) = objects.get(&(*kind, id.clone()))
            {
                reports::check_value(id, &o.value.value())?;
            }
            if *kind == Kind::Annotation
                && let Some(o) = objects.get(&(*kind, id.clone()))
            {
                annotations::check_value(id, &o.value.value())?;
            }
        }
        let line = if objects_changed {
            line_of(&objects)?
        } else {
            self.line.clone()
        };
        // Annotations attached to what the command deleted go with it, in
        // the same entry (decided 2026-10-25): one undo brings both back.
        if cascade && objects_changed {
            let gone = annotations::orphaned(
                objects
                    .iter()
                    .filter(|((k, _), _)| *k == Kind::Annotation)
                    .map(|((_, id), o)| (id, o.value.value()))
                    .collect::<Vec<_>>()
                    .iter()
                    .map(|(id, v)| (*id, v)),
                &line,
            );
            for id in gone {
                let key = (Kind::Annotation, id.clone());
                if let Some(old) = objects.remove(&key) {
                    inverse.insert(
                        0,
                        Command::Put {
                            kind: Kind::Annotation,
                            id: id.clone(),
                            value: old.value.value(),
                            ord: Some(old.ord),
                        },
                    );
                    prims.push(Command::Delete {
                        kind: Kind::Annotation,
                        id: id.clone(),
                        confirm: false,
                    });
                    changed.push(key);
                }
            }
        }
        changed.sort();
        changed.dedup();
        // Moved structures move their sections, jumpers and routes too:
        // the index is recomputed from the line, only differences written.
        // (Before the sections: working them out takes the spans' lengths.)
        let spatial = spatial::entries(&line, &self.grid);
        if spatial::places_checked(entry_kind) {
            spatial::check_places(spatial.iter().map(|(k, e)| (k, &e.bounds)), |k| {
                self.spatial.get(k).map(|e| e.bounds)
            })?;
        }
        let sections = if import {
            line.sections.iter().map(|s| s.id.clone()).collect()
        } else {
            affected_sections([&self.line, &line], &changed)
        };
        // Edit rights limited to kinds, objects or an area (admins: all);
        // changed points: where they were and where they go.
        if !import {
            let objects_only: Vec<(Kind, String)> = changed
                .iter()
                .filter(|(k, _)| !matches!(k, Kind::PointCloud | Kind::Surface))
                .cloned()
                .collect();
            let points = |l: &Line| -> BTreeMap<String, ohl_line::AlignmentPoint> {
                objects_only
                    .iter()
                    .filter(|(k, _)| *k == Kind::AlignmentPoint)
                    .filter_map(|(_, id)| Some((id.clone(), l.alignment_point(id)?.clone())))
                    .collect()
            };
            let (before, after) = (points(&self.line), points(&line));
            self.check_edit(
                user,
                &objects_only,
                &self.spatial,
                &spatial,
                Some((&before, &after)),
            )?;
            for p in &point_prims {
                // A survey has no area of its own yet: edit rights limited
                // to kinds, objects or an area do not reach it.
                if matches!(p, Command::ChangeSurvey { .. }) {
                    self.require_unrestricted(user)?;
                }
                if let Command::ChangePoints { cloud, points } = p {
                    let key = (Kind::PointCloud, cloud.clone());
                    let area: BTreeMap<(Kind, String), spatial::Entry> = self
                        .conn
                        .points_entry(&self.grid, cloud, points)
                        .map(|e| (key.clone(), e))
                        .into_iter()
                        .collect();
                    self.check_edit(user, &[key], &area, &area, None)?;
                }
            }
        }

        let (seq, points_changed) = self.persist(
            user,
            entry_kind,
            undoes,
            note,
            point_prims,
            prims,
            inverse,
            &changed,
            &objects,
            &sections,
            &self.spatial,
            &spatial,
        )?;
        // The state replaced: dropped, or kept (moved) by the unit of work
        // this command is part of, to put back should the unit fail.
        let replaced = lines::LineState {
            objects: std::mem::replace(&mut self.objects, objects),
            line: std::mem::replace(&mut self.line, line),
            spatial: std::mem::replace(&mut self.spatial, spatial),
            index: self.index.take(),
            places: self.places.take(),
            indexed: true,
        };
        // The wind sides kept (O17, C1's question 7, decided 2026-12-10):
        // kept as they are when the command changed nothing they are made
        // of (no route, alignment, alignment point, structure or section,
        // nor the older alignment of the settings — a circuit's settings
        // row, the library's files); otherwise made again here, so the
        // command's own time holds them and not the next edit's.
        if self.sides.is_some() {
            let kept = sides_kept_through(&replaced.line, &self.line, &changed);
            if !kept {
                self.sides = Some(ohl_line::solve::Sides::of(&self.line));
            }
            #[cfg(test)]
            in_place::SIDES_THROUGH.with(|c| c.borrow_mut()[usize::from(!kept)] += 1);
        }
        if let Some(kept) = &mut self.unit {
            kept.replaced
                .push((self.current.clone(), Kept::State(Box::new(replaced))));
        }
        Ok(Applied {
            seq,
            objects: changed,
            sections,
            points: points_changed,
            notice: None,
            whole: true,
        })
    }

    /// Writes a command atomically: the points changed (`point_prims`),
    /// the rows of the objects `changed` as `objects` holds them, the log
    /// entry (the command `prims` as applied, its `inverse`, the dirty
    /// `sections`) and the index entries that differ between `old` and
    /// `new`. Gives the entry's number and the points as changed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn persist(
        &self,
        user: &str,
        entry_kind: &str,
        undoes: Option<i64>,
        note: Option<String>,
        point_prims: Vec<Command>,
        mut prims: Vec<Command>,
        inverse: Vec<Command>,
        changed: &[(Kind, String)],
        objects: &BTreeMap<(Kind, String), Object>,
        sections: &[String],
        old: &BTreeMap<(Kind, String), spatial::Entry>,
        new: &BTreeMap<(Kind, String), spatial::Entry>,
    ) -> Result<(i64, PointsChanged), SessionError> {
        let tx = Step::begin(&*self.conn)?;
        let mut point_inverses = Vec::new();
        let mut points_changed = Vec::new();
        for p in point_prims {
            match p {
                Command::ChangePoints { cloud, points } => {
                    let (applied, back) =
                        tx.change_points(&cloud, &points, self.points_watch.as_ref())?;
                    points_changed.push((cloud.clone(), applied.clone()));
                    prims.push(Command::ChangePoints {
                        cloud: cloud.clone(),
                        points: applied,
                    });
                    point_inverses.push(Command::ChangePoints {
                        cloud,
                        points: back,
                    });
                }
                Command::ChangeSurvey { surface, points } => {
                    let (applied, back) = survey::apply(&*tx, &surface, &points)?;
                    prims.push(Command::ChangeSurvey {
                        surface: surface.clone(),
                        points: applied,
                    });
                    point_inverses.push(Command::ChangeSurvey {
                        surface,
                        points: back,
                    });
                }
                _ => {}
            }
        }
        // Undone newest first, before the objects (they do not depend on
        // each other).
        point_inverses.reverse();
        point_inverses.extend(inverse);
        let inverse = point_inverses;
        // A line kept as differences from a revision keeps a tombstone
        // for an object deleted ([`lines`]).
        let based = tx.line_base(&self.current)?.is_some();
        for (kind, id) in changed {
            if matches!(kind, Kind::PointCloud | Kind::Surface) {
                continue;
            }
            match objects.get(&(*kind, id.clone())) {
                Some(o) => lines::write_row(&*tx, &self.current, *kind, id, Some(o))?,
                None if based => lines::write_row(&*tx, &self.current, *kind, id, None)?,
                None => tx.delete_object(&self.current, *kind, id)?,
            }
        }
        let applied = Command::Batch { commands: prims };
        let inverse = Command::Batch { commands: inverse };
        // An import logged lean (a working set's replica): its objects are
        // the rows written above, not again in the log entry.
        let lean = entry_kind == "import"
            && self
                .lean_import
                .swap(false, std::sync::atomic::Ordering::SeqCst);
        let text = |c: &Command| {
            if lean {
                EMPTY_COMMAND.to_owned()
            } else {
                serde_json::to_string(c).expect("serialises")
            }
        };
        // Versions after the change, to detect later edits by others.
        let after: Vec<(Kind, String, i64)> = changed
            .iter()
            .map(|(k, id)| {
                (
                    *k,
                    id.clone(),
                    objects.get(&(*k, id.clone())).map_or(0, |o| o.version),
                )
            })
            .collect();
        let seq = tx.append_entry(&store::NewEntry {
            user,
            kind: entry_kind,
            command: text(&applied),
            inverse: text(&inverse),
            objects: serde_json::to_string(&after).expect("serialises"),
            sections: serde_json::to_string(&sections).expect("serialises"),
            undoes,
            note,
            line: &self.current,
            seq: self.next_seq.lock().expect("not poisoned").take(),
        })?;
        if let Some(u) = undoes {
            tx.mark_undone(u, seq)?;
        }
        // Routes outside the user's working set made out of date
        // ([`shared`]).
        let pending = self.shared_pending.lock().expect("not poisoned").take();
        if let Some(notices) = pending {
            Self::write_stale(&*tx, seq, user, &notices)?;
        }
        let moved = self.routes_pending.lock().expect("not poisoned").take();
        if let Some(moved) = moved {
            self.route_lists_follow(&*tx, &moved)?;
        }
        tx.spatial_write_diff(&self.current, old, new)?;
        tx.commit()?;
        Ok((seq, points_changed))
    }

    /// The operation log, oldest first.
    pub fn log(&self) -> Result<Vec<LogEntry>, SessionError> {
        let rows = self.conn.entries()?;
        let store = |e: serde_json::Error| SessionError::Store(e.to_string());
        rows.into_iter()
            .map(|r| {
                let (
                    seq,
                    time,
                    user,
                    kind,
                    command,
                    _,
                    objects,
                    sections,
                    undoes,
                    undone_by,
                    note,
                    line,
                ) = r;
                let objects: Vec<(Kind, String, i64)> =
                    serde_json::from_str(&objects).map_err(store)?;
                Ok(LogEntry {
                    seq,
                    time,
                    user,
                    kind,
                    command: serde_json::from_str(&command).map_err(store)?,
                    objects: objects.into_iter().map(|(k, id, _)| (k, id)).collect(),
                    sections: serde_json::from_str(&sections).map_err(store)?,
                    undoes,
                    undone_by,
                    note,
                    line,
                })
            })
            .collect()
    }

    /// Reverses log entry `seq` as `user`, logged as `kind`. Refused if one
    /// of its objects was changed after it (unless `force`, used when
    /// rolling back everything after a point in reverse order).
    fn reverse(&mut self, user: &str, seq: i64, kind: &str) -> Result<Applied, SessionError> {
        let row = self
            .conn
            .entry(seq)?
            .ok_or_else(|| refused(format!("no log entry {seq}")))?;
        let (_, _, _, entry_kind, command, inverse, _, _, _, undone_by, _, line) = row;
        if line != self.current {
            return Err(refused(format!(
                "entry {seq} is of branch {line}: work on that line to reverse it"
            )));
        }
        if entry_kind == "import" {
            return Err(refused("the import cannot be undone"));
        }
        if entry_kind == "reproject" {
            return Err(refused(
                "the move into another coordinate system cannot be undone (the terrain would not \
                 follow): reproject the project back instead",
            ));
        }
        if let Some(by) = undone_by {
            return Err(refused(format!("entry {seq} was already reversed by {by}")));
        }
        let store = |e: serde_json::Error| SessionError::Store(e.to_string());
        // Conflicts are judged by content: every object must still be as
        // the entry left it (versions alone would also refuse after another
        // user changed an object and changed it back).
        let command: Command = serde_json::from_str(&command).map_err(store)?;
        let mut left: BTreeMap<(Kind, String), Option<Value>> = BTreeMap::new();
        if let Command::Batch { commands } = command {
            for c in commands {
                match c {
                    Command::Put {
                        kind, id, value, ..
                    } => {
                        left.insert((kind, id), Some(value));
                    }
                    Command::Delete { kind, id, .. } => {
                        left.insert((kind, id), None);
                    }
                    // The points it changed must be as it left them.
                    Command::ChangePoints { cloud, points } => {
                        let there = self.conn.points_still_there(&cloud, &points)?;
                        if !there {
                            return Err(refused(format!(
                                "points of point cloud {cloud} were changed after entry {seq}: \
                                 undo those changes first or ask an admin to roll back"
                            )));
                        }
                    }
                    Command::ChangeSurvey { surface, points }
                        if !survey::still_there(&*self.conn, &surface, &points)? =>
                    {
                        return Err(refused(format!(
                            "survey points of surface {surface} were changed after entry \
                             {seq} (or the surface imported again): undo those changes first \
                             or ask an admin to roll back"
                        )));
                    }
                    _ => {}
                }
            }
        }
        // (A route's library entries follow the route: those that changed
        // since stay as they are, [`routes_moved`].)
        let routes = left.keys().any(|(k, _)| *k == Kind::Route);
        for ((k, id), value) in &left {
            if routes && *k == Kind::Library && country::is_route_entry_id(id) {
                continue;
            }
            let now = self.objects.get(&(*k, id.clone())).map(|o| &o.value);
            let same = match (now, value) {
                (Some(n), Some(v)) => n == v,
                (None, None) => true,
                _ => false,
            };
            if !same {
                return Err(refused(format!(
                    "{} {id} was changed after entry {seq}: undo those changes first or ask an admin to roll back",
                    k.as_str()
                )));
            }
        }
        let inverse: Command = serde_json::from_str(&inverse).map_err(store)?;
        let applied = self.apply_as(user, inverse, kind, Some(seq), false, false)?;
        // Say what was reversed.
        self.conn.note_reversal(applied.seq, seq)?;
        Ok(applied)
    }

    /// The log entry `user`'s next undo on project line `line` reverses.
    pub fn undo_entry(&self, user: &str, line: &str) -> Result<Option<i64>, SessionError> {
        self.conn.last_undoable(user, line)
    }

    /// The log entry (an undo) `user`'s next redo on project line `line`
    /// reverses: as many redos as there were undos, the last first, until
    /// they make another change.
    pub fn redo_entry(&self, user: &str, line: &str) -> Result<Option<i64>, SessionError> {
        self.conn.last_redoable(user, line)
    }

    /// The objects log entry `seq` changed (what reversing it changes).
    pub fn entry_objects(&self, seq: i64) -> Result<Vec<(Kind, String)>, SessionError> {
        let objects: Option<String> = self.conn.entry_objects(seq)?;
        let Some(objects) = objects else {
            return Ok(Vec::new());
        };
        let objects: Vec<(Kind, String, i64)> =
            serde_json::from_str(&objects).map_err(|e| SessionError::Store(e.to_string()))?;
        Ok(objects.into_iter().map(|(k, id, _)| (k, id)).collect())
    }

    /// Undoes `user`'s last command that is not undone yet.
    pub fn undo(&mut self, user: &str) -> Result<Applied, SessionError> {
        let seq = self.undo_entry(user, &self.current)?;
        self.require_to_reverse(user, seq)?;
        self.check_line_write(user)?;
        let seq = seq.ok_or_else(|| refused(format!("{user} has nothing to undo")))?;
        self.reverse(user, seq, "undo")
    }

    /// Redoes `user`'s last undo not redone yet (if they changed nothing
    /// since).
    pub fn redo(&mut self, user: &str) -> Result<Applied, SessionError> {
        let seq = self.redo_entry(user, &self.current)?;
        self.require_to_reverse(user, seq)?;
        self.check_line_write(user)?;
        match seq {
            Some(seq) => self.reverse(user, seq, "redo"),
            None => Err(refused(format!("{user} has nothing to redo"))),
        }
    }

    /// Admin: reverses any log entry.
    pub fn rollback(&mut self, admin: &str, seq: i64) -> Result<Applied, SessionError> {
        self.require(admin, Role::Admin)?;
        self.reverse(admin, seq, "rollback")
    }

    /// Admin: brings the model back to its state just after log entry
    /// `seq` with one rollback entry; the entries after `seq` still in
    /// effect are marked as reversed by it.
    ///
    /// The earlier state is found by applying the inverses of all later
    /// entries, newest first (each inverse exactly reverses its entry, also
    /// when the entry was itself an undo); the difference to the current
    /// state is applied as one command, validated like any other.
    pub fn rollback_after(
        &mut self,
        admin: &str,
        seq: i64,
    ) -> Result<Option<Applied>, SessionError> {
        self.require(admin, Role::Admin)?;
        let inverses: Vec<String> = self.conn.inverses_after(seq, &self.current)?;
        let store = |e: serde_json::Error| SessionError::Store(e.to_string());
        let mut target: BTreeMap<(Kind, String), (Value, Option<i64>)> = self
            .objects
            .iter()
            .map(|(k, o)| (k.clone(), (o.value.value(), Some(o.ord))))
            .collect();
        // Changed points: put back by the inverses, newest first.
        let mut points_back = Vec::new();
        for text in inverses {
            if let Command::Batch { commands } = serde_json::from_str(&text).map_err(store)? {
                for c in commands {
                    match c {
                        c @ (Command::ChangePoints { .. } | Command::ChangeSurvey { .. }) => {
                            points_back.push(c)
                        }
                        Command::Put {
                            kind,
                            id,
                            value,
                            ord,
                        } => {
                            let key = (kind, id);
                            let ord = ord.or_else(|| target.get(&key).and_then(|t| t.1));
                            target.insert(key, (value, ord));
                        }
                        Command::Delete { kind, id, .. } => {
                            target.remove(&(kind, id));
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut diff = points_back;
        for (key, o) in &self.objects {
            match target.get(key) {
                Some((v, _)) if o.value == *v => {}
                Some((v, _)) => diff.push(Command::Put {
                    kind: key.0,
                    id: key.1.clone(),
                    value: v.clone(),
                    ord: None,
                }),
                None => diff.push(Command::Delete {
                    kind: key.0,
                    id: key.1.clone(),
                    confirm: false,
                }),
            }
        }
        for (key, (v, ord)) in &target {
            if !self.objects.contains_key(key) {
                diff.push(Command::Put {
                    kind: key.0,
                    id: key.1.clone(),
                    value: v.clone(),
                    ord: *ord,
                });
            }
        }
        if diff.is_empty() {
            return Ok(None);
        }
        let applied = self.apply_as(
            admin,
            Command::Batch { commands: diff },
            "rollback",
            None,
            false,
            false,
        )?;
        self.conn
            .mark_undone_after(applied.seq, seq, &self.current)?;
        Ok(Some(applied))
    }
}

pub mod annotations;
pub mod branch_page;
#[cfg(test)]
mod branch_page_tests;
pub mod branch_rights;
#[cfg(test)]
mod branch_rights_tests;
pub mod collab;
pub mod country;
pub mod held_releases;
#[cfg(test)]
mod held_releases_tests;
pub mod json;
#[cfg(test)]
mod json_tests;
pub mod revision_releases;
#[cfg(test)]
mod revision_releases_tests;
pub use json::Json;
#[cfg(test)]
mod country_bench;
pub mod impact;
pub(crate) mod in_place;
#[cfg(test)]
mod in_place_tests;
pub mod interest;
pub mod join;
#[cfg(test)]
mod join_tests;
pub mod libraries;
pub mod library_merge;
pub mod lines;
pub mod live;
pub mod offline;
#[cfg(test)]
mod offline_tests;
mod one_id;
#[cfg(test)]
mod one_id_tests;
pub mod packing;
pub mod part;
#[cfg(test)]
mod part_tests;
pub mod placed_files;
pub mod places;
#[cfg(test)]
mod places_tests;
pub mod plugin_set;
pub mod points;
mod renumbered;
pub mod replace;
pub mod reports;
pub mod reproject;
pub mod rights;
pub mod rights_renamed;
#[cfg(test)]
mod rights_tests;
pub mod route_branches;
#[cfg(test)]
mod route_branches_tests;
pub mod route_histories;
#[cfg(test)]
mod route_histories_tests;
pub mod routes_moved;
#[cfg(test)]
mod routes_moved_tests;
pub(crate) mod setting_objects;
pub mod shared;
#[cfg(test)]
mod shared_tests;
pub mod spatial;
pub mod store;
pub mod surfaces;
pub mod survey;
#[cfg(test)]
mod survey_tests;
pub mod trees;
pub mod versions;
pub mod working_set;
#[cfg(test)]
mod working_set_kept_tests;
#[cfg(test)]
mod working_set_tests;

pub use live::Live;

#[cfg(test)]
mod lines_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod points_tests;
#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod renumbered_tests;
#[cfg(test)]
mod replace_tests;
#[cfg(test)]
mod rest_tests;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trees_tests;
#[cfg(test)]
mod versions_tests;
