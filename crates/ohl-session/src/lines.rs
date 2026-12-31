// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project lines: several designs of the line in one project (e.g. the
//! main line and the phases of the project), each **editable on its own**.
//!
//! A project line is a branch of the version control ([`crate::versions`])
//! with its own working state: its objects, its operation log entries
//! (undo is per user and per line) and its spatial index entries. The
//! first one is `main`, the main line.
//!
//! - Each user works on one line at a time ([`Session::select_line`]): the
//!   commands, undo, redo, commits and merges act on it. Choosing a line
//!   changes nothing for the others (on a server every user has their
//!   own).
//! - [`Session::create_line`] starts a line from another (its working
//!   state as it is, uncommitted changes included) or from a revision or
//!   tag. Designers may; the line is theirs.
//! - A line is an independent copy: changes of the line it came from reach
//!   it only through [`Session::bring_in`] (a merge: changes to different
//!   objects combine by themselves, the same object changed on both sides
//!   is a conflict to settle). A phase goes back into the main line
//!   through a review ([`crate::collab`]).
//! - [`Session::delete_line`], [`Session::rename_line`]: the line's creator
//!   or an admin; the main line only an admin.
//!
//! Tables (schema 3): `model_object`, `oplog` and `spatial_index` carry the
//! line's name (`line`); the lines are the branches of `vc_ref`. Files of
//! schema 2 are migrated when opened: their objects and log become the
//! main line's; other branches get the state of their last revision; the
//! project lines saved before (frozen copies, `line_snapshot`) become
//! lines.
//!
//! **Lines kept as differences** (schema 6): a line started since keeps
//! the revision it starts from as its **base** (`vc_ref.base`) and only
//! what it changes in `model_object`: the objects it changed or added
//! since, a **tombstone** (`gone` = 1) for each one it deleted, and a
//! **place** (`gone` = 2: no JSON) for an object of the base it holds
//! unchanged at another place among its kind (library files listed in
//! another order than the revision's). Its
//! state is the base revision's (objects and library files) with its rows
//! laid over it; revisions are never deleted, so a line keeps its base
//! when the line it came from is deleted or renamed. A line without a
//! base (the main line, lines of older files) keeps all its objects, as
//! before. In memory the objects' JSON is shared between the lines that
//! hold it unchanged, and a line's spatial index is written into the file
//! when it is first worked on.
//!
//! **Lines at rest** (2026-12-25, a network's models only): a line kept as
//! differences is not opened with the project. Nothing of it is in memory
//! until something asks for it; it is then made from the main line's and
//! what differs (`in_place::line_like`), the same as opened with
//! the project (tested). [`Session::rest_lines`] lets go of it again. What
//! a branch changed, and whether it holds changes not committed, is read
//! from its rows alone (`Session::differs_at_rest`).

use std::collections::{BTreeMap, BTreeSet};

use crate::store::Store;
use ohl_line::Line;

use crate::versions::{
    Choices, Conflict, MAIN, MergeOutcome, RefKind, State, keep_both, merge_states_with, short,
};
use crate::{
    Applied, Kind, Object, Role, Session, SessionError, line_of, objects_of, refused, spatial,
};

/// A project line's state while another is the session's current one.
#[derive(Debug, Clone)]
pub(crate) struct LineState {
    pub(crate) objects: BTreeMap<(Kind, String), Object>,
    pub(crate) line: Line,
    pub(crate) spatial: BTreeMap<(Kind, String), spatial::Entry>,
    /// The reference index of `line`, when made ([`ohl_line::index`]).
    pub(crate) index: Option<std::sync::Arc<ohl_line::index::LineIndex>>,
    /// The index by place of `line`, when made ([`crate::places`]).
    pub(crate) places: Option<crate::places::PlaceIndex>,
    /// Whether the file's spatial index of the line is `spatial` (written
    /// when the line is first worked on).
    pub(crate) indexed: bool,
}

/// A project line that is not the current one: its state, or at rest
/// (nothing of it in memory: the store has it all).
#[derive(Debug, Default)]
pub(crate) struct Other {
    state: std::sync::OnceLock<Box<LineState>>,
    /// When it was last the current line, since it is in memory (none:
    /// only read).
    worked_on: Option<std::time::Instant>,
}

impl Other {
    /// A line in memory.
    pub(crate) fn awake(state: LineState) -> Self {
        Self {
            state: Box::new(state).into(),
            worked_on: None,
        }
    }

    /// Its state, if it is in memory (at rest the store alone has it: what
    /// a unit of work rolled back there needs nothing put back here).
    pub(crate) fn state_mut(&mut self) -> Option<&mut LineState> {
        self.state.get_mut().map(|s| &mut **s)
    }
}

/// The objects of a line.
type Objects = BTreeMap<(Kind, String), Object>;

/// What is known of a project line.
#[derive(Debug, Clone, PartialEq)]
pub struct LineInfo {
    /// Name (its branch's).
    pub name: String,
    /// Who made it (empty: the project's first line).
    pub user: String,
    /// When it was made (UTC).
    pub time: String,
    /// Note.
    pub note: String,
    /// Protected: commits and merges by admins or approved reviews only.
    pub protected: bool,
    /// What the line is (free text, may be long).
    pub description: String,
    /// Its last revision (`None`: nothing committed yet).
    pub revision: Option<String>,
    /// Number of objects (structures, sections…) of its working state.
    pub objects: usize,
}

impl LineInfo {
    /// Whether it is the main line.
    pub fn is_main(&self) -> bool {
        self.name == MAIN
    }
}

/// A line with nothing in it.
pub fn empty_line() -> Line {
    Line {
        alignments: Default::default(),
        alignment_points: Default::default(),
        format: ohl_line::LINE_FILE_FORMAT.to_owned(),
        version: ohl_line::LINE_FILE_VERSION,
        name: String::new(),
        crs: String::new(),
        height_datum: None,
        alignment: vec![],
        routes: vec![],
        structures: vec![],
        sections: vec![],
        jumpers: vec![],
        display: ohl_line::Display::default(),
        systems: vec![],
        creep_stretch: Default::default(),
        bimetallic: Default::default(),
        solver: Default::default(),
        circuit_starts: Vec::new(),
        circuits: Vec::new(),
        structure_loads: Default::default(),
        structure_groups: Vec::new(),
        electrical: Default::default(),
        reference: None,
        feet_state: Default::default(),
        condition_cases: Default::default(),
        route_libraries: Default::default(),
        spacers: vec![],
        defaults: Default::default(),
    }
}

/// Longest description of a line, characters.
pub const MAX_DESCRIPTION: usize = 20_000;

/// The revision line `name` keeps its differences from (`None`: it keeps
/// all its objects).
pub(crate) fn line_base(store: &dyn Store, name: &str) -> Result<Option<String>, SessionError> {
    store.line_base(name)
}

/// Writes the place of object `kind`/`id` of line `line`: its base's
/// object, unchanged, at place `o.ord` (`gone` = 2, no JSON).
pub(crate) fn write_place(
    store: &dyn Store,
    line: &str,
    kind: Kind,
    id: &str,
    o: &Object,
) -> Result<(), SessionError> {
    store.write_place(line, kind, id, o.ord, o.version)
}

