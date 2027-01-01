// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The offline working set** (country server, phase 12; ADR-0013,
//! "Offline working sets"): a user's working set exported from a
//! network's server as a project file of today's format, worked on with
//! no connection, and brought back as a **bundle of only the changes**.
//!
//! **The file** is a part of the line ([`mod@crate::part`], as phase 6's
//! replica): the working set editable, its context and the line's own
//! neighbours within the checks' reach read-only, the line's settings and
//! library files; other lines' neighbours (what solving their sections
//! near the working set reads, structure types resolved) in the meta key
//! [`NEIGHBOURS_KEY`]; and the export's record in [`OFFLINE_KEY`]
//! ([`OfflineMeta`]: the network, the model, the user, the server's base
//! revision, the export's own revision, the scope, the reach, the library
//! pins, what was left out because the user may not see it). The file's
//! first revision is the **export's revision** (`E`): the exported state,
//! made by the server when it writes the file and recorded on the
//! server — a bundle's base is checked against it. The desktop's `.ohl`
//! format is unchanged (meta keys added, documented in the data model).
//!
//! **The bundle** ([`Session::offline_bundle`]) is the existing bundle
//! format ([`crate::versions::Bundle`]) holding only the revisions made
//! since `E` and the blobs they need that `E` does not hold — never the
//! exported state again. Uncommitted work refuses it (commit first).
//!
//! **Bringing it back** ([`offline_changes`], on the server): the bundle
//! verified as any bundle is (every blob against its hash, every revision
//! against its id, every parent known, every tree whole) and against the
//! export's revision the server recorded (a base it does not know, or a
//! revision not made from it, is refused); what it changes is the
//! difference between `E` and its head — objects put or deleted, library
//! files changed (the server refuses those). Places among a kind that
//! changed alone are not changes. The server then applies the changes on
//! a branch over the working set made from its base revision, checked
//! against the user's current rights and the rules of shared towers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ohl_core::grid::Bounds;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::part::PartSummary;
use crate::versions::{
    BUNDLE_FILE_FORMAT, BUNDLE_FILE_VERSION, Bundle, MAIN, Revision, canonical, hash, short,
};
use crate::working_set::{Replica, WorkingSetSpec};
use crate::{Command, Kind, Session, SessionError, refused};

/// The `ols_meta` key of an offline working set's record (JSON,
/// [`OfflineMeta`]).
pub const OFFLINE_KEY: &str = "network.offline";
/// The `ols_meta` key holding the other lines' neighbours of an offline
/// working set (JSON, a list of [`NeighbourLine`]).
pub const NEIGHBOURS_KEY: &str = "network.neighbours";

/// What a check on an offline working set says where neighbours were left
/// out ([`LeftOut`]), after how many.
pub const LEFT_OUT: &str = "neighbours are left out of the export, or on a route that is not \
     in it, whose parameters and library releases are not read: they are checked on the \
     network's server only. NOT ON THE SAFE SIDE: where a jumper joins your wires to theirs, \
     its load and their pull are missing here, and another route's wire can be heavier, so a \
     clearance may come out too large";

/// What was left out of an export because its user may not see it:
/// counted, never named nor placed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LeftOut {
    /// Sections and jumpers of other lines within the reach.
    pub other_lines: usize,
    /// Objects of this line within the reach (its neighbours beyond the
    /// working set left out whole when one of them is hidden), and those
    /// of the export read without the parameters or library releases of one
    /// of their routes, which is not in it ([`Session::read_without`]).
    pub this_line: usize,
}

impl LeftOut {
    /// Nothing left out.
    pub fn is_empty(&self) -> bool {
        self.other_lines == 0 && self.this_line == 0
    }
}