/// Per line, its base's objects at a place of their own: (place,
/// version) by object.
pub(crate) type Places = BTreeMap<String, BTreeMap<(Kind, String), (i64, i64)>>;

/// A row of a line kept as differences, as read.
enum OwnRow {
    Object(Object),
    /// Its base's object at another place: place, version.
    Place(i64, i64),
    /// Its base's object deleted.
    Gone,
}

/// One row a line kept as differences holds ([`overlay`]).
pub(crate) enum Row<'a> {
    /// An object changed or added.
    Object(&'a Object),
    /// An object of the base at another place.
    Place(&'a Object),
    /// An object of the base deleted.
    Gone,
}

/// Writes object `kind`/`id` of line `line` (`None`: a tombstone, the
/// object of its base deleted).
pub(crate) fn write_row(
    store: &dyn Store,
    line: &str,
    kind: Kind,
    id: &str,
    object: Option<&Object>,
) -> Result<(), SessionError> {
    match object {
        Some(o) => store.write_object(
            line,
            kind,
            id,
            Some((o.ord, o.version, &o.value.to_string())),
        ),
        None => store.write_object(line, kind, id, None),
    }
}

fn write_objects(store: &dyn Store, line: &str, objects: &Objects) -> Result<(), SessionError> {
    for ((kind, id), o) in objects {
        write_row(store, line, *kind, id, Some(o))?;
    }
    Ok(())
}

/// The objects of a revision's state as a line holds them: the library
/// files after the line's objects, placed by kind and name (as when a
/// revision is made the working state), every object at version 1.
pub(crate) fn objects_of_state(state: State) -> Objects {
    let mut out: Objects = state
        .objects
        .into_iter()
        .map(|(k, (ord, value))| {
            (
                k,
                Object {
                    ord,
                    version: 1,
                    value,
                },
            )
        })
        .collect();
    for (k, ((kind, name), text)) in state.libraries.into_iter().enumerate() {
        out.insert(
            (Kind::Library, crate::library_id(&kind, &name)),
            Object {
                ord: k as i64,
                version: 1,
                value: crate::Json::from(crate::library_value(&kind, &name, &text)),
            },
        );
    }
    out
}

/// The objects of a line whose state is its last revision's, as reading
/// that revision gives them ([`objects_of_state`]), without reading it:
/// the line's own JSON (shared), every object at version 1, the library
/// files placed by kind and name.
fn base_of(objects: &Objects) -> Objects {
    let mut out = Objects::new();
    let mut files = Vec::new();
    for (k, o) in objects {
        if k.0 == Kind::Library {
            if let Some(entry) = crate::library_entry_of(&o.value) {
                files.push(entry);
            }
        } else {
            out.insert(
                k.clone(),
                Object {
                    ord: o.ord,
                    version: 1,
                    value: o.value.clone(),
                },
            );
        }
    }
    // As a state keeps them: by kind and name, one text each.
    let files: BTreeMap<(String, String), String> = files
        .into_iter()
        .map(|(kind, name, text)| ((kind, name), text))
        .collect();
    for (k, ((kind, name), text)) in files.into_iter().enumerate() {
        out.insert(
            (Kind::Library, crate::library_id(&kind, &name)),
            Object {
                ord: k as i64,
                version: 1,
                value: crate::Json::from(crate::library_value(&kind, &name, &text)),
            },
        );
    }
    out
}

/// Whether two objects have the same place and JSON (versions apart).
fn same_object(a: &Object, b: &Object) -> bool {
    a.ord == b.ord && crate::Json::same(&a.value, &b.value)
}

/// The rows a line based on `base` keeps to hold `objects`: the objects
/// changed or added, those of the base held unchanged at another place
/// (their place only), and those of the base deleted (tombstones).
fn overlay<'a>(objects: &'a Objects, base: &'a Objects) -> Vec<(&'a (Kind, String), Row<'a>)> {
    let mut out = Vec::new();
    for (k, o) in objects {
        match base.get(k) {
            Some(b) if same_object(b, o) => {}
            Some(b) if crate::Json::same(&b.value, &o.value) => {
                out.push((k, Row::Place(o)));
            }
            _ => out.push((k, Row::Object(o))),
        }
    }
    for k in base.keys() {
        if !objects.contains_key(k) {
            out.push((k, Row::Gone));
        }
    }
    out
}

/// Lets the lines share the JSON of the objects they hold alike (one copy
/// in memory instead of one per line).
fn share<'a>(lines: impl IntoIterator<Item = &'a mut Objects>) {
    let mut seen: BTreeMap<(Kind, String), crate::Json> = BTreeMap::new();
    for objects in lines {
        for (k, o) in objects.iter_mut() {
            match seen.get(k) {
                Some(v) if crate::Json::ptr_eq(v, &o.value) => {}
                Some(v) if crate::Json::same(v, &o.value) => o.value = v.clone(),
                Some(_) => {}
                None => {
                    seen.insert(k.clone(), o.value.clone());
                }
            }
        }
    }
}

/// The objects of a line file, placed in their order.
fn objects_of_line(line: &Line) -> BTreeMap<(Kind, String), Object> {
    let mut ords: BTreeMap<Kind, i64> = BTreeMap::new();
    objects_of(line)
        .into_iter()
        .map(|(kind, id, value)| {
            let ord = ords.entry(kind).or_default();
            *ord += 1;
            (
                (kind, id),
                Object {
                    ord: *ord - 1,
                    version: 1,
                    value: crate::Json::of(&value),
                },
            )
        })
        .collect()
}

/// A line's spatial index entries.
type Entries = BTreeMap<(Kind, String), spatial::Entry>;

/// The line and spatial index of a project line's objects (read whole,
/// validated).
fn line_and_index(
    objects: &Objects,
    grid: &ohl_core::grid::Grid,
) -> Result<(Line, Entries), SessionError> {
    let line = if objects.is_empty() {
        empty_line()
    } else {
        line_of(objects)?
    };
    let entries = spatial::entries(&line, grid);
    Ok((line, entries))
}

/// What making a project line from a revision reads of the session
/// ([`Session::line_source`]): the revision's objects (read along the
/// main line's), the project's grid. Made ready with
/// [`LineSource::prepare`] — on another thread: it reads nothing of the
/// session nor of its store.
#[derive(Debug)]
pub struct LineSource {
    revision: String,
    objects: Objects,
    grid: ohl_core::grid::Grid,
}

/// A project line made ready from a revision away from the session
/// (ADR-0013, the exports' thread, 2026-11-20: a bundle brought back on
/// a network's server): its objects read whole and validated, its
/// spatial index, its reference index, its split tree's index — what
/// [`Session::create_line`] otherwise works out itself, holding the
/// server's commands meanwhile. Offered with [`Session::offer_line`],
/// it is taken by the next `create_line` from the same revision; the
/// line made is the same either way (tested).
pub struct PreparedLine {
    revision: String,
    state: LineState,
    tree: crate::trees::TreeIndex,
}

impl std::fmt::Debug for PreparedLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreparedLine")
            .field("revision", &self.revision)
            .field("objects", &self.state.objects.len())
            .finish_non_exhaustive()
    }
}

impl LineSource {
    /// The revision it is read from.
    pub fn revision(&self) -> &str {
        &self.revision
    }

    /// Makes the line ready: everything [`Session::create_line`] works
    /// out from a revision's objects. Reads neither the session nor the
    /// store (expected cost: the model read whole once and its objects
    /// hashed once — a second or two for a model of 100 000 objects).
    pub fn prepare(self) -> Result<PreparedLine, SessionError> {
        let (line, entries) = line_and_index(&self.objects, &self.grid)?;
        let index = ohl_line::index::LineIndex::of(&line);
        let mut tree = crate::trees::TreeIndex::default();
        tree.update(&self.objects);
        // Its nodes' hashes worked out too (a commit then hashes only the
        // paths of what changed).
        let _ = tree.root();
        Ok(PreparedLine {
            revision: self.revision,
            state: LineState {
                objects: self.objects,
                line,
                spatial: entries,
                index: Some(std::sync::Arc::new(index)),
                places: None,
                indexed: false,
            },
            tree,
        })
    }
}

impl Session {
    /// What [`LineSource::prepare`] needs to make a project line from
    /// revision `from` (its whole id, a branch or a tag): the revision's
    /// objects, read along the main line's where its tree is split (the
    /// objects the main line shares are not read again). Cheap enough for
    /// a server's authority between two commands.
    pub fn line_source(&self, from: &str) -> Result<LineSource, SessionError> {
        let revision = self.resolve_revision(from.trim())?;
        Ok(LineSource {
            objects: self.revision_objects(&revision)?,
            revision,
            grid: self.grid,
        })
    }

    /// Offers `line`, made ready away from the session, to the next
    /// [`Session::create_line`] from its revision (any other call drops
    /// it).
    pub fn offer_line(&mut self, line: PreparedLine) {
        self.offered = Some(Box::new(line));
    }

    /// Drops a line offered and not taken (the command that was to take
    /// it refused before making the line): its memory freed now.
    pub fn withdraw_line_offer(&mut self) {
        self.offered = None;
    }

    /// Revision `rev`'s objects, read along the main line's when its tree
    /// is split, else whole.
    fn revision_objects(&self, rev: &str) -> Result<Objects, SessionError> {
        let along = if self.is_line(MAIN) {
            let main = self.line_objects_named(MAIN)?;
            self.objects_at(rev, MAIN, main)?
        } else {
            None
        };
        Ok(match along {
            Some(b) => b,
            None => objects_of_state(self.revision_state(rev)?),
        })
    }

    /// Builds the state of line `name` from its objects; the index in the
    /// file is brought up to date when `index` (else when the line is
    /// first worked on, [`Session::select_line`]).
    fn line_state(
        &self,
        name: &str,
        objects: BTreeMap<(Kind, String), Object>,
        index: bool,
    ) -> Result<LineState, SessionError> {
        let (line, current) = line_and_index(&objects, &self.grid)?;
        if index {
            self.write_index(name, &current)?;
        }
        Ok(LineState {
            objects,
            line,
            spatial: current,
            index: None,
            places: None,
            indexed: index,
        })
    }