/// The record of an offline working set ([`OFFLINE_KEY`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfflineMeta {
    /// The network's name.
    pub network: String,
    /// The model (line) it is of.
    pub model: String,
    /// Who exported it (the bundle comes back from them).
    pub user: String,
    /// When (UTC).
    pub time: String,
    /// The server's revision of the model's main line it was taken from.
    pub base: String,
    /// The export's own revision (the file's first; a bundle's base).
    pub export: String,
    /// The working set picked.
    pub spec: WorkingSetSpec,
    /// Its routes.
    pub routes: Vec<String>,
    /// The checks' reach the neighbours were taken within, m.
    pub reach_m: f64,
    /// What the neighbours cover in plan, x0, y0, x1, y1: the working
    /// set's bounds grown by the reach and three times the network's
    /// largest span margin (a check asking for anything outside says NOT
    /// ALL CHECKED). Of several `areas` the largest: a program that does not
    /// know them says so of the others.
    pub area: [f64; 4],
    /// The areas, where they are several: a working set spread over the
    /// country has one for each part of it (none: `area` alone; since
    /// 2026-12-31).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<[f64; 4]>,
    /// The network's largest span margin when exported, m (the scoped
    /// checks' candidate search, as on the server).
    pub max_margin: f64,
    /// The model's library pins (kind → release).
    #[serde(default)]
    pub library_pins: BTreeMap<String, String>,
    /// What its user may not see, left out (counted).
    #[serde(default)]
    pub left_out: LeftOut,
    /// Other lines' neighbours held ([`NEIGHBOURS_KEY`]): lines, sections.
    #[serde(default)]
    pub neighbour_lines: usize,
    /// See `neighbour_lines`.
    #[serde(default)]
    pub neighbour_sections: usize,
    /// The route revisions of its routes at `base`, by route (O17's C4:
    /// the network's ids, the bases of the branches its work comes back
    /// as; empty in files of before).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub route_revisions: BTreeMap<String, String>,
    /// The perimeter its context was taken within, m (0: none, or left
    /// out; files of before).
    #[serde(default)]
    pub perimeter_m: f64,
}

/// `b` as x0, y0, x1, y1.
pub fn corners(b: &Bounds) -> [f64; 4] {
    [b.min[0], b.min[1], b.max[0], b.max[1]]
}

/// The largest of `areas` ([`OfflineMeta::area`]).
pub fn largest(areas: &[Bounds]) -> [f64; 4] {
    let size = |b: &Bounds| (b.max[0] - b.min[0]) * (b.max[1] - b.min[1]);
    let of = areas.iter().max_by(|a, b| size(a).total_cmp(&size(b)));
    of.map_or([0.0; 4], corners)
}

impl OfflineMeta {
    /// The areas its neighbours cover ([`Self::area`]).
    pub fn covers(&self) -> Vec<Bounds> {
        let one = std::slice::from_ref(&self.area);
        let of = if self.areas.is_empty() {
            one
        } else {
            &self.areas
        };
        (of.iter())
            .map(|a| Bounds::new([a[0], a[1]], [a[2], a[3]]))
            .collect()
    }
}

/// Another line's neighbours of an offline working set: what solving its
/// sections within the reach reads (structure types resolved), with the
/// library files its checks read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeighbourLine {
    /// The model (line).
    pub model: String,
    /// Its part.
    pub line: ohl_line::Line,
    /// Its library files by kind and name (wires, weather and load cases).
    #[serde(default)]
    pub libraries: BTreeMap<String, BTreeMap<String, String>>,
    /// What tells the versions of its structures' types from another line's,
    /// by structure (`ohl_scope::Neighbourhood::type_versions`): the types'
    /// files themselves are not in the export. A structure without one: its
    /// user may not read the type, or an export of before (2026-12-26).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub type_versions: BTreeMap<String, BTreeSet<String>>,
    /// Its objects on routes of several library versions, by kind
    /// (`section`, `jumper`: of its wire; `structure`: of its type or strings): the
    /// network reads each, `line` holds one. (Where there is one
    /// version, `line` names it as the engine reads it, its file among
    /// `libraries`.) Those of versions a user may not read are counted in
    /// [`LeftOut`], not here. None: an export of before (2026-12-31), which
    /// holds the line's versions and does not tell of others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_versions: Option<BTreeMap<String, BTreeSet<String>>>,
}

impl NeighbourLine {
    /// Why a check with this line here is not the network's: library versions
    /// of its routes' own that the file does not hold, or does not tell of.
    pub fn versions_left_out(&self) -> Option<String> {
        const SAFE: &str = "Unsafe: with its route's own wire, type or string a neighbour can \
                            hang nearer, pull harder or give a larger field than computed here. \
                            Safe: the same check on the network's server";
        let line = &self.model;
        let Some(own) = &self.own_versions else {
            return Some(format!(
                "line {line}: an export by a program of before 2026-12-31 does not tell whether \
                 its routes hold library versions of their own. Left out: such versions, where \
                 there are any, the line's being taken. {SAFE}, or the working set exported again"
            ));
        };
        let named: Vec<String> = (own.iter())
            .filter(|(_, ids)| !ids.is_empty())
            .map(|(kind, ids)| {
                let mut first: Vec<&str> = ids.iter().take(10).map(String::as_str).collect();
                if ids.len() > 10 {
                    first.push("…");
                }
                format!("{} {kind}(s) ({})", ids.len(), first.join(", "))
            })
            .collect();
        (!named.is_empty()).then(|| {
            format!(
                "line {line}: the routes of {} hold library versions of their own, not all in \
                 this file. Left out: all versions but one for each; another may be worse. \
                 {SAFE}",
                named.join(", ")
            )
        })
    }
}

/// What a bundle brought back changes ([`offline_changes`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OfflineChanges {
    /// The bundle's head.
    pub head: String,
    /// Its revisions after the export's: id, author, message (parents
    /// first).
    pub revisions: Vec<(String, String, String)>,
    /// Objects new or changed: kind, id, JSON.
    pub puts: Vec<(Kind, String, Value)>,
    /// Objects deleted.
    pub deletes: Vec<(Kind, String)>,
    /// Library files changed (kind, name).
    pub libraries: Vec<(String, String)>,
}

impl OfflineChanges {
    /// Every object it changes.
    pub fn objects(&self) -> BTreeSet<(Kind, String)> {
        self.puts
            .iter()
            .map(|(k, id, _)| (*k, id.clone()))
            .chain(self.deletes.iter().cloned())
            .collect()
    }
}

/// Why offline work whose deletions `deletes` take along `n` objects its
/// user has not seen does not come back.
fn not_seen(deletes: &[(Kind, String)], n: usize) -> String {
    let some: Vec<String> = (deletes.iter().take(5))
        .map(|(k, id)| format!("{} {id}", k.as_str().replace('_', " ")))
        .collect();
    let more = match deletes.len() - some.len() {
        0 => String::new(),
        k => format!(" and {k} more"),
    };
    format!(
        "deleting {}{more} takes {n} more object(s) along that the offline working set did not \
         hold, or only to be read: nothing is brought back. Export again with their routes and \
         delete there, or delete it on the server, which lists them first",
        some.join(", ")
    )
}

/// The hash a tree gives an object's JSON (SHA-256 of its canonical text,
/// hexadecimal): an object of the server and of an offline file compared.
pub fn value_hash(v: &Value) -> String {
    hash(&canonical(v))
}

/// [`value_hash`] of a value kept: of its text (the same text).
pub fn json_hash(v: &crate::Json) -> String {
    hash(&v.text())
}

/// The objects of a flat tree's text, each with its value hash (a split
/// tree's: refused — an offline file keeps flat trees).
pub fn tree_object_hashes(tree: &str) -> Result<BTreeMap<(Kind, String), String>, SessionError> {
    match crate::trees::TreeBlob::parse(tree)? {
        crate::trees::TreeBlob::Flat { objects, .. } => Ok(objects
            .into_iter()
            .map(|(k, id, _, h)| ((k, id), crate::trees::hex(&h)))
            .collect()),
        crate::trees::TreeBlob::Split { .. } => Err(refused(
            "the export's tree is split: an offline working set's file keeps flat trees",
        )),
    }
}