    /// Makes the file's spatial index of line `name` `entries` (only the
    /// differences written).
    fn write_index(
        &self,
        name: &str,
        entries: &BTreeMap<(Kind, String), spatial::Entry>,
    ) -> Result<(), SessionError> {
        if !self.conn.spatial_kept(name) {
            return Ok(());
        }
        let stored = self.conn.spatial_load(name)?;
        if stored != *entries {
            let tx = crate::Step::begin(&*self.conn)?;
            tx.spatial_write_diff(name, &stored, entries)?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Sets the session's lines from the objects stored by line: the
    /// project lines saved before schema 3 and branches without a working
    /// state of their own become lines; the current one is the head of
    /// earlier files, else the main line. A line kept as differences is
    /// its base revision's state with its rows (`by_line`) and tombstones
    /// (`gone`) laid over it.
    pub(crate) fn load_lines(
        &mut self,
        mut by_line: BTreeMap<String, BTreeMap<(Kind, String), Object>>,
        gone: BTreeMap<String, BTreeSet<(Kind, String)>>,
        placed: Places,
        upgrade: Option<bool>,
    ) -> Result<(), SessionError> {
        // Frozen project lines of earlier files: editable lines now.
        // (Files made since schema 4 have no such table.)
        let saved = self.conn.legacy_snapshots()?;
        let has_saved = saved.is_some();
        let saved = saved.unwrap_or_default();
        let refs = self.refs()?;
        for (name, user, note, json) in saved {
            let line: Line = serde_json::from_str(&json)
                .map_err(|e| SessionError::Store(format!("branch {name}: {e}")))?;
            let mut new = name.trim().to_owned();
            let taken = |n: &str| refs.iter().any(|r| r.name == n) || by_line.contains_key(n);
            if taken(&new) || self.check_ref_name(&new).is_err() {
                new = (1..)
                    .map(|k| format!("{} ({k})", name.trim().replace(':', "-")))
                    .find(|n| !taken(n))
                    .expect("a free name");
            }
            let objects = objects_of_line(&line);
            let tx = crate::Step::begin(&*self.conn)?;
            write_objects(&*tx, &new, &objects)?;
            tx.add_branch_noted(&new, &user, &note)?;
            tx.delete_legacy_snapshot(&name)?;
            tx.commit()?;
            by_line.insert(new, objects);
        }
        if has_saved {
            self.conn.drop_legacy_snapshots()?;
        }
        // Lines kept as differences: their base revision's state (read
        // once for the lines sharing it) with their rows laid over it. A
        // base kept as a split tree is read along what differs from the
        // main line's objects (phase 12's second item), else whole.
        let mut bases: BTreeMap<String, Objects> = BTreeMap::new();
        let head = (self.conn.meta("vc_head")?)
            .and_then(|v: String| v.strip_prefix("branch:").map(str::to_owned));
        // Those left at rest (a network's branches).
        let mut resting: Vec<String> = Vec::new();
        for r in self.refs()? {
            if r.kind != RefKind::Branch {
                continue;
            }
            let Some(base) = line_base(&*self.conn, &r.name)? else {
                continue;
            };
            if self.split
                && upgrade.is_none()
                && by_line.contains_key(MAIN)
                && r.name != MAIN
                && head.as_ref() != Some(&r.name)
            {
                by_line.remove(&r.name);
                resting.push(r.name.clone());
                continue;
            }
            if !bases.contains_key(&base) {
                let along = match by_line.get(MAIN) {
                    Some(main) if line_base(&*self.conn, MAIN)?.is_none() => {
                        self.objects_at(&base, MAIN, main)?
                    }
                    _ => None,
                };
                let objects = match along {
                    Some(o) => o,
                    None => objects_of_state(self.revision_state(&base)?),
                };
                bases.insert(base.clone(), objects);
            }
            let mut objects = bases[&base].clone();
            for k in gone.get(&r.name).into_iter().flatten() {
                objects.remove(k);
            }
            for (k, &(ord, version)) in placed.get(&r.name).into_iter().flatten() {
                if let Some(o) = objects.get_mut(k) {
                    o.ord = ord;
                    o.version = version;
                }
            }
            objects.extend(by_line.remove(&r.name).unwrap_or_default());
            // The objects' upgrades of an older file (the lines keeping all
            // their objects were upgraded when read): on the whole state,
            // what changes written as the line's own rows (2026-11-21: its
            // rows alone were taken for a line and refused, "the project
            // has no line").
            if let Some(before_routes) = upgrade {
                let tx = crate::Step::begin(&*self.conn)?;
                crate::upgrade_line_objects(
                    &*tx,
                    &r.name,
                    &mut objects,
                    Some(&bases[&base]),
                    before_routes,
                )?;
                tx.commit()?;
            }
            by_line.insert(r.name.clone(), objects);
        }
        // Branches without a working state (files of schema 2): their last
        // revision's, kept as differences from it (none yet).
        for r in self.refs()? {
            if r.kind != RefKind::Branch
                || by_line.contains_key(&r.name)
                || resting.contains(&r.name)
            {
                continue;
            }
            let mut objects = BTreeMap::new();
            if let Some(rev) = &r.revision {
                let base = match bases.get(rev) {
                    Some(b) => b.clone(),
                    None => objects_of_state(self.revision_state(rev)?),
                };
                // Its line's objects only, as these branches always had
                // (their revision's library files left out: tombstones).
                let tx = crate::Step::begin(&*self.conn)?;
                tx.set_line_base(&r.name, rev)?;
                for (k, o) in base {
                    if k.0 == Kind::Library {
                        write_row(&*tx, &r.name, k.0, &k.1, None)?;
                    } else {
                        objects.insert(k, o);
                    }
                }
                tx.commit()?;
            }
            by_line.insert(r.name.clone(), objects);
        }
        // Objects of a line without a branch (written outside a session).
        for name in by_line.keys() {
            if self.find_ref(name)?.is_none() {
                self.conn.add_branch(name, "")?;
            }
        }
        let current = head
            .filter(|h| by_line.contains_key(h))
            .or_else(|| by_line.contains_key(MAIN).then(|| MAIN.to_owned()))
            .or_else(|| by_line.keys().next().cloned())
            .unwrap_or_else(|| MAIN.to_owned());
        by_line.entry(current.clone()).or_default();
        share(by_line.values_mut());
        self.others.clear();
        for (name, objects) in by_line {
            let state = self.line_state(&name, objects, name == current)?;
            if name == current {
                self.objects = state.objects;
                self.line = state.line;
                self.spatial = state.spatial;
                self.index = state.index;
                self.places = state.places;
                self.sides = None;
            } else {
                self.others.insert(name, Other::awake(state));
            }
        }
        (self.others).extend(resting.into_iter().map(|n| (n, Other::default())));
        self.current = current;
        Ok(())
    }

    /// Project line `name` that is not the current one, made from the store
    /// if it is at rest.
    pub(crate) fn other(&self, name: &str) -> Result<&LineState, SessionError> {
        let other = self
            .others
            .get(name)
            .ok_or_else(|| refused(format!("no branch \"{name}\"")))?;
        if let Some(s) = other.state.get() {
            return Ok(s);
        }
        let state = Box::new(self.state_from_store(name)?);
        Ok(other.state.get_or_init(|| state))
    }

    /// Project line `name` that is not the current one, if in memory.
    pub(crate) fn other_mut(&mut self, name: &str) -> Option<&mut LineState> {
        self.others.get_mut(name)?.state_mut()
    }

    /// Whether project line `name` is at rest: nothing of it in memory.
    pub(crate) fn at_rest(&self, name: &str) -> bool {
        (self.others.get(name)).is_some_and(|o| o.state.get().is_none())
    }

    /// The project lines in memory, the current one among them.
    #[doc(hidden)]
    pub fn lines_awake(&self) -> usize {
        1 + (self.others.values())
            .filter(|o| o.state.get().is_some())
            .count()
    }

    /// Lets go of the project lines in memory that need not be (a network's
    /// server calls it between two commands): those only read; those not
    /// worked on for `unused`; and of the rest all but the `at_most` worked
    /// on last. The main line, the current one and a line keeping all its
    /// objects stay. Returns how many it let go of.
    ///
    /// Nothing is lost: a command writes what it changes. The line is made
    /// again, the same, when something asks for it.
    pub fn rest_lines(
        &mut self,
        unused: std::time::Duration,
        at_most: usize,
    ) -> Result<usize, SessionError> {
        if !self.split || self.unit.is_some() {
            return Ok(0);
        }
        let mut awake: Vec<(Option<std::time::Instant>, String)> = (self.others.iter())
            .filter(|(n, o)| *n != MAIN && o.state.get().is_some())
            .map(|(n, o)| (o.worked_on, n.clone()))
            .collect();
        awake.sort_by(|a, b| b.cmp(a));
        let mut let_go = 0;
        for (k, (worked_on, name)) in awake.into_iter().enumerate() {
            if k < at_most && worked_on.is_some_and(|t| t.elapsed() < unused) {
                continue;
            }
            if line_base(&*self.conn, &name)?.is_none() {
                continue;
            }
            self.others.insert(name.clone(), Other::default());
            self.forget_tree(&name);
            let_go += 1;
        }
        Ok(let_go)
    }

    /// The rows line `name` keeps (it is kept as differences), by object:
    /// an object of its own, a place of its base's, or gone.
    fn own_rows(&self, name: &str) -> Result<BTreeMap<(Kind, String), OwnRow>, SessionError> {
        let mut out = BTreeMap::new();
        for r in self.conn.object_rows_of(name)? {
            let row = match r.gone {
                0 => OwnRow::Object(Object {
                    ord: r.ord,
                    version: r.version,
                    value: crate::Json::read(r.json)
                        .map_err(|e| SessionError::Store(e.to_string()))?,
                }),
                2 => OwnRow::Place(r.ord, r.version),
                _ => OwnRow::Gone,
            };
            out.insert((Kind::parse(&r.kind)?, r.id), row);
        }
        Ok(out)
    }

    /// The objects line `name` has rows of.
    #[cfg(test)]
    pub(crate) fn own_rows_for_tests(&self, name: &str) -> Vec<(Kind, String)> {
        self.own_rows(name).unwrap().into_keys().collect()
    }

    /// The state of line `name` at rest, as [`Session::load_lines`] makes
    /// it: its base's objects with its rows laid over them. The line, its
    /// indexes: from the main line's.
    fn state_from_store(&self, name: &str) -> Result<LineState, SessionError> {
        let base = line_base(&*self.conn, name)?
            .ok_or_else(|| SessionError::Store(format!("branch \"{name}\" has no base")))?;
        let mut objects = self.revision_objects(&base)?;
        let main = self.line_objects_named(MAIN)?;
        for (key, row) in self.own_rows(name)? {
            match row {
                OwnRow::Object(mut o) => {
                    // (Its text shared with the main line's, once merged.)
                    if let Some(m) = main.get(&key)
                        && crate::Json::same(&m.value, &o.value)
                    {
                        o.value = m.value.clone();
                    }
                    objects.insert(key, o);
                }
                OwnRow::Place(ord, version) => {
                    if let Some(o) = objects.get_mut(&key) {
                        (o.ord, o.version) = (ord, version);
                    }
                }
                OwnRow::Gone => {
                    objects.remove(&key);
                }
            }
        }
        let indexed = !self.conn.spatial_kept(name);
        let (line, index, entries) = if self.current == MAIN {
            (&self.line, self.index.as_ref(), &self.spatial)
        } else {
            let m = self.other(MAIN)?;
            (&m.line, m.index.as_ref(), &m.spatial)
        };
        let like = (main, line, index, entries);
        if !self.whole_only
            && let Some((line, index, spatial)) =
                crate::in_place::line_like(&objects, like, &self.grid)
        {
            return Ok(LineState {
                objects,
                line,
                spatial,
                index: Some(index),
                places: None,
                indexed,
            });
        }
        let state = self.line_state(name, objects, false)?;
        Ok(LineState { indexed, ..state })
    }

    /// The objects `keys` of project line `name` that it has: of a line at
    /// rest read alone.
    pub(crate) fn objects_among(
        &self,
        name: &str,
        keys: &BTreeSet<(Kind, String)>,
    ) -> Result<Objects, SessionError> {
        if !self.at_rest(name) {
            let objects = self.line_objects_named(name)?;
            return Ok((keys.iter())
                .filter_map(|k| Some((k.clone(), objects.get(k)?.clone())))
                .collect());
        }
        let rows = self.own_rows(name)?;
        // Those its base holds.
        let of_base: BTreeSet<(Kind, String)> = (keys.iter())
            .filter(|k| !matches!(rows.get(*k), Some(OwnRow::Object(_) | OwnRow::Gone)))
            .cloned()
            .collect();
        if of_base.iter().any(|k| k.0 == Kind::Library) {
            // (The trees hold a library file's text, not its object.)
            let objects = self.line_objects_named(name)?;
            return Ok((keys.iter())
                .filter_map(|k| Some((k.clone(), objects.get(k)?.clone())))
                .collect());
        }
        let mut out = Objects::new();
        if !of_base.is_empty() {
            let base = line_base(&*self.conn, name)?
                .ok_or_else(|| SessionError::Store(format!("branch \"{name}\" has no base")))?;
            let entries = self.stored_entries(&self.revision(&base)?.tree, &of_base)?;
            for (key, (ord, value)) in self.stored_values(entries.into_iter())? {
                let (ord, version) = match rows.get(&key) {
                    Some(OwnRow::Place(o, v)) => (*o, *v),
                    _ => (ord, 1),
                };
                out.insert(
                    key,
                    Object {
                        ord,
                        version,
                        value,
                    },
                );
            }
        }
        for (key, row) in rows {
            if let OwnRow::Object(o) = row
                && keys.contains(&key)
            {
                out.insert(key, o);
            }
        }
        Ok(out)
    }

    /// What differs from stored tree `tree` to line `name`, which is at
    /// rest: from its base's tree and its rows alone, as
    /// [`Session::differs`] has it of the line in memory (tested).
    pub(crate) fn differs_at_rest(
        &self,
        tree: &str,
        name: &str,
    ) -> Result<crate::trees::Differs, SessionError> {
        use crate::trees::{Differs, Side, sha};
        let base = line_base(&*self.conn, name)?
            .ok_or_else(|| SessionError::Store(format!("branch \"{name}\" has no base")))?;
        let base = self.revision(&base)?.tree;
        let mut out = if base == tree {
            Differs::default()
        } else {
            self.differs(Side::Stored(tree), Side::Stored(&base))?
        };
        let rows = self.own_rows(name)?;
        // In `tree`, those the line has rows of: as in its base where the
        // two do not differ.
        let asked: BTreeSet<(Kind, String)> = (rows.keys())
            .filter(|k| k.0 != Kind::Library)
            .cloned()
            .collect();
        let in_base = self.stored_entries(&base, &asked)?;
        let libraries = rows
            .keys()
            .any(|k| k.0 == Kind::Library)
            .then(|| self.stored_tree(&base).map(|t| t.libraries().clone()))
            .transpose()?
            .unwrap_or_default();
        for ((kind, id), row) in rows {
            if kind == Kind::Library {
                let (key, now) = match &row {
                    OwnRow::Place(..) => continue,
                    OwnRow::Object(o) => match crate::library_entry_of(&o.value) {
                        Some((k, n, text)) => ((k, n), Some(sha(&text))),
                        // (A route's library entry: not in the trees.)
                        None => continue,
                    },
                    OwnRow::Gone => match id.split_once('/') {
                        Some((k, n)) => ((k.to_owned(), n.to_owned()), None),
                        None => continue,
                    },
                };
                let was = match out.libraries.get(&key) {
                    Some((was, _)) => *was,
                    None => libraries.get(&key).copied(),
                };
                if was == now {
                    out.libraries.remove(&key);
                } else {
                    out.libraries.insert(key, (was, now));
                }
                continue;
            }
            let key = (kind, id);
            let held = in_base.get(&key).copied();
            let now = match &row {
                OwnRow::Object(o) => Some((o.ord, sha(&o.value.text()))),
                OwnRow::Place(ord, _) => held.map(|(_, h)| (*ord, h)),
                OwnRow::Gone => None,
            };
            let was = out.objects.get(&key).map_or(held, |(was, _)| *was);
            if was == now {
                out.objects.remove(&key);
            } else {
                out.objects.insert(key, (was, now));
            }
        }
        Ok(out)
    }

    /// The project line the commands act on.
    pub fn current_line(&self) -> &str {
        &self.current
    }

    /// Refuses `user` changing the line worked on when it is protected
    /// (an admin only; its changes otherwise come through approved reviews).
    pub fn check_line_write(&self, user: &str) -> Result<(), SessionError> {
        let line = self.current.clone();
        self.check_branch_write(user, &line, false)
    }

    /// [`Session::check_line_write`] for project line `name`, whichever is
    /// worked on.
    pub fn check_write_on(&self, user: &str, name: &str) -> Result<(), SessionError> {
        self.check_branch_write(user, name, false)
    }

    /// Whether `name` is a project line.
    pub fn is_line(&self, name: &str) -> bool {
        self.current == name || self.others.contains_key(name)
    }

    /// The project lines: the main line first, then by name. It opens
    /// **every** line (their objects are counted): not for a server's
    /// routine questions.
    pub fn lines(&self) -> Result<Vec<LineInfo>, SessionError> {
        let mut out: Vec<LineInfo> = self
            .refs()?
            .into_iter()
            .filter(|r| r.kind == RefKind::Branch && self.is_line(&r.name))
            .map(|r| {
                Ok(LineInfo {
                    objects: self.line_objects_named(&r.name)?.len(),
                    name: r.name,
                    user: r.user,
                    time: r.time,
                    note: r.note,
                    protected: r.protected,
                    revision: r.revision,
                    description: String::new(),
                })
            })
            .collect::<Result<_, SessionError>>()?;
        for l in &mut out {
            l.description = self.conn.line_description(&l.name)?.unwrap_or_default();
        }
        out.sort_by_key(|l| (!l.is_main(), l.name.clone()));
        Ok(out)
    }

    /// Project line `name`'s line as it is now.
    pub fn line_named(&self, name: &str) -> Result<&Line, SessionError> {
        if name == self.current {
            return Ok(&self.line);
        }
        Ok(&self.other(name)?.line)
    }

    /// The library files kept with project line `name` of one kind (as
    /// [`Session::library_files`] gives the current line's): file name and
    /// text, by name.
    pub fn line_library_files(
        &self,
        name: &str,
        kind: &str,
    ) -> Result<Vec<(String, String)>, SessionError> {
        if name == self.current {
            return self.library_files(kind);
        }
        let state = self.other(name)?;
        let mut out: Vec<(String, String)> = state
            .objects
            .iter()
            .filter(|((k, _), _)| *k == Kind::Library)
            .filter_map(|(_, o)| crate::library_entry_of(&o.value))
            .filter(|(k, _, _)| k == kind)
            .map(|(_, n, t)| (n, t))
            .collect();
        out.sort();
        Ok(out)
    }

    /// The entries of the routes' library releases a line is read with
    /// ([`Session::route_library_entries`]): of branch `name` its own; of
    /// anything else those the line worked on holds now (a revision's:
    /// [`Session::releases_held`]).
    pub fn route_library_entries_of(&self, name: &str) -> Vec<crate::country::RouteEntry> {
        match self.line_objects_named(name) {
            Ok(objects) => crate::route_entries_of(objects),
            Err(_) => self.route_library_entries(),
        }
    }

    /// The files of `kind` the engine reads line `name` with
    /// ([`Session::engine_library_files`] of any line): its own
    /// ([`Self::line_library_files`]) and its routes' versions of an entry,
    /// each under its qualified id.
    pub fn line_engine_library_files(
        &self,
        name: &str,
        kind: &str,
    ) -> Result<Vec<(String, String)>, SessionError> {
        if name == self.current {
            return self.engine_library_files(kind);
        }
        let mut out = self.line_library_files(name, kind)?;
        for e in self.route_library_entries_of(name) {
            if e.kind == kind {
                out.push(e.engine_file().map_err(crate::refused)?);
            }
        }
        out.sort();
        Ok(out)
    }

    /// Makes `name` the line the commands act on (nothing is changed:
    /// any user may look at any line).
    pub fn select_line(&mut self, name: &str) -> Result<(), SessionError> {
        if name == self.current {
            return Ok(());
        }
        let next = self.other(name)?;
        // The commands keep the file's index of the line worked on.
        let indexed = next.indexed;
        if !indexed {
            self.write_index(name, &next.spatial)?;
        }
        if let Some(kept) = &mut self.unit
            && !indexed
        {
            kept.indexed.push(name.to_owned());
        }
        let next = (self.others.remove(name))
            .and_then(|o| o.state.into_inner())
            .expect("made above");
        let next = *next;
        let previous = LineState {
            objects: std::mem::replace(&mut self.objects, next.objects),
            line: std::mem::replace(&mut self.line, next.line),
            spatial: std::mem::replace(&mut self.spatial, next.spatial),
            index: std::mem::replace(&mut self.index, next.index),
            places: std::mem::replace(&mut self.places, next.places),
            indexed: true,
        };
        // The wind sides kept are the line's worked on only.
        self.sides = None;
        let old = std::mem::replace(&mut self.current, name.to_owned());
        let mut previous = Other::awake(previous);
        previous.worked_on = Some(std::time::Instant::now());
        self.others.insert(old, previous);
        Ok(())
    }

    /// Runs `f` on line `name`, then comes back to the line selected
    /// before: under its new name when `f` renamed it; when `f` deleted
    /// it, the session stays on `name`.
    pub fn with_line<T>(
        &mut self,
        name: &str,
        f: impl FnOnce(&mut Self) -> Result<T, SessionError>,
    ) -> Result<T, SessionError> {
        let mut previous = self.current.clone();
        self.select_line(name)?;
        self.renamed = None;
        let out = f(self);
        if let Some((from, to)) = self.renamed.take()
            && from == previous
        {
            previous = to;
        }
        if self.is_line(&previous) {
            self.select_line(&previous)?;
        }
        out
    }

    /// Who may delete or rename line `name`: its creator or an admin; the
    /// main line only an admin.
    fn may_manage_line(&self, user: &str, name: &str) -> Result<(), SessionError> {
        let r = self
            .find_ref(name)?
            .filter(|r| r.kind == RefKind::Branch && self.is_line(name))
            .ok_or_else(|| refused(format!("no branch \"{name}\"")))?;
        if self.role(user)? == Some(Role::Admin) {
            return Ok(());
        }
        self.require(user, Role::Designer)?;
        if r.protected {
            return Err(refused(format!(
                "branch \"{name}\" is protected: only an admin deletes, renames or describes it"
            )));
        }
        if name == MAIN {
            return Err(refused(
                "only an admin deletes, renames or describes the main line",
            ));
        }
        if r.user != user {
            return Err(refused(format!(
                "branch \"{name}\" is {}'s: only they or an admin delete, rename or describe it",
                if r.user.is_empty() {
                    "the project"
                } else {
                    &r.user
                }
            )));
        }
        Ok(())
    }

    /// Starts project line `name` from `from`: a line (its working state as
    /// it is now, uncommitted changes included — recorded as a revision of
    /// `from` first, the two lines' common ancestor) or a revision or tag.
    /// The line is `user`'s; it is not selected.
    pub fn create_line(&mut self, user: &str, name: &str, from: &str) -> Result<(), SessionError> {
        // A line made ready away from the session: taken by this call only.
        let offered = self.offered.take();
        self.require(user, Role::Designer)?;
        let name = self.check_ref_name(name)?;
        let from = from.trim();
        // The project line it starts from: named, or (R2's question 23) a
        // line whose working state is the revision named — the main line
        // or the line worked on — whose JSON it then shares.
        let source_line: Option<String> = if self.is_line(from) {
            Some(from.to_owned())
        } else if offered.is_none() {
            self.clean_line_at(from)?
        } else {
            None
        };
        let (objects, base) = if let Some(from) = source_line.as_deref() {
            let source = |s: &Self| -> Result<Objects, SessionError> {
                Ok(s.line_objects_named(from)?.clone())
            };
            let clean = match self.branch_revision(from)? {
                Some(rev) => self.line_matches(from, &rev)?,
                None => false,
            };
            // The state it starts from, recorded on its source: their
            // common ancestor when changes are brought in later.
            if !clean {
                self.with_line(from, |s| s.record(user, &format!("Start of branch {name}")))?;
            }
            // As the line is (its JSON shared), versions starting again
            // at 1.
            let source = source(self)?;
            let objects: Objects = source
                .iter()
                .map(|(k, o)| {
                    let mut o = o.clone();
                    o.version = 1;
                    (k.clone(), o)
                })
                .collect();
            match self.branch_revision(from)? {
                // Nothing committed (an empty line): no base, all its
                // objects (none).
                None => (objects, None),
                // Its state is its last revision's: that revision is the
                // base, taken from the line itself.
                Some(rev) if self.line_matches(from, &rev)? => {
                    let base = base_of(&source);
                    (objects, Some((rev, base)))
                }
                // Not quite (a value whose text differs, as -0.0 and
                // 0.0): the base read from the revision.
                Some(rev) => {
                    let base = objects_of_state(self.revision_state(&rev)?);
                    (objects, Some((rev, base)))
                }
            }
        } else {
            let rev = self.resolve_revision(from)?;
            // Read along what differs from the main line when the
            // revision's tree is split (phase 12: a branch made from an
            // offline working set's base), else whole — or made ready
            // away from the session from the same revision.
            let base = match &offered {
                Some(p) if p.revision == rev => p.state.objects.clone(),
                _ => self.revision_objects(&rev)?,
            };
            // The revision's line with its library files (decided
            // 2026-10-23; lines made from a revision started without them
            // before).
            let mut objects = base.clone();
            // Its routes on the library releases of their own held now by
            // the branch worked on: the pins say which, not the revision.
            objects.extend(self.held_releases());
            (objects, Some((rev, base)))
        };
        let revision = base.as_ref().map(|(rev, _)| rev.clone());
        let tx = crate::Step::begin(&*self.conn)?;
        tx.add_line_branch(&name, revision.as_deref(), user, &format!("from {from}"))?;
        match &base {
            // Only what differs from the base: nothing, or a few library
            // files placed otherwise.
            Some((_, base)) => {
                for (k, row) in overlay(&objects, base) {
                    match row {
                        Row::Object(o) => write_row(&*tx, &name, k.0, &k.1, Some(o))?,
                        Row::Place(o) => write_place(&*tx, &name, k.0, &k.1, o)?,
                        Row::Gone => write_row(&*tx, &name, k.0, &k.1, None)?,
                    }
                }
            }
            None => write_objects(&*tx, &name, &objects)?,
        }
        tx.commit()?;
        let state = if let Some(from) = source_line.as_deref() {
            // The same objects: the same line (not read again), and its
            // tree index (only what the new line changes is hashed again).
            let line = self.line_named(from)?.clone();
            let mut trees = self.trees_lock();
            if !trees.contains_key(&name)
                && let Some(index) = trees.get(from).map(crate::trees::TreeIndex::copy)
            {
                trees.insert(name.clone(), index);
            }
            drop(trees);
            LineState {
                spatial: spatial::entries(&line, &self.grid),
                objects,
                line,
                index: None,
                places: None,
                indexed: false,
            }
        } else {
            match offered {
                Some(p) if base.as_ref().is_some_and(|(rev, _)| *rev == p.revision) => {
                    let p = *p;
                    self.trees_lock().insert(name.clone(), p.tree);
                    let mut state = p.state;
                    let held = self.held_releases();
                    if !held.is_empty() {
                        state.objects.extend(held);
                        let entries = crate::route_entries_of(&state.objects);
                        state.line.route_libraries =
                            std::sync::Arc::new(crate::route_libraries_from(&entries));
                    }
                    state
                }
                _ => self.line_state(&name, objects, false)?,
            }
        };
        self.others.insert(name, Other::awake(state));
        Ok(())
    }

    /// The project line whose working state is revision `from` (a
    /// revision or tag; none when it names none): the main line, else the
    /// line worked on, when its last revision is that one and it holds no
    /// uncommitted change (R2's question 23).
    fn clean_line_at(&self, from: &str) -> Result<Option<String>, SessionError> {
        let Ok(rev) = self.resolve_revision(from) else {
            return Ok(None);
        };
        for line in [MAIN, self.current.as_str()] {
            if self.is_line(line)
                && self.branch_revision(line)?.as_deref() == Some(rev.as_str())
                && self.line_matches(line, &rev)?
            {
                return Ok(Some(line.to_owned()));
            }
        }
        Ok(None)
    }

    /// Sets the description of project line `name` (its creator or an
    /// admin; the main line an admin): free text, at most
    /// [`MAX_DESCRIPTION`] characters.
    pub fn set_line_description(
        &mut self,
        user: &str,
        name: &str,
        description: &str,
    ) -> Result<(), SessionError> {
        self.may_manage_line(user, name)?;
        if description.chars().count() > MAX_DESCRIPTION {
            return Err(refused(format!(
                "a description of at most {MAX_DESCRIPTION} characters"
            )));
        }
        self.conn.set_line_description(name, description.trim_end())
    }

    /// Deletes project line `name` with its working state (its revisions
    /// stay in the file: a line made from its last revision brings it
    /// back; its open reviews are closed). Refused for the line being
    /// worked on and for the project's only line.
    pub fn delete_line(&mut self, user: &str, name: &str) -> Result<(), SessionError> {
        self.may_manage_line(user, name)?;
        if name == self.current {
            return Err(refused(format!(
                "\"{name}\" is the line you work on: choose another one first"
            )));
        }
        let reviews = self.ref_deletion(name)?.reviews;
        // O17's C4: a branch over routes goes with its line (its record
        // would name a line no longer there) — not one another branch is
        // made from (a stage of it).
        let mut route_branches = self.route_branches()?;
        if let Some((stage, _)) = route_branches
            .iter()
            .find(|(_, b)| b.parent.as_deref() == Some(name))
        {
            return Err(refused(format!(
                "branch \"{stage}\" is made from \"{name}\": delete it first"
            )));
        }
        let route_branch = route_branches.remove(name).is_some();
        let tx = crate::Step::begin(&*self.conn)?;
        tx.delete_line(name)?;
        if route_branch {
            let key = crate::route_branches::ROUTE_BRANCHES_KEY;
            if route_branches.is_empty() {
                tx.delete_meta(key)?;
            } else {
                tx.set_meta(
                    key,
                    &serde_json::to_string(&route_branches).expect("serialises"),
                )?;
            }
        }
        for id in reviews {
            tx.set_review_state(id, "closed")?;
        }
        if self.branch_scopes.contains_key(name) {
            let mut scopes = self.branch_scopes.clone();
            scopes.remove(name);
            self.write_branch_scopes_in(&*tx, &scopes)?;
            self.branch_scopes = scopes;
        }
        tx.commit()?;
        self.others.remove(name);
        self.forget_tree(name);
        Ok(())
    }

    /// Renames project line `from` to `to` (its log, index, branch and
    /// reviews follow).
    pub fn rename_line(&mut self, user: &str, from: &str, to: &str) -> Result<(), SessionError> {
        self.may_manage_line(user, from)?;
        // Its record, the rights given on it and its approvals go by its
        // name.
        if self.route_branches()?.contains_key(from) {
            return Err(refused(format!(
                "branch \"{from}\" is over routes and keeps its name: the rights and approvals \
                 on it go by the name (make a new branch over its routes to have another)"
            )));
        }
        let to = self.check_ref_name(to)?;
        let tx = crate::Step::begin(&*self.conn)?;
        tx.rename_line(from, &to)?;
        let mut scopes = self.branch_scopes.clone();
        if let Some(sc) = scopes.remove(from) {
            scopes.insert(to.clone(), sc);
            self.write_branch_scopes_in(&*tx, &scopes)?;
        }
        tx.commit()?;
        self.branch_scopes = scopes;
        self.rename_tree(from, &to);
        if self.current == from {
            self.current = to.clone();
        } else if let Some(s) = self.others.remove(from) {
            self.others.insert(to.clone(), s);
        }
        self.renamed = Some((from.to_owned(), to));
        Ok(())
    }

    /// Records the working state of the current line as a revision when it
    /// has changes (its content does not change: also on a protected
    /// line).
    fn record(&mut self, user: &str, message: &str) -> Result<(), SessionError> {
        if !self.has_line() || self.status()?.changes.is_empty() {
            return Ok(());
        }
        // A protected line's changes become a revision by an admin (or
        // through an approved review), not as a side effect for anyone.
        self.check_line_write(user).map_err(|_| {
            refused(format!(
                "branch \"{}\" is protected and has changes not committed: an admin commits them first",
                self.current
            ))
        })?;
        let parent = self.branch_revision(&self.current.clone())?;
        let branch = self.current.clone();
        self.write_revision(user, parent.into_iter().collect(), message, Some(&branch))?;
        Ok(())
    }

    /// What bringing the changes of project line `from` into the current
    /// line would give, both as they are now (uncommitted work included):
    /// the conflicts (with `choices` applied) and, when they are all
    /// settled, whether the merged line is valid (`Some(why)` if not).
    /// Nothing is changed.
    pub fn bring_in_plan(
        &self,
        from: &str,
        choices: &Choices,
    ) -> Result<(Vec<Conflict>, Option<String>), SessionError> {
        if from == self.current {
            return Err(refused("a line cannot bring in its own changes"));
        }
        let theirs_objects = &self.other(from)?.objects;
        let ours = self.working_state()?;
        let base = match (
            self.branch_revision(&self.current)?,
            self.branch_revision(from)?,
        ) {
            (Some(a), Some(b)) => self.merge_base(&a, &b)?,
            _ => None,
        };
        // Split trees: what differs from the base on each line only
        // ([`Session::merge_local`]).
        if self.split
            && !choices.values().any(|c| *c == crate::versions::Side::Both)
            && let Some(b) = &base
        {
            let base_tree = self.revision(b)?.tree;
            let current = self.current.clone();
            if let Some((mut merged, conflicts, keys)) = self.merge_local(
                &base_tree,
                crate::trees::Side::Line(&current),
                crate::trees::Side::Line(from),
                &ours,
                choices,
            )? {
                let settled = conflicts.iter().all(|c| c.chosen.is_some());
                let problem = if settled {
                    crate::versions::settle_local(&mut merged, &keys, &mut Vec::new())
                } else {
                    None
                };
                return Ok((conflicts, problem));
            }
        }
        let theirs = State::of_objects(theirs_objects);
        let base = match base {
            Some(b) => self.revision_state(&b)?,
            None => State::default(),
        };
        let their_line = &self.other(from)?.line;
        let (patch, kept) = keep_both(&base, &ours, &theirs, Some(their_line), choices)?;
        let (mut merged, mut conflicts) = merge_states_with(&base, &ours, &theirs, &patch, choices);
        conflicts.extend(kept);
        // A structure changed on one side breaking what the other put on
        // it (phase 8, [`crate::shared`]).
        crate::shared::connection_conflicts(
            &base,
            &ours,
            &theirs,
            &mut merged,
            &mut conflicts,
            choices,
            self.shared_rules_in_use(),
        );
        let settled = conflicts.iter().all(|c| c.chosen.is_some());
        let problem = if settled {
            let held = self.route_library_entries();
            crate::versions::settle_merged(&mut merged, &ours, &held, &mut Vec::new())
        } else {
            None
        };
        Ok((conflicts, problem))
    }

    /// Brings the changes of project line `from` into the current line (a
    /// merge against their common ancestor, [`Session::merge`]): changes
    /// to different objects combine by themselves; the same object changed
    /// on both sides is a conflict, settled by `choices`
    /// ([`Session::bring_in_plan`] lists them). Refused, changing nothing,
    /// while a conflict is not settled. Both lines' uncommitted work is
    /// recorded as revisions of their own first.
    pub fn bring_in(
        &mut self,
        user: &str,
        from: &str,
        choices: &Choices,
    ) -> Result<MergeOutcome, SessionError> {
        self.require(user, Role::Designer)?;
        self.require_unrestricted(user)?;
        let into = self.current.clone();
        self.check_branch_write(user, &into, false)?;
        let (conflicts, problem) = self.bring_in_plan(from, choices)?;
        let open: Vec<&str> = conflicts
            .iter()
            .filter(|c| c.chosen.is_none())
            .map(|c| c.key.as_str())
            .collect();
        if !open.is_empty() {
            return Err(refused(format!(
                "{} conflict(s) to settle (choose ours or theirs for each): {}",
                open.len(),
                open.join(", ")
            )));
        }
        if let Some(p) = problem {
            return Err(refused(format!(
                "the line brought up to date is not valid: {p}"
            )));
        }
        // Both lines' work recorded and the merge: all of it or nothing
        // (a merge refused after the recording leaves no revision behind).
        self.unit(|s| {
            s.with_line(from, |s| {
                s.record(user, &format!("State of {from} brought into {into}"))
            })?;
            s.record(user, &format!("Before bringing in {from}"))?;
            s.merge(
                user,
                from,
                Some(&format!("Bring {from} into {into}")),
                choices,
            )
        })
    }

    /// Whether project line `name` has changes not committed (its working
    /// state differs from its last revision; a line with objects and no
    /// revision has). Hashes its state: about 2 µs per object.
    pub fn has_uncommitted(&self, name: &str) -> Result<bool, SessionError> {
        let Some(rev) = self.branch_revision(name)? else {
            return Ok(!self.line_objects_named(name)?.is_empty());
        };
        if self.at_rest(name) {
            let d = self.differs_at_rest(&self.revision(&rev)?.tree, name)?;
            return Ok(!d.objects.is_empty() || !d.libraries.is_empty());
        }
        Ok(!self.line_matches(name, &rev)?)
    }

    /// Whether project line `name`'s working state is revision `rev`'s:
    /// its tree made from the line's tree index, what changed since its
    /// last tree hashed again (flat or split, [`crate::trees`]; flat
    /// through the index since R2's question 22).
    pub(crate) fn line_matches(&self, name: &str, rev: &str) -> Result<bool, SessionError> {
        if self.split {
            return self.line_is_revision(name, rev);
        }
        let tree = self.revision(rev)?.tree;
        if self.line_flat_hash(name)? == tree {
            self.mark_line_stored(name, &tree);
            return Ok(true);
        }
        // A split tree (a model exported from a network): object by object.
        Ok(self.tree_is_split(&tree)? && self.line_is_revision(name, rev)?)
    }

    /// Admin: rolls project line `line` back to revision `revision` (any
    /// revision, a branch or a tag): the line's state becomes that one, as
    /// one logged command, recorded as a new revision of the line — nothing
    /// of the history is lost (its uncommitted work is recorded first), and
    /// the rollback can itself be rolled back. Returns the change of the
    /// line.
    pub fn roll_back_line(
        &mut self,
        admin: &str,
        line: &str,
        revision: &str,
    ) -> Result<Option<Applied>, SessionError> {
        self.require(admin, Role::Admin)?;
        let rev = self.resolve_revision(revision)?;
        if !self.is_line(line) {
            return Err(refused(format!("no branch \"{line}\"")));
        }
        self.with_line(line, |s| {
            s.record(admin, &format!("Before rolling back to {}", short(&rev)))?;
            let state = s.revision_state(&rev)?;
            let (applied, _) = s.set_working(
                admin,
                &state,
                &format!("roll back {line} to {}", short(&rev)),
                &crate::held_releases::Brought::state(&rev),
            )?;
            let parent = s.branch_revision(line)?;
            if parent.as_deref() != Some(rev.as_str()) {
                s.record(admin, &format!("Rolled back to {}", short(&rev)))?;
            }
            s.roll_back_said = applied.as_ref().and_then(|a| a.notice.clone());
            Ok(applied)
        })
    }
}