/// The changes bundle `bundle` brings back onto the export's revision
/// `base` (its id) whose tree is `base_tree` (as the server recorded it).
/// Refused: a bundle not of the bundle format, a blob not matching its
/// hash, a revision whose id is not its content's, a revision not made
/// from the export (a parent unknown, another first revision), a tree or
/// an object it names missing, a head not among its revisions, nothing
/// changed.
pub fn offline_changes(
    bundle: &Bundle,
    base: &str,
    base_tree: &str,
) -> Result<OfflineChanges, SessionError> {
    ohl_core::files::check_header(
        Some(&bundle.format),
        Some(bundle.version),
        BUNDLE_FILE_FORMAT,
        BUNDLE_FILE_VERSION,
        "bundle",
    )
    .map_err(refused)?;
    for (h, text) in &bundle.blobs {
        if hash(text) != *h {
            return Err(refused(format!(
                "bundle: blob {} does not match its hash (the file was changed)",
                short(h)
            )));
        }
    }
    let base_hashes = tree_object_hashes(base_tree)?;
    let mut seen: BTreeSet<String> = [base.to_owned()].into();
    let mut out = OfflineChanges {
        head: bundle.head.clone(),
        ..OfflineChanges::default()
    };
    let read = |h: &str| -> Result<String, SessionError> {
        bundle.blobs.get(h).cloned().ok_or_else(|| {
            refused(format!(
                "bundle: blob {} is missing (the file is not whole)",
                short(h)
            ))
        })
    };
    let mut trees: BTreeMap<String, crate::trees::TreeBlob> = BTreeMap::new();
    for r in &bundle.revisions {
        if crate::versions::revision_id(&r.tree, &r.parents, &r.author, &r.message) != r.id {
            return Err(refused(format!(
                "bundle: revision {} is damaged (the file was changed)",
                r.short()
            )));
        }
        // The export's revision itself (a whole bundle carries it).
        if r.id == base {
            continue;
        }
        if r.parents.is_empty() {
            return Err(refused(format!(
                "bundle: revision {} was not made from the exported working set",
                r.short()
            )));
        }
        if let Some(p) = r.parents.iter().find(|p| !seen.contains(*p)) {
            return Err(refused(format!(
                "bundle: revision {} comes from {}, which is neither the export nor in the \
                 bundle",
                r.short(),
                short(p)
            )));
        }
        let tree = crate::trees::TreeBlob::parse(&read(&r.tree)?)
            .map_err(|e| refused(format!("bundle: tree of {}: {e}", r.short())))?;
        let src_read = |h: &str| read(h);
        let mut nodes = crate::trees::Stored::new(&src_read);
        let entries = crate::trees::all_entries(&mut nodes, &tree)?;
        for (kind, id, _, h) in &entries {
            let h = crate::trees::hex(h);
            let as_exported = base_hashes.get(&(*kind, id.clone())) == Some(&h);
            if !as_exported && !bundle.blobs.contains_key(&h) {
                return Err(refused(format!(
                    "bundle: {} {id} of revision {} is missing (the file is not whole)",
                    kind.as_str(),
                    r.short()
                )));
            }
        }
        seen.insert(r.id.clone());
        out.revisions
            .push((r.id.clone(), r.author.clone(), r.message.clone()));
        trees.insert(r.id.clone(), tree);
    }
    if bundle.head == base || out.revisions.is_empty() {
        return Err(refused(
            "bundle: nothing was committed since the export (commit your work, then make the \
             bundle again)",
        ));
    }
    let Some(head) = trees.get(&bundle.head) else {
        return Err(refused("bundle: its head is not among its revisions"));
    };
    let base_blob = crate::trees::TreeBlob::parse(base_tree)?;
    let src_read = |h: &str| read(h);
    let mut nodes = crate::trees::Stored::new(&src_read);
    let now = crate::trees::all_entries(&mut nodes, head)?;
    let was = match &base_blob {
        crate::trees::TreeBlob::Flat { objects, .. } => objects.clone(),
        crate::trees::TreeBlob::Split { .. } => unreachable!("refused above"),
    };
    let mut changed = crate::trees::Changed::new();
    crate::trees::compare_entries(was, now, &mut changed);
    for ((kind, id), (was, now)) in changed {
        match now {
            None => out.deletes.push((kind, id)),
            // Its place among its kind alone: not a change of the line.
            Some((_, h)) if was.is_some_and(|(_, w)| w == h) => {}
            Some((_, h)) => {
                let text = read(&crate::trees::hex(&h))?;
                let value: Value = serde_json::from_str(&text)
                    .map_err(|e| refused(format!("bundle: {} {id}: {e}", kind.as_str())))?;
                out.puts.push((kind, id, value));
            }
        }
    }
    let (lb, lh) = (base_blob.libraries(), head.libraries());
    for key in lb.keys().chain(lh.keys()).collect::<BTreeSet<_>>() {
        if lb.get(key) != lh.get(key) {
            out.libraries.push(key.clone());
        }
    }
    Ok(out)
}

impl Session {
    /// The one command that brings `puts` and `deletes` — what offline work
    /// changed — onto the current line, the export's base: the changes
    /// first, then the deletions, each on what those leave.
    ///
    /// Refused, with their number, when a deletion takes along what the
    /// offline work left as it is: that was not in the offline set, or only
    /// to be read, and its user has not seen it go.
    pub fn brought_back(
        &mut self,
        puts: &[(Kind, String, Value)],
        deletes: &[(Kind, String)],
    ) -> Result<Command, SessionError> {
        let commands = (puts.iter())
            .map(|(kind, id, value)| Command::Put {
                kind: *kind,
                id: id.clone(),
                value: value.clone(),
                ord: None,
            })
            .chain(deletes.iter().map(|(kind, id)| Command::Delete {
                kind: *kind,
                id: id.clone(),
                confirm: true,
            }))
            .collect();
        let command = Command::Batch { commands };
        if deletes.is_empty() {
            return Ok(command);
        }
        let changed: BTreeSet<(Kind, &str)> = (puts.iter().map(|(k, id, _)| (*k, id.as_str())))
            .chain(deletes.iter().map(|(k, id)| (*k, id.as_str())))
            .collect();
        // What it comes to, object by object.
        let (mut steps, mut notes) = (Vec::new(), Vec::new());
        self.primitives_one_id(command.clone(), &mut steps, &mut notes)?;
        let mut unseen: BTreeSet<(Kind, String)> = (steps.into_iter())
            .filter_map(|c| match c {
                Command::Put { kind, id, .. } | Command::Delete { kind, id, .. } => {
                    Some((kind, id))
                }
                _ => None,
            })
            .filter(|(k, id)| !changed.contains(&(*k, id.as_str())))
            .collect();
        unseen.extend(self.annotations_let_go(puts, deletes, &changed)?);
        if !unseen.is_empty() {
            return Err(refused(not_seen(deletes, unseen.len())));
        }
        Ok(command)
    }

    /// The annotations not in `changed` that lose what they are attached to
    /// by the offline work: they would go with it.
    fn annotations_let_go(
        &self,
        puts: &[(Kind, String, Value)],
        deletes: &[(Kind, String)],
        changed: &BTreeSet<(Kind, &str)>,
    ) -> Result<Vec<(Kind, String)>, SessionError> {
        let others: Vec<(String, Value)> = (self.objects.iter())
            .filter(|((k, id), _)| *k == Kind::Annotation && !changed.contains(&(*k, id.as_str())))
            .map(|((_, id), o)| (id.clone(), o.value.value()))
            .collect();
        if others.is_empty() {
            return Ok(Vec::new());
        }
        let mut objects = self.objects.clone();
        for (kind, id) in deletes {
            objects.remove(&(*kind, id.clone()));
        }
        for (kind, id, value) in puts {
            let ord = (self.objects.get(&(*kind, id.clone())))
                .map_or_else(|| crate::in_place::next_ord(&objects, *kind), |o| o.ord);
            let object = crate::Object {
                ord,
                version: 1,
                value: crate::Json::of(value),
            };
            objects.insert((*kind, id.clone()), object);
        }
        let line = crate::line_of(&objects)?;
        let gone = crate::annotations::orphaned(others.iter().map(|(id, v)| (id, v)), &line);
        Ok(gone.into_iter().map(|id| (Kind::Annotation, id)).collect())
    }

    /// Writes `replica` (an offline working set: its rows, working set and
    /// structures' users) into a new project file at `path` as
    /// [`Session::write_replica`] does, with `meta` beside it, makes its
    /// first revision by `user` with `message` — the export's revision —
    /// and writes `offline` with that revision as its record
    /// ([`OFFLINE_KEY`]). Returns what it holds, the record and the
    /// revision's tree text (what the server keeps).
    pub fn write_offline(
        replica: Replica,
        path: &Path,
        user: &str,
        meta: &[(String, String)],
        mut offline: OfflineMeta,
        message: &str,
    ) -> Result<(PartSummary, OfflineMeta, String), SessionError> {
        let summary = Session::write_replica(replica, path, user, meta)?;
        let mut s = Session::open(path)?;
        let rev: Revision = s.commit(user, message)?;
        let tree = s.read_blob(&rev.tree)?;
        offline.export = rev.id;
        s.conn.set_meta(
            OFFLINE_KEY,
            &serde_json::to_string(&offline).expect("serialises"),
        )?;
        s.checkpoint()?;
        Ok((summary, offline, tree))
    }

    /// The offline working set's record, when this project is one.
    pub fn offline_meta(&self) -> Result<Option<OfflineMeta>, SessionError> {
        match self.conn.meta(OFFLINE_KEY)? {
            Some(t) => serde_json::from_str(&t)
                .map(Some)
                .map_err(|e| SessionError::Store(format!("{OFFLINE_KEY}: {e}"))),
            None => Ok(None),
        }
    }

    /// The other lines' neighbours an offline working set holds.
    pub fn offline_neighbours(&self) -> Result<Vec<NeighbourLine>, SessionError> {
        match self.conn.meta(NEIGHBOURS_KEY)? {
            Some(t) => serde_json::from_str(&t)
                .map_err(|e| SessionError::Store(format!("{NEIGHBOURS_KEY}: {e}"))),
            None => Ok(Vec::new()),
        }
    }

    /// The bundle of an offline working set's work: the main line's
    /// revisions since the export's revision and the blobs they need that
    /// the export does not hold (the existing bundle format, only the
    /// changes). Refused: not an offline working set, uncommitted changes
    /// (commit them first), nothing committed since the export, a main line
    /// not made from it.
    pub fn offline_bundle(&self) -> Result<Bundle, SessionError> {
        self.offline_bundle_of(MAIN)
    }

    /// [`Self::offline_bundle`] of project line `line` (O17's C4: each
    /// project line of an exported file comes back as a branch of its
    /// own). Refused as there, and for a line that does not come from the
    /// export's revision (a line made apart).
    pub fn offline_bundle_of(&self, line: &str) -> Result<Bundle, SessionError> {
        let meta = self.offline_meta()?.ok_or_else(|| {
            refused("this project is not an offline working set (ohl network export-working-set)")
        })?;
        if self.has_uncommitted(line)? {
            return Err(refused(format!(
                "branch \"{line}\" has changes not committed: commit them first (they would not \
                 come back)"
            )));
        }
        let head = self
            .branch_revision(line)?
            .ok_or_else(|| refused(format!("branch \"{line}\" has no revision")))?;
        if head == meta.export {
            return Err(refused(format!(
                "nothing was committed on branch \"{line}\" since the export: commit your work \
                 first"
            )));
        }
        let ancestors = self.ancestors(&head)?;
        if !ancestors.contains_key(&meta.export) {
            return Err(refused(format!(
                "branch \"{line}\" does not come from the export's revision {}",
                short(&meta.export)
            )));
        }
        let before = self.ancestors(&meta.export)?;
        let mut revisions: Vec<Revision> = self
            .revisions()?
            .into_iter()
            .filter(|r| ancestors.contains_key(&r.id) && !before.contains_key(&r.id))
            .collect();
        revisions.reverse();
        let base_tree = self.read_blob(&self.revision(&meta.export)?.tree)?;
        let held = tree_object_hashes(&base_tree)?;
        let base_libs: BTreeSet<String> = crate::trees::TreeBlob::parse(&base_tree)?
            .libraries()
            .values()
            .map(crate::trees::hex)
            .collect();
        let mut blobs = BTreeMap::new();
        let read = |h: &str| self.read_blob(h);
        let mut nodes = crate::trees::Stored::new(&read);
        for r in &revisions {
            let text = self.read_blob(&r.tree)?;
            let tree = crate::trees::TreeBlob::parse(&text)?;
            blobs.insert(r.tree.clone(), text);
            if let crate::trees::TreeBlob::Split {
                objects: Some(top), ..
            } = &tree
            {
                let mut list = Vec::new();
                crate::trees::node_hashes(&mut nodes, top, &mut list)?;
                for h in list {
                    let h = crate::trees::hex(&h);
                    if !blobs.contains_key(&h) {
                        blobs.insert(h.clone(), self.read_blob(&h)?);
                    }
                }
            }
            // An object as exported (the same JSON under the same id)
            // stays behind; every other value travels.
            let named: Vec<String> = crate::trees::all_entries(&mut nodes, &tree)?
                .into_iter()
                .filter(|(k, id, _, h)| held.get(&(*k, id.clone())) != Some(&crate::trees::hex(h)))
                .map(|e| crate::trees::hex(&e.3))
                .chain(
                    tree.libraries()
                        .values()
                        .map(crate::trees::hex)
                        .filter(|h| !base_libs.contains(h)),
                )
                .collect();
            for h in named {
                if !blobs.contains_key(&h) {
                    blobs.insert(h.clone(), self.read_blob(&h)?);
                }
            }
        }
        Ok(Bundle {
            format: BUNDLE_FILE_FORMAT.into(),
            version: BUNDLE_FILE_VERSION,
            branch: if line == MAIN {
                format!("offline {} {}", meta.model, meta.user)
            } else {
                format!("offline {} {} {line}", meta.model, meta.user)
            },
            head,
            revisions,
            blobs,
            plugins: self.offline_plugins()?,
        })
    }
}
