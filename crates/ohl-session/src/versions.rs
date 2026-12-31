// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Version control of the project (DESIGN_GOALS §7, ADR-0010).
//!
//! A **revision** is an immutable state of the project — the line's
//! objects (with their place among their kind) and the library files —
//! with its parents, author, time and message. States are stored by
//! content: every object, library text and **tree** (the list of a
//! state's objects and files with the hashes of their contents) is a
//! **blob** keyed by its SHA-256 and kept once (zstd), however many
//! revisions share it. A revision's id is the SHA-256 of its tree, parents,
//! author and message (not its time): the same in the server's file, in
//! every replica and in an offline copy.
//!
//! **Branches** are named heads (`main` first, empty until the first
//! commit); the **working state** — the session's line and libraries,
//! changed by logged commands — belongs to the current branch (the head).
//! A **tag** names a revision for good (e.g. `IFC rev B`).
//!
//! - [`Session::commit`] records the working state as a revision on the
//!   current branch.
//! - [`Session::checkout`] makes a branch (or a revision, detached) the
//!   working state: one logged, undoable command; refused while the
//!   working state has uncommitted changes.
//! - [`diff`] lists the objects and library files added, removed and
//!   changed between two states, field by field; [`crate::impact`] solves
//!   the touched sections on both sides.
//! - [`Session::merge`] merges another branch into the current one: by
//!   object and field against their common ancestor; changes that do not
//!   overlap merge by themselves, overlapping ones are listed as
//!   [`Conflict`]s and settled by choosing a side for each.
//! - [`Session::revert`] makes a new revision undoing another's changes.
//! - [`Session::export_bundle`] / [`Session::import_bundle`] carry a
//!   branch from an offline copy of the project back into it.
//!
//! Not under version control: point clouds, surfaces, project settings,
//! users and the operation log itself (each revision records the log
//! entry it was made after).
//!
//! Tables (schema 2):
//!
//! ```sql
//! vc_blob(hash PRIMARY KEY, data)                    -- zstd of the text
//! vc_revision(id PRIMARY KEY, parents, author, time, message, tree, seq)
//! vc_ref(name PRIMARY KEY, kind, revision, protected, user, time, note,
//!        description, base)                       -- base: [`crate::lines`]
//! ols_meta('vc_head')                                -- branch:NAME, the line the file opens on
//! ```

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::sync::Arc;

use ohl_line::Line;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::store::{RevisionRow, Store};
use crate::{Applied, Command, Kind, Object, Role, Session, SessionError, line_of, refused};

/// The first branch of every project.
pub const MAIN: &str = "main";

/// zstd level of the blobs.
const LEVEL: i32 = 3;

/// Blobs asked for and written together ([`Session::write_blobs`]).
pub(crate) const BLOB_BATCH: usize = 2000;

/// A state of the project under version control.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// The line's objects by kind and id: place among their kind, JSON
    /// (shared with the session's and other states' — a state is made
    /// and merged without copying the objects' data).
    pub objects: BTreeMap<(Kind, String), (i64, crate::Json)>,
    /// Library files by kind and name: their text.
    pub libraries: BTreeMap<(String, String), String>,
}

impl State {
    /// The state of a project line's objects: its library files apart
    /// (by kind and name), as revisions keep them.
    pub(crate) fn of_objects(objects: &BTreeMap<(Kind, String), crate::Object>) -> Self {
        let mut state = State {
            objects: objects
                .iter()
                .filter(|((k, _), _)| *k != Kind::Library)
                .map(|(k, o)| (k.clone(), (o.ord, o.value.clone())))
                .collect(),
            libraries: BTreeMap::new(),
        };
        for ((k, _), o) in objects {
            if *k == Kind::Library
                && let Some((kind, name, text)) = crate::library_entry_of(&o.value)
            {
                state.libraries.insert((kind, name), text);
            }
        }
        state
    }

    /// The line of this state, validated.
    pub fn line(&self) -> Result<Line, SessionError> {
        let objects: BTreeMap<(Kind, String), Object> = self
            .objects
            .iter()
            .map(|(k, (ord, value))| {
                (
                    k.clone(),
                    Object {
                        ord: *ord,
                        version: 1,
                        value: value.clone(),
                    },
                )
            })
            .collect();
        line_of(&objects)
    }

    /// The objects `keys` of this state (its library files left out).
    pub fn only(&self, keys: &BTreeSet<(Kind, String)>) -> State {
        State {
            objects: keys
                .iter()
                .filter_map(|k| self.objects.get(k).map(|v| (k.clone(), v.clone())))
                .collect(),
            libraries: BTreeMap::new(),
        }
    }

    /// The texts of the library files of one kind, by name.
    pub fn library_files(&self, kind: &str) -> Vec<(&str, &str)> {
        self.libraries
            .iter()
            .filter(|((k, _), _)| k == kind)
            .map(|((_, n), t)| (n.as_str(), t.as_str()))
            .collect()
    }
}

/// A revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    /// Id: SHA-256 of tree, parents, author and message (hexadecimal).
    pub id: String,
    /// Parents: none for the first, two for a merge.
    pub parents: Vec<String>,
    /// Who made it.
    pub author: String,
    /// When (UTC).
    pub time: String,
    /// Why.
    pub message: String,
    /// Hash of its tree.
    pub tree: String,
    /// Last operation log entry when it was made.
    pub seq: i64,
}

impl Revision {
    /// The first ten characters of the id.
    pub fn short(&self) -> &str {
        short(&self.id)
    }
}

/// The first ten characters of a revision id.
pub fn short(id: &str) -> &str {
    id.get(..10).unwrap_or(id)
}

/// What the working state belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Head {
    /// A branch: commits move it.
    Branch(String),
    /// A revision checked out by id or tag: commits are refused.
    Detached(String),
}

/// Branch or tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefKind {
    /// A branch (moves with commits).
    Branch,
    /// A tag (fixed).
    Tag,
}

/// A named branch or tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ref {
    /// Name.
    pub name: String,
    /// Branch or tag.
    pub kind: RefKind,
    /// The revision it names (`None`: a branch without commits yet).
    pub revision: Option<String>,
    /// Protected branch: changed only by admins or approved reviews.
    pub protected: bool,
    /// Who made it.
    pub user: String,
    /// When (UTC).
    pub time: String,
    /// Note (tags).
    pub note: String,
}

/// How an object or library file differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    /// Only in the second state.
    Added,
    /// Only in the first state.
    Removed,
    /// In both, different.
    Changed,
}

impl Change {
    /// `added`, `removed` or `changed`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Changed => "changed",
        }
    }
}

/// A field changed: its path in the object's JSON (`position`,
/// `stringing.tension`; `(order)`: its place among its kind).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldChange {
    /// Path.
    pub path: String,
    /// Before (`None`: absent).
    pub before: Option<Value>,
    /// After (`None`: absent).
    pub after: Option<Value>,
}

/// An object that differs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObjectChange {
    /// Kind.
    pub kind: Kind,
    /// Id.
    pub id: String,
    /// How.
    pub change: Change,
    /// Fields changed (changed objects).
    pub fields: Vec<FieldChange>,
}

/// A library file that differs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryChange {
    /// Library kind (`cables`, `structures`…).
    pub kind: String,
    /// File name.
    pub name: String,
    /// How.
    pub change: Change,
    /// Lines only in the first / only in the second text.
    pub lines: (usize, usize),
}

/// Differences between two states.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Diff {
    /// Objects, by kind and id.
    pub objects: Vec<ObjectChange>,
    /// Library files, by kind and name.
    pub libraries: Vec<LibraryChange>,
}

impl Diff {
    /// Whether the states are the same.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty() && self.libraries.is_empty()
    }

    /// The objects that differ.
    pub fn keys(&self) -> Vec<(Kind, String)> {
        self.objects
            .iter()
            .map(|o| (o.kind, o.id.clone()))
            .collect()
    }

    /// In words: `3 objects changed, 1 added; 1 library file changed`.
    pub fn summary(&self) -> String {
        if self.is_empty() {
            return "no differences".into();
        }
        let count = |changes: &mut dyn Iterator<Item = Change>| {
            let mut n = BTreeMap::new();
            for c in changes {
                *n.entry(c.as_str()).or_insert(0usize) += 1;
            }
            n.iter()
                .map(|(c, n)| format!("{n} {c}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut parts = Vec::new();
        if !self.objects.is_empty() {
            parts.push(format!(
                "objects: {}",
                count(&mut self.objects.iter().map(|o| o.change))
            ));
        }
        if !self.libraries.is_empty() {
            parts.push(format!(
                "library files: {}",
                count(&mut self.libraries.iter().map(|l| l.change))
            ));
        }
        parts.join("; ")
    }
}

/// The working state compared with the head.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    /// The head.
    pub head: Head,
    /// The head's revision (`None`: no commit yet).
    pub revision: Option<String>,
    /// Uncommitted changes (head revision → working state).
    pub changes: Diff,
    /// Routes hold other library releases of their own than at the head
    /// ([`crate::revision_releases`]): a commit records which.
    pub releases: bool,
}

impl Status {
    /// Whether a commit has nothing to record.
    pub fn is_clean(&self) -> bool {
        self.changes.is_empty() && !self.releases
    }

    /// What is not committed, in words.
    pub fn summary(&self) -> String {
        match (self.releases, self.changes.is_empty()) {
            (false, _) => self.changes.summary(),
            (true, true) => RELEASES_CHANGED.into(),
            (true, false) => format!("{}; {RELEASES_CHANGED}", self.changes.summary()),
        }
    }
}

/// In [`Status::summary`]: routes hold other library releases.
const RELEASES_CHANGED: &str = "library releases of routes changed";

/// Which side of a merge to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The current branch's.
    Ours,
    /// The branch merged in.
    Theirs,
    /// Both objects, where each side made one under the same id
    /// ([`Conflict::keep_both`]): the other side's under an id of its own,
    /// what refers to it there following. Elsewhere: no choice.
    Both,
}

impl Side {
    /// Parses `ours`, `theirs` or `both`.
    pub fn parse(s: &str) -> Result<Self, SessionError> {
        match s {
            "ours" => Ok(Self::Ours),
            "theirs" => Ok(Self::Theirs),
            "both" => Ok(Self::Both),
            other => Err(refused(format!(
                "\"{other}\": ours, theirs or (an object made on both sides under one id) both"
            ))),
        }
    }
}

/// Choices settling conflicts: [`Conflict::key`] (or an object's
/// `kind:id`, for all its fields) → side.
pub type Choices = BTreeMap<String, Side>;

/// Both sides changed the same object (or field, or library file)
/// differently.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conflict {
    /// Key to choose by: `structure:T3` (the whole object),
    /// `structure:T3/position` (a field), `library:cables/x.ohlw`.
    pub key: String,
    /// In words.
    pub what: String,
    /// In the common ancestor (`None`: absent).
    pub base: Option<Value>,
    /// On the current branch.
    pub ours: Option<Value>,
    /// On the branch merged in.
    pub theirs: Option<Value>,
    /// The side chosen, if any.
    pub chosen: Option<Side>,
    /// Each side made an object under this id (none in the common
    /// ancestor): both can be kept ([`Side::Both`]), the other side's
    /// under this id.
    pub keep_both: Option<String>,
}

impl Conflict {
    /// Its object's key and its field's path: `structure:T3` and
    /// `position` of `structure:T3/position` (`None`: the whole object).
    /// Told with the conflict's words, an id being free to hold a `/`.
    pub fn split_key(&self) -> (&str, Option<&str>) {
        if self.key.starts_with("library:") {
            return (&self.key, None);
        }
        for (i, _) in self.key.match_indices('/') {
            let (object, path) = (&self.key[..i], &self.key[i + 1..]);
            if self.what.strip_suffix(path).map(str::trim_end)
                == Some(object.replacen(':', " ", 1).as_str())
            {
                return (object, Some(path));
            }
        }
        (&self.key, None)
    }
}

/// What a merge does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeKind {
    /// The other side is already contained: nothing to do.
    UpToDate,
    /// The current branch is behind: it moves to the other revision.
    FastForward,
    /// A merge revision with two parents.
    ThreeWay,
}

/// A merge worked out without changing anything.
#[derive(Debug, Clone, PartialEq)]
pub struct MergePlan {
    /// The current branch's revision.
    pub ours: Option<String>,
    /// The revision merged in.
    pub theirs: String,
    /// Their common ancestor.
    pub base: Option<String>,
    /// What the merge does.
    pub kind: MergeKind,
    /// Conflicts (with the choices given).
    pub conflicts: Vec<Conflict>,
    /// What the merge changes in the working state.
    pub changes: Diff,
    /// Why the merged line is not valid (all conflicts chosen), if so.
    pub problem: Option<String>,
    /// What to know about the plan (e.g. a history that crosses: which of
    /// its latest common revisions the merge is made against).
    pub notes: Vec<String>,
    /// The merged state (unresolved conflicts: ours).
    pub merged: State,
    /// Worked out from what differs (split trees, [`crate::trees`]): the
    /// objects that may differ between the working state and `merged`.
    /// The merged line is then validated where it changes when the merge
    /// is carried out, as a command is (phase 3, `in_place`), not whole
    /// here (`problem` says only what was found without it). `None`: the
    /// whole states compared, the merged line validated whole.
    pub local: Option<BTreeSet<(Kind, String)>>,
}

impl MergePlan {
    /// Conflicts without a choice.
    pub fn unresolved(&self) -> Vec<&Conflict> {
        self.conflicts
            .iter()
            .filter(|c| c.chosen.is_none())
            .collect()
    }
}

/// What a merge did.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeOutcome {
    /// What it did.
    pub kind: MergeKind,
    /// The merge revision (three-way merges).
    pub revision: Option<Revision>,
    /// The working state's change (a logged command), if any.
    pub applied: Option<Applied>,
    /// Library files changed in the working state.
    pub libraries_changed: bool,
}

/// What deleting a branch or tag drops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefDeletion {
    /// The branch or tag.
    pub name: String,
    /// Branch or tag.
    pub kind: RefKind,
    /// Its revision.
    pub revision: Option<String>,
    /// Revisions reachable only through it: they stay in the file, by id.
    pub only_here: usize,
    /// Open reviews of it, closed with it.
    pub reviews: Vec<i64>,
}

impl std::fmt::Display for RefDeletion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            RefKind::Branch => "branch",
            RefKind::Tag => "tag",
        };
        write!(
            f,
            "delete {kind} \"{}\" (at {})",
            self.name,
            self.revision.as_deref().map(short).unwrap_or("no revision")
        )?;
        if self.only_here > 0 {
            write!(
                f,
                "; {} revision(s) only on it stay in the file, reachable by id (a branch made at {} brings them back)",
                self.only_here,
                self.revision.as_deref().map(short).unwrap_or("")
            )?;
        }
        if !self.reviews.is_empty() {
            let ids: Vec<String> = self.reviews.iter().map(|r| format!("#{r}")).collect();
            write!(f, "; open reviews closed: {}", ids.join(", "))?;
        }
        Ok(())
    }
}

/// A branch carried between copies of a project (offline work).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    /// `ohl-bundle`.
    pub format: String,
    /// 1.
    pub version: u32,
    /// The branch's name.
    pub branch: String,
    /// Its revision.
    pub head: String,
    /// Its revisions, parents first.
    pub revisions: Vec<Revision>,
    /// The blobs they use: hash → text.
    pub blobs: BTreeMap<String, String>,
    /// An offline working set's bundle (2026-12-08): the plugins it was
    /// worked on with ([`crate::plugin_set::OFFLINE_PLUGINS_KEY`]); the
    /// network refuses it when one of its line's plugin set differs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<crate::plugin_set::PluginHave>,
}

/// Format id of bundles.
pub const BUNDLE_FILE_FORMAT: &str = "ohl-bundle";
/// Newest bundle version read.
pub const BUNDLE_FILE_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tree {
    /// The objects: kind, id, place, value hash.
    pub(crate) objects: Vec<(Kind, String, i64, String)>,
    /// The library files: kind, name, text hash.
    pub(crate) libraries: Vec<(String, String, String)>,
}

/// JSON with the keys of every object sorted: the text hashed.
pub fn canonical(v: &Value) -> String {
    fn write(v: &Value, out: &mut String) {
        match v {
            Value::Object(m) => {
                let mut keys: Vec<&String> = m.keys().collect();
                keys.sort();
                out.push('{');
                for (k, key) in keys.into_iter().enumerate() {
                    if k > 0 {
                        out.push(',');
                    }
                    out.push_str(&Value::String(key.clone()).to_string());
                    out.push(':');
                    write(&m[key], out);
                }
                out.push('}');
            }
            Value::Array(a) => {
                out.push('[');
                for (k, x) in a.iter().enumerate() {
                    if k > 0 {
                        out.push(',');
                    }
                    write(x, out);
                }
                out.push(']');
            }
            other => out.push_str(&other.to_string()),
        }
    }
    let mut out = String::new();
    write(v, &mut out);
    out
}

/// SHA-256 of a text, hexadecimal.
pub fn hash(text: &str) -> String {
    ohl_core::text::hex(&Sha256::digest(text.as_bytes()))
}

/// The tree of a state and the blobs it needs (hash → text).
pub(crate) fn tree_of(state: &State) -> (Tree, BTreeMap<String, String>) {
    let mut blobs = BTreeMap::new();
    let mut tree = Tree::default();
    for ((kind, id), (ord, value)) in &state.objects {
        let text = value.text().into_owned();
        let h = hash(&text);
        tree.objects.push((*kind, id.clone(), *ord, h.clone()));
        blobs.insert(h, text);
    }
    for ((kind, name), text) in &state.libraries {
        let h = hash(text);
        tree.libraries.push((kind.clone(), name.clone(), h.clone()));
        blobs.insert(h, text.clone());
    }
    (tree, blobs)
}

/// A flat tree's text as [`canonical`] writes its JSON (kept to test
/// [`tree_text`] against).
#[cfg(test)]
pub(crate) fn tree_text_of_json(tree: &Tree) -> String {
    canonical(&crate::json(tree))
}

/// A JSON string, escaped as [`canonical`] writes it.
fn push_json(out: &mut String, s: &str) {
    out.push_str(&Value::String(s.to_owned()).to_string());
}

/// A flat tree's text, written directly: the same bytes as [`canonical`]
/// of its JSON (`{"libraries":[…],"objects":[…]}`, tested), without the
/// JSON values in between (R2's question 22).
pub(crate) fn tree_text(tree: &Tree) -> String {
    let mut out = String::with_capacity(32 + tree.objects.len() * 112);
    out.push_str("{\"libraries\":[");
    for (k, (kind, name, h)) in tree.libraries.iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push('[');
        push_json(&mut out, kind);
        out.push(',');
        push_json(&mut out, name);
        out.push(',');
        push_json(&mut out, h);
        out.push(']');
    }
    out.push_str("],\"objects\":[");
    for (k, (kind, id, ord, h)) in tree.objects.iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push('[');
        push_json(&mut out, kind.as_str());
        out.push(',');
        push_json(&mut out, id);
        out.push(',');
        out.push_str(&ord.to_string());
        out.push(',');
        push_json(&mut out, h);
        out.push(']');
    }
    out.push_str("]}");
    out
}

/// The hash of `state`'s tree: a revision's `tree` when equal.
#[cfg(test)]
pub(crate) fn state_hash(state: &State) -> String {
    hash(&tree_text(&tree_of(state).0))
}

pub(crate) fn revision_id(tree: &str, parents: &[String], author: &str, message: &str) -> String {
    hash(&canonical(&serde_json::json!({
        "tree": tree,
        "parents": parents,
        "author": author,
        "message": message,
    })))
}

/// Paths of the leaves of a JSON value (objects recursed, arrays and
/// empty objects are leaves).
fn flatten(v: &Value) -> BTreeMap<Vec<String>, Value> {
    fn walk(v: &Value, path: &mut Vec<String>, out: &mut BTreeMap<Vec<String>, Value>) {
        match v {
            Value::Object(m) if !m.is_empty() => {
                for (k, x) in m {
                    path.push(k.clone());
                    walk(x, path, out);
                    path.pop();
                }
            }
            other => {
                out.insert(path.clone(), other.clone());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(v, &mut Vec::new(), &mut out);
    out
}

/// The value of leaves by path (`None`: the paths do not fit together).
fn unflatten(leaves: &BTreeMap<Vec<String>, Value>) -> Option<Value> {
    fn build(leaves: &[(&[String], &Value)]) -> Option<Value> {
        if let [(path, v)] = leaves
            && path.is_empty()
        {
            return Some((*v).clone());
        }
        let mut map = serde_json::Map::new();
        let mut k = 0;
        while k < leaves.len() {
            let (path, _) = leaves[k];
            let key = path.first()?;
            let group: Vec<(&[String], &Value)> = leaves[k..]
                .iter()
                .take_while(|(p, _)| p.first() == Some(key))
                .map(|(p, v)| (&p[1..], *v))
                .collect();
            k += group.len();
            // A leaf and deeper paths under the same key do not fit.
            if group.len() > 1 && group.iter().any(|(p, _)| p.is_empty()) {
                return None;
            }
            map.insert(key.clone(), build(&group)?);
        }
        Some(Value::Object(map))
    }
    let list: Vec<(&[String], &Value)> = leaves.iter().map(|(p, v)| (&p[..], v)).collect();
    if list.is_empty() {
        return Some(Value::Object(Default::default()));
    }
    build(&list)
}

fn path_text(path: &[String]) -> String {
    path.join(".")
}

/// Lines only in `a` and only in `b` (as multisets).
fn line_changes(a: &str, b: &str) -> (usize, usize) {
    let mut count: BTreeMap<&str, i64> = BTreeMap::new();
    for l in a.lines() {
        *count.entry(l).or_default() += 1;
    }
    for l in b.lines() {
        *count.entry(l).or_default() -= 1;
    }
    let removed = count
        .values()
        .filter(|n| **n > 0)
        .map(|n| *n as usize)
        .sum();
    let added = count
        .values()
        .filter(|n| **n < 0)
        .map(|n| (-*n) as usize)
        .sum();
    (removed, added)
}

/// The differences from state `a` to state `b`.
pub fn diff(a: &State, b: &State) -> Diff {
    let mut out = Diff::default();
    let keys: BTreeSet<&(Kind, String)> = a.objects.keys().chain(b.objects.keys()).collect();
    for key in keys {
        let (kind, id) = (key.0, key.1.clone());
        match (a.objects.get(key), b.objects.get(key)) {
            (None, Some(_)) => out.objects.push(ObjectChange {
                kind,
                id,
                change: Change::Added,
                fields: vec![],
            }),
            (Some(_), None) => out.objects.push(ObjectChange {
                kind,
                id,
                change: Change::Removed,
                fields: vec![],
            }),
            (Some((oa, va)), Some((ob, vb))) if oa != ob || va != vb => {
                let mut fields = Vec::new();
                if va != vb {
                    let (fa, fb) = (flatten(&va.value()), flatten(&vb.value()));
                    let paths: BTreeSet<&Vec<String>> = fa.keys().chain(fb.keys()).collect();
                    for p in paths {
                        let (x, y) = (fa.get(p), fb.get(p));
                        if x != y {
                            fields.push(FieldChange {
                                path: path_text(p),
                                before: x.cloned(),
                                after: y.cloned(),
                            });
                        }
                    }
                }
                if oa != ob {
                    fields.push(FieldChange {
                        path: "(order)".into(),
                        before: Some(Value::from(*oa)),
                        after: Some(Value::from(*ob)),
                    });
                }
                out.objects.push(ObjectChange {
                    kind,
                    id,
                    change: Change::Changed,
                    fields,
                });
            }
            _ => {}
        }
    }
    let names: BTreeSet<&(String, String)> = a.libraries.keys().chain(b.libraries.keys()).collect();
    for key in names {
        let (ta, tb) = (a.libraries.get(key), b.libraries.get(key));
        let change = match (ta, tb) {
            (None, Some(_)) => Change::Added,
            (Some(_), None) => Change::Removed,
            (Some(x), Some(y)) if x != y => Change::Changed,
            _ => continue,
        };
        out.libraries.push(LibraryChange {
            kind: key.0.clone(),
            name: key.1.clone(),
            change,
            lines: line_changes(ta.map_or("", |t| t), tb.map_or("", |t| t)),
        });
    }
    out
}

pub(crate) fn object_key(kind: Kind, id: &str) -> String {
    format!("{}:{id}", kind.as_str())
}

/// Three-way merge of `ours` and `theirs` from `base`, by object and field;
/// conflicts settled by `choices` (unsettled: ours kept).
pub fn merge_states(
    base: &State,
    ours: &State,
    theirs: &State,
    choices: &Choices,
) -> (State, Vec<Conflict>) {
    merge_states_with(base, ours, theirs, &Patch::new(), choices)
}

/// Objects of the other side as a merge takes them instead of the state's
/// own: replaced or added (`Some`), or gone (`None`) — the few a
/// [`keep_both`] renames, laid over the state (which is not copied).
pub type Patch = BTreeMap<(Kind, String), Option<(i64, crate::Json)>>;

/// The kinds two sides can both keep under one id ([`Side::Both`]): those
/// the rename command renames, what refers to them following.
pub(crate) const KEPT_BOTH: [Kind; 7] = [
    Kind::Structure,
    Kind::Section,
    Kind::Jumper,
    Kind::Spacer,
    Kind::Route,
    Kind::Alignment,
    Kind::AlignmentPoint,
];

/// `id (2)`, `id (3)`…: the first that is no object of `kind` in any of
/// the states nor in `patch` (the import's naming of an object kept
/// beside another).
fn free_id(kind: Kind, id: &str, states: [&State; 3], patch: &Patch) -> String {
    (2..)
        .map(|k| format!("{id} ({k})"))
        .find(|c| {
            let key = (kind, c.clone());
            !patch.contains_key(&key) && states.iter().all(|s| !s.objects.contains_key(&key))
        })
        .expect("an id is free")
}

/// The other side's objects renamed for the objects made on both sides
/// under one id that `choices` keep both of ([`Side::Both`]): each such
/// object of `theirs` under a free id (`T13 (2)`), what refers to it in
/// `theirs` following (the rename command's rule,
/// `rename_references`) — as a [`Patch`] for
/// [`merge_states_with`], and the conflicts so settled. `theirs_line`:
/// the line of `theirs` where the caller holds it (else it is read from
/// the state, only when a choice asks for it).
pub fn keep_both(
    base: &State,
    ours: &State,
    theirs: &State,
    theirs_line: Option<&Line>,
    choices: &Choices,
) -> Result<(Patch, Vec<Conflict>), SessionError> {
    let wanted: Vec<&(Kind, String)> = theirs
        .objects
        .keys()
        .filter(|k| {
            KEPT_BOTH.contains(&k.0)
                && choices.get(&object_key(k.0, &k.1)) == Some(&Side::Both)
                && !base.objects.contains_key(*k)
                && ours
                    .objects
                    .get(*k)
                    .is_some_and(|o| o.1 != theirs.objects[*k].1)
        })
        .collect();
    let mut patch = Patch::new();
    let mut settled = Vec::new();
    if wanted.is_empty() {
        return Ok((patch, settled));
    }
    let mut read: Option<Line> = None;
    for (n, key) in wanted.into_iter().enumerate() {
        let (kind, id) = (key.0, &key.1);
        // The line the references are found in: theirs as it is, and
        // after a first rename with that rename in it (a second object
        // kept both — rare: the state with the patch, read again).
        let line: &Line = if n == 0 {
            match theirs_line {
                Some(l) => l,
                None => read.insert(theirs.line()?),
            }
        } else {
            let mut patched = theirs.clone();
            for (k, v) in &patch {
                match v {
                    Some(v) => patched.objects.insert(k.clone(), v.clone()),
                    None => patched.objects.remove(k),
                };
            }
            read.insert(patched.line()?)
        };
        let new_id = free_id(kind, id, [base, ours, theirs], &patch);
        let (ord, value) = &theirs.objects[key];
        let mut out = Vec::new();
        crate::rename_references(line, kind, id, &new_id, &mut out)?;
        let mut renamed = value.value();
        renamed["id"] = Value::String(new_id.clone());
        patch.insert(
            (kind, new_id.clone()),
            Some((*ord, crate::Json::of(&renamed))),
        );
        patch.insert(key.clone(), None);
        for c in out {
            match c {
                Command::Put {
                    kind,
                    id,
                    value,
                    ord,
                } => {
                    let k = (kind, id);
                    let place = ord
                        .or_else(|| match patch.get(&k) {
                            Some(p) => p.as_ref().map(|p| p.0),
                            None => theirs.objects.get(&k).map(|o| o.0),
                        })
                        .unwrap_or(0);
                    patch.insert(k, Some((place, crate::Json::of(&value))));
                }
                Command::Delete { kind, id, .. } => {
                    patch.insert((kind, id), None);
                }
                other => {
                    return Err(SessionError::Store(format!(
                        "keeping both {} {id}: unexpected {other:?}",
                        kind.as_str()
                    )));
                }
            }
        }
        settled.push(Conflict {
            key: object_key(kind, id),
            what: format!("{} {id}", kind.as_str()),
            base: None,
            ours: ours.objects.get(key).map(|o| o.1.value()),
            theirs: Some(value.value()),
            chosen: Some(Side::Both),
            keep_both: Some(new_id),
        });
    }
    Ok((patch, settled))
}

/// `theirs` with `patch` laid over it.
fn patched<'a>(theirs: &'a State, patch: &Patch) -> std::borrow::Cow<'a, State> {
    let mut out = std::borrow::Cow::Borrowed(theirs);
    for (k, v) in patch {
        match v {
            Some(v) => out.to_mut().objects.insert(k.clone(), v.clone()),
            None => out.to_mut().objects.remove(k),
        };
    }
    out
}

/// [`merge_states`] with `patch` laid over `theirs` ([`keep_both`]). Where a
/// side gave ids of `base` to other objects, by the objects and not by their
/// ids (`crate::renumbered`): the merged objects may then have ids none of
/// the three states has.
pub fn merge_states_with(
    base: &State,
    ours: &State,
    theirs: &State,
    patch: &Patch,
    choices: &Choices,
) -> (State, Vec<Conflict>) {
    let whole = patched(theirs, patch);
    let Some(names) = crate::renumbered::names(base, ours, &whole) else {
        return merge_by_id(base, ours, theirs, patch, choices);
    };
    crate::renumbered::merge(base, ours, &whole, &names, choices, |b, o, t| {
        let (mut merged, mut conflicts) = merge_by_id(b, o, t, &Patch::new(), choices);
        crate::shared::connections_broken(b, o, t, &mut merged, &mut conflicts, choices, true);
        (merged, conflicts)
    })
}

/// [`merge_states_with`], an object of one id the same object everywhere.
fn merge_by_id(
    base: &State,
    ours: &State,
    theirs: &State,
    patch: &Patch,
    choices: &Choices,
) -> (State, Vec<Conflict>) {
    let mut merged = State::default();
    let mut conflicts = Vec::new();
    let keys: BTreeSet<&(Kind, String)> = base
        .objects
        .keys()
        .chain(ours.objects.keys())
        .chain(theirs.objects.keys())
        .chain(patch.keys())
        .collect();
    let their = |key: &(Kind, String)| match patch.get(key) {
        Some(p) => p.as_ref(),
        None => theirs.objects.get(key),
    };
    // Objects one side renamed and the other changed (2026-11-10): the
    // change goes onto the new id. Before, it was "deleted against
    // changed": taking the change brought the old object back beside the
    // renamed one, keeping the deletion lost the change unsaid.
    let renamed_ours = renames(base, |k| ours.objects.get(k), ours.objects.iter());
    let renamed_theirs = renames(
        base,
        their,
        theirs
            .objects
            .iter()
            .filter(|(k, _)| !patch.contains_key(*k))
            .chain(patch.iter().filter_map(|(k, v)| Some((k, v.as_ref()?)))),
    );
    let mut moved: Vec<((Kind, String), Placed)> = Vec::new();
    for key in keys {
        // Renamed here, changed there: the changed value under the new id
        // (at the renamed object's place), the old id gone.
        let onto = |to: &String, changed: Option<&Placed>, renamed: Option<&Placed>| {
            let (changed, renamed) = (changed?, renamed?);
            let mut value = changed.1.value();
            value["id"] = Value::String(to.clone());
            Some(((key.0, to.clone()), (renamed.0, crate::Json::of(&value))))
        };
        if let Some(to) = renamed_ours.get(key)
            && let Some(b) = base.objects.get(key)
            && their(key).is_some_and(|t| !same(Some(&b.1), Some(&t.1)))
            && let Some(m) = onto(to, their(key), ours.objects.get(&(key.0, to.clone())))
        {
            moved.push(m);
            continue;
        }
        if let Some(to) = renamed_theirs.get(key)
            && let Some(b) = base.objects.get(key)
            && ours
                .objects
                .get(key)
                .is_some_and(|o| !same(Some(&b.1), Some(&o.1)))
            && let Some(m) = onto(to, ours.objects.get(key), their(&(key.0, to.clone())))
        {
            moved.push(m);
            continue;
        }
        let (b, o, t) = (base.objects.get(key), ours.objects.get(key), their(key));
        let (bv, ov, tv) = (b.map(|x| &x.1), o.map(|x| &x.1), t.map(|x| &x.1));
        let okey = object_key(key.0, &key.1);
        let what = format!("{} {}", key.0.as_str(), key.1);
        // The place among its kind, merged as a value is (2026-11-10): the
        // side that moved it; both moved it differently: ours (an order
        // is not worth a conflict). Before, a side that changed only the
        // value took its unmoved place with it, losing the other's move.
        let ord = |o: Option<&Placed>, t: Option<&Placed>| match (o, t) {
            (Some(o), Some(t)) if b.map(|b| b.0) == Some(o.0) => t.0,
            (Some(o), _) => o.0,
            (None, Some(t)) => t.0,
            (None, None) => 0,
        };
        let taken: Option<Placed> = if same(ov, tv) {
            o.or(t)
                .map(|_| (ord(o, t), ov.cloned().expect("same, present")))
        } else if same(bv, ov) {
            t.map(|t| (ord(o, Some(t)), t.1.clone()))
        } else if same(bv, tv) {
            o.map(|o| (ord(Some(o), t), o.1.clone()))
        } else if let (Some(bv), Some(ov), Some(tv)) = (bv, ov, tv) {
            match merge_fields(
                &okey,
                &what,
                &bv.value(),
                &ov.value(),
                &tv.value(),
                choices,
                &mut conflicts,
            ) {
                Some(v) => Some((ord(o, t), crate::Json::of(&v))),
                None => whole_conflict(&okey, &what, b, o, t, choices, &mut conflicts),
            }
        } else {
            let taken = whole_conflict(&okey, &what, b, o, t, choices, &mut conflicts);
            // Made on both sides under one id: both can be kept.
            if b.is_none() && o.is_some() && t.is_some() && KEPT_BOTH.contains(&key.0) {
                conflicts.last_mut().expect("pushed").keep_both =
                    Some(free_id(key.0, &key.1, [base, ours, theirs], patch));
            }
            taken
        };
        if let Some(x) = taken {
            merged.objects.insert(key.clone(), x);
        }
    }
    // (After the loop: the renamed object's own key was taken as added.)
    merged.objects.extend(moved);
    // One side deleted an object, the other — which left it as it was —
    // made or changed something that is on it (2026-11-10): no object was
    // changed on both sides, so there was no conflict, the merged line was
    // not valid and the merge refused with nothing to choose. Now a
    // choice: the deletion (what the other side put on the object is then
    // not taken) or the object kept.
    let deleted: Vec<(&(Kind, String), &Placed, Side)> = base
        .objects
        .iter()
        .filter(|(k, _)| KEPT_BOTH.contains(&k.0) && !merged.objects.contains_key(*k))
        .filter_map(|(k, b)| match (ours.objects.get(k), their(k)) {
            (None, Some(t)) if same(Some(&b.1), Some(&t.1)) => Some((k, b, Side::Ours)),
            (Some(o), None) if same(Some(&b.1), Some(&o.1)) => Some((k, b, Side::Theirs)),
            _ => None,
        })
        .collect();
    for (k, b, deleter) in deleted {
        let of = |side: Side, k: &(Kind, String)| match side {
            Side::Ours => ours.objects.get(k),
            _ => their(k),
        };
        let keeper = match deleter {
            Side::Ours => Side::Theirs,
            _ => Side::Ours,
        };
        // What the keeping side made or changed that is on the object.
        let on_it: Vec<(Kind, String)> = merged
            .objects
            .iter()
            // (Objects of the line: a note on it goes with it, below.)
            .filter(|(m, _)| KEPT_BOTH.contains(&m.0))
            .filter(|(m, v)| {
                of(keeper, m).is_some_and(|x| same(Some(&x.1), Some(&v.1)))
                    && !same(base.objects.get(*m).map(|x| &x.1), Some(&v.1))
                    && refers(&v.1.value(), k.0, &k.1)
            })
            .map(|(m, _)| m.clone())
            .collect();
        if on_it.is_empty() {
            continue;
        }
        let okey = object_key(k.0, &k.1);
        let chosen = one_side(choices.get(&okey));
        let names: Vec<String> = on_it
            .iter()
            .map(|m| format!("{} {}", m.0.as_str(), m.1))
            .collect();
        conflicts.push(Conflict {
            key: okey,
            what: format!(
                "{} {} (deleted on one line; on the other, on it: {})",
                k.0.as_str(),
                k.1,
                names.join(", ")
            ),
            base: Some(b.1.value()),
            ours: (deleter != Side::Ours).then(|| b.1.value()),
            theirs: (deleter != Side::Theirs).then(|| b.1.value()),
            chosen,
            keep_both: None,
        });
        if chosen.unwrap_or(Side::Ours) == deleter {
            // Deleted: what was put on it as the deleting side has it.
            for m in on_it {
                match of(deleter, &m) {
                    Some(x) => merged.objects.insert(m, x.clone()),
                    None => merged.objects.remove(&m),
                };
            }
        } else {
            merged.objects.insert(k.clone(), b.clone());
        }
    }
    let names: BTreeSet<&(String, String)> = base
        .libraries
        .keys()
        .chain(ours.libraries.keys())
        .chain(theirs.libraries.keys())
        .collect();
    for key in names {
        let (b, o, t) = (
            base.libraries.get(key),
            ours.libraries.get(key),
            theirs.libraries.get(key),
        );
        // Changed on both sides: entry by entry where the two texts
        // combine by themselves ([`crate::library_merge`]), else one
        // conflict.
        let by_entry = match (o, t) {
            (Some(o), Some(t)) if o != t && b != Some(t) && b != Some(o) => {
                crate::library_merge::merge(b.map(String::as_str), o, t)
            }
            _ => None,
        };
        if let Some(text) = by_entry {
            merged.libraries.insert(key.clone(), text);
            continue;
        }
        let taken = if o == t || b == t {
            o
        } else if b == o {
            t
        } else {
            let ckey = format!("library:{}/{}", key.0, key.1);
            let lines = |x: Option<&String>| {
                x.map(|x| Value::String(format!("{} lines", x.lines().count())))
            };
            let chosen = one_side(choices.get(&ckey));
            conflicts.push(Conflict {
                key: ckey,
                what: format!("library file {}/{}", key.0, key.1),
                base: lines(b),
                ours: lines(o),
                theirs: lines(t),
                chosen,
                keep_both: None,
            });
            match chosen {
                Some(Side::Theirs) => t,
                _ => o,
            }
        };
        if let Some(text) = taken {
            merged.libraries.insert(key.clone(), text.clone());
        }
    }
    (merged, conflicts)
}

/// Whether the object `value` refers to object `id` of `kind`: a text
/// equal to the id under a name that holds such an id (a section point's
/// or jumper end's `structure`, a spacer end's `section`, an alignment's
/// `route` and `points`, a structure's `routes`, a tap's `jumper`).
fn refers(value: &Value, kind: Kind, id: &str) -> bool {
    let names: &[&str] = match kind {
        Kind::Structure => &["structure"],
        Kind::Section => &["section"],
        Kind::Jumper => &["jumper"],
        Kind::Route => &["route", "routes"],
        Kind::Alignment => &["alignment"],
        Kind::AlignmentPoint => &["points"],
        _ => &[],
    };
    fn walk(v: &Value, under: &str, names: &[&str], id: &str) -> bool {
        match v {
            Value::String(s) => s == id && names.contains(&under),
            Value::Array(a) => a.iter().any(|x| walk(x, under, names, id)),
            Value::Object(o) => o.iter().any(|(k, x)| walk(x, k, names, id)),
            _ => false,
        }
    }
    !names.is_empty() && walk(value, "", names, id)
}

/// The objects of `base` a side renamed: old key → new id. Told by the
/// content: an object of the base the side lacks, and one of the same
/// kind it has and the base lacks, alike in all but their id (a rename
/// with an edit of the same object is not told: it stays a conflict).
/// `side`: the side's object of a key; `all`: its objects. Only the kinds
/// that are renamed ([`KEPT_BOTH`]).
fn renames<'a>(
    base: &State,
    side: impl Fn(&(Kind, String)) -> Option<&'a Placed>,
    all: impl Iterator<Item = (&'a (Kind, String), &'a Placed)>,
) -> BTreeMap<(Kind, String), String> {
    let gone: Vec<(&(Kind, String), &Placed)> = base
        .objects
        .iter()
        .filter(|(k, _)| KEPT_BOTH.contains(&k.0) && side(k).is_none())
        .collect();
    let mut out = BTreeMap::new();
    if gone.is_empty() {
        return out;
    }
    let alike = |a: &Value, b: &Value| match (a.as_object(), b.as_object()) {
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| k == "id" || b.get(k).is_some_and(|w| w == v))
        }
        _ => false,
    };
    for (k, v) in all.filter(|(k, _)| !base.objects.contains_key(*k)) {
        if let Some((old, _)) = gone.iter().find(|(old, b)| {
            old.0 == k.0 && !out.contains_key(*old) && alike(&b.1.value(), &v.1.value())
        }) {
            out.insert((*old).clone(), k.1.clone());
        }
    }
    out
}

/// A choice of one side: [`Side::Both`] where both cannot be kept (a
/// conflict that is not two objects made under one id, or one already
/// renamed by [`keep_both`]) is no choice.
pub(crate) fn one_side(choice: Option<&Side>) -> Option<Side> {
    choice.copied().filter(|s| *s != Side::Both)
}

/// Finishes a merged state whose conflicts are all settled, and says why
/// its line is not valid, if so.
///
/// - **Notes left without their object** (one side deleted a structure,
///   the other put a note on it) go with it, as a deletion by a user takes
///   them ([`crate::annotations::orphaned`]); each is said in `notes`.
/// - The line is checked as any command checks it, and — typed structures
///   taking their wire points from the library files, which merge too —
///   **with its libraries** (one side takes a set off a structure type or
///   deletes the type's file, the other strings a section there; each line
///   is valid, the merged one resolved is not, and failed to solve only
///   later); a string's insulator assembly the same way, also without a
///   typed structure. A problem with the libraries that `ours` has already is not
///   the merge's (a project keeping its types in a folder, not in the
///   file): not reported. The routes on the library releases of their own that
///   `entries` hold, which a merge leaves as they are on this line.
pub(crate) fn settle_merged(
    merged: &mut State,
    ours: &State,
    entries: &[crate::country::RouteEntry],
    notes: &mut Vec<String>,
) -> Option<String> {
    let line = match merged.line() {
        Ok(l) => l,
        Err(e) => return Some(e.to_string()),
    };
    let orphaned = crate::annotations::orphaned(
        merged
            .objects
            .iter()
            .filter(|((k, _), _)| *k == Kind::Annotation)
            .map(|((_, id), (_, v))| (id, v.value()))
            .collect::<Vec<_>>()
            .iter()
            .map(|(id, v)| (*id, v)),
        &line,
    );
    for id in orphaned {
        merged.objects.remove(&(Kind::Annotation, id.clone()));
        notes.push(format!(
            "note {id}: what it was put on is not in the merged line — not taken"
        ));
    }
    if !crate::libraries::needed(&line) {
        return None;
    }
    let resolved = |s: &State| {
        resolved_line_with(s, entries)
            .and_then(|l| l.validate().map(drop).map_err(|e| e.to_string()))
    };
    match resolved(merged) {
        Ok(()) => None,
        Err(e) => resolved(ours)
            .is_ok()
            .then(|| format!("with the merged library files: {e}")),
    }
}

/// What [`settle_merged`] does for a merge worked out from what differs
/// (`keys`): the notes whose objects it changed (or the notes it made or
/// changed) checked against the merged line — read whole only then (a
/// note on an object deleted is not taken); the line itself is validated
/// where it changes when the merge is carried out.
pub(crate) fn settle_local(
    merged: &mut State,
    keys: &BTreeSet<(Kind, String)>,
    notes: &mut Vec<String>,
) -> Option<String> {
    let touched: Vec<(String, Value)> = merged
        .objects
        .range((Kind::Annotation, String::new())..)
        .take_while(|((k, _), _)| *k == Kind::Annotation)
        .filter(|((k, id), (_, v))| {
            keys.contains(&(*k, id.clone()))
                || v.parse::<crate::annotations::Annotation>().is_ok_and(|a| {
                    a.anchors.iter().any(|x| {
                        x.object()
                            .is_some_and(|(k, i)| keys.contains(&(k, i.to_owned())))
                    })
                })
        })
        .map(|((_, id), (_, v))| (id.clone(), v.value()))
        .collect();
    if touched.is_empty() {
        return None;
    }
    let line = match merged.line() {
        Ok(l) => l,
        Err(e) => return Some(e.to_string()),
    };
    for id in crate::annotations::orphaned(touched.iter().map(|(id, v)| (id, v)), &line) {
        merged.objects.remove(&(Kind::Annotation, id.clone()));
        notes.push(format!(
            "note {id}: what it was put on is not in the merged line — not taken"
        ));
    }
    None
}

/// An object of a state: its place among its kind and its JSON (shared).
pub(crate) type Placed = (i64, crate::Json);

/// Whether two objects' values are the same: one and the same (shared
/// between the states — most objects of two lines of one project: no
/// comparison of their data), or equal.
pub(crate) fn same(a: Option<&crate::Json>, b: Option<&crate::Json>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => crate::Json::ptr_eq(a, b) || a == b,
        _ => false,
    }
}

fn whole_conflict(
    okey: &str,
    what: &str,
    b: Option<&Placed>,
    o: Option<&Placed>,
    t: Option<&Placed>,
    choices: &Choices,
    conflicts: &mut Vec<Conflict>,
) -> Option<Placed> {
    let chosen = one_side(choices.get(okey));
    conflicts.push(Conflict {
        key: okey.to_owned(),
        what: what.to_owned(),
        base: b.map(|x| x.1.value()),
        ours: o.map(|x| x.1.value()),
        theirs: t.map(|x| x.1.value()),
        chosen,
        keep_both: None,
    });
    match chosen {
        Some(Side::Theirs) => t.cloned(),
        _ => o.cloned(),
    }
}

/// A list changed on both sides, merged **part by part** where its parts
/// are told by a `label` (2026-11-10: a structure's attachment points,
/// wire points and strings — one line moved a point, the other added a
/// string: both; before, the list was one conflict). Each of the three
/// lists (the common one may be absent) must hold objects with a text
/// `label`, unique in the list: their order then carries no meaning (they
/// are named), unlike a section's points along the line, which stay one
/// value. A part changed on one side is that side's; theirs' new parts
/// come after ours; a part changed differently on both sides (or removed
/// on one and changed on the other): `None`, the list is one conflict.
fn merge_labelled(b: Option<&Value>, o: Option<&Value>, t: Option<&Value>) -> Option<Value> {
    fn parts(v: Option<&Value>) -> Option<Vec<(&str, &Value)>> {
        let Some(v) = v else {
            return Some(Vec::new());
        };
        let mut seen = BTreeSet::new();
        v.as_array()?
            .iter()
            .map(|e| {
                let label = e.as_object()?.get("label")?.as_str()?;
                seen.insert(label).then_some((label, e))
            })
            .collect()
    }
    let (o, t) = (o?, t?);
    let (pb, po, pt) = (parts(b)?, parts(Some(o))?, parts(Some(t))?);
    fn of<'v>(list: &[(&str, &'v Value)], label: &str) -> Option<&'v Value> {
        list.iter().find(|(l, _)| *l == label).map(|(_, e)| *e)
    }
    let mut out = Vec::new();
    for (label, eo) in &po {
        let (eb, et) = (of(&pb, label), of(&pt, label));
        if et == Some(*eo) || eb == et {
            out.push((*eo).clone());
        } else if eb == Some(*eo) {
            // Theirs' change of it, or its removal.
            out.extend(et.cloned());
        } else {
            return None;
        }
    }
    for (label, et) in &pt {
        if of(&po, label).is_some() {
            continue;
        }
        match of(&pb, label) {
            // New on theirs.
            None => out.push((*et).clone()),
            // Removed by ours, as it was on theirs: stays removed.
            Some(eb) if eb == *et => {}
            // Removed by ours, changed by theirs.
            Some(_) => return None,
        }
    }
    Some(Value::Array(out))
}

/// Field-level merge of one object changed on both sides (`None`: the
/// fields do not fit together; the object is then one conflict).
fn merge_fields(
    okey: &str,
    what: &str,
    b: &Value,
    o: &Value,
    t: &Value,
    choices: &Choices,
    conflicts: &mut Vec<Conflict>,
) -> Option<Value> {
    let (fb, fo, ft) = (flatten(b), flatten(o), flatten(t));
    let paths: BTreeSet<&Vec<String>> = fb.keys().chain(fo.keys()).chain(ft.keys()).collect();
    let mut leaves = BTreeMap::new();
    let mut found = Vec::new();
    for p in paths {
        let (bv, ov, tv) = (fb.get(p), fo.get(p), ft.get(p));
        let pick = if ov == tv || bv == tv {
            ov
        } else if bv == ov {
            tv
        } else if let Some(list) = merge_labelled(bv, ov, tv) {
            // A list of labelled parts (a structure's points, wire points
            // and strings) changed on both sides in different parts.
            leaves.insert(p.clone(), list);
            continue;
        } else {
            let key = format!("{okey}/{}", path_text(p));
            let chosen = one_side(choices.get(&key).or_else(|| choices.get(okey)));
            found.push(Conflict {
                key,
                what: format!("{what} {}", path_text(p)),
                base: bv.cloned(),
                ours: ov.cloned(),
                theirs: tv.cloned(),
                chosen,
                keep_both: None,
            });
            match chosen {
                Some(Side::Theirs) => tv,
                _ => ov,
            }
        };
        if let Some(v) = pick {
            leaves.insert(p.clone(), v.clone());
        }
    }
    let merged = unflatten(&leaves)?;
    conflicts.extend(found);
    Some(merged)
}

/// Ancestors of `id` (with itself) by distance, in the history `parents`.
fn ancestors_in(parents: &BTreeMap<String, Vec<String>>, id: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let mut queue = VecDeque::from([(id.to_owned(), 0usize)]);
    // Each revision is visited once: at most the number of revisions.
    while let Some((r, d)) = queue.pop_front() {
        if out.contains_key(&r) {
            continue;
        }
        for p in parents.get(&r).into_iter().flatten() {
            queue.push_back((p.clone(), d + 1));
        }
        out.insert(r, d);
    }
    out
}

/// The latest common ancestors of `a` and `b` in the history `parents`
/// ([`Session::merge_bases`]): the common ancestors that are not an
/// ancestor of another common ancestor, the nearest first (the sum of the
/// distances, then the id). One walk from the common ancestors' parents
/// marks the others: at most the number of revisions.
pub(crate) fn merge_bases_in(
    parents: &BTreeMap<String, Vec<String>>,
    a: &str,
    b: &str,
) -> Vec<String> {
    let (of_a, of_b) = (ancestors_in(parents, a), ancestors_in(parents, b));
    let common: Vec<&String> = of_b.keys().filter(|r| of_a.contains_key(*r)).collect();
    let mut older: BTreeSet<&String> = BTreeSet::new();
    let mut queue: VecDeque<&String> = common
        .iter()
        .flat_map(|r| parents.get(*r).into_iter().flatten())
        .collect();
    while let Some(r) = queue.pop_front() {
        if older.insert(r) {
            queue.extend(parents.get(r).into_iter().flatten());
        }
    }
    let mut latest: Vec<&String> = common.into_iter().filter(|r| !older.contains(r)).collect();
    latest.sort_by_key(|r| (of_a[*r] + of_b[*r], (*r).clone()));
    latest.into_iter().cloned().collect()
}

fn store(e: impl std::fmt::Display) -> SessionError {
    SessionError::Store(e.to_string())
}

impl Session {
    pub(crate) fn write_blob(conn: &dyn Store, h: &str, text: &str) -> Result<(), SessionError> {
        if !conn.has_blob(h)? {
            let data = zstd::encode_all(text.as_bytes(), LEVEL).map_err(store)?;
            conn.put_blob(h, &data)?;
        }
        Ok(())
    }

    /// Writes the blobs `blobs` (hash, text) not stored yet: asked and
    /// written per [`BLOB_BATCH`] ([`Store::missing_blobs`],
    /// [`Store::put_blobs`]) — the same rows as [`Session::write_blob`]
    /// each, in a few statements on a network (a model's first revision:
    /// C1's question 4, 2026-12-10).
    pub(crate) fn write_blobs(
        conn: &dyn Store,
        blobs: &[(String, String)],
    ) -> Result<(), SessionError> {
        for chunk in blobs.chunks(BLOB_BATCH) {
            let hashes: Vec<&str> = chunk.iter().map(|(h, _)| h.as_str()).collect();
            let missing = conn.missing_blobs(&hashes)?;
            if missing.is_empty() {
                continue;
            }
            let text: std::collections::HashMap<&str, &str> = chunk
                .iter()
                .map(|(h, t)| (h.as_str(), t.as_str()))
                .collect();
            let data = missing
                .iter()
                .map(|h| {
                    zstd::encode_all(text[h.as_str()].as_bytes(), LEVEL)
                        .map(|d| (h.clone(), d))
                        .map_err(store)
                })
                .collect::<Result<Vec<_>, _>>()?;
            conn.put_blobs(&data)?;
        }
        Ok(())
    }

    pub(crate) fn read_blob(&self, h: &str) -> Result<String, SessionError> {
        let data: Option<Vec<u8>> = self.conn.blob(h)?;
        let data = data.ok_or_else(|| store(format!("version store: blob {h} missing")))?;
        ohl_project_file::unpack_text(&data).map_err(|e| store(format!("blob {h}: {e}")))
    }

    /// The working state: the session's line and the library files.
    pub fn working_state(&self) -> Result<State, SessionError> {
        Ok(State::of_objects(&self.objects))
    }

    /// The state of revision `id`. Reads one blob per object (about
    /// 10 µs each).
    pub fn revision_state(&self, id: &str) -> Result<State, SessionError> {
        let rev = self.revision(id)?;
        let tree = self.stored_tree(&rev.tree)?;
        let read = |h: &str| self.read_blob(h);
        let mut nodes = crate::trees::Stored::new(&read);
        let entries = crate::trees::all_entries(&mut nodes, &tree)?;
        let mut state = State {
            objects: self
                .stored_values(entries.into_iter().map(|(k, id, o, h)| ((k, id), (o, h))))?,
            libraries: BTreeMap::new(),
        };
        for ((kind, name), h) in tree.libraries() {
            state.libraries.insert(
                (kind.clone(), name.clone()),
                self.read_blob(&crate::trees::hex(h))?,
            );
        }
        Ok(state)
    }

    /// The objects project line `name` changed since its last revision —
    /// what a commit of it records: each object (a library file as
    /// `library` `kind/name`), whether the revision has it, whether the
    /// line has it now. Split trees: read along the nodes that differ.
    #[allow(clippy::type_complexity)]
    pub fn uncommitted(
        &self,
        name: &str,
    ) -> Result<Vec<((Kind, String), bool, bool)>, SessionError> {
        let objects = self.line_objects_named(name)?;
        let Some(rev) = self.branch_revision(name)? else {
            return Ok(objects.keys().map(|k| (k.clone(), false, true)).collect());
        };
        let tree = self.revision(&rev)?.tree;
        if self.split || self.tree_is_split(&tree)? {
            let d = self.differs(
                crate::trees::Side::Stored(&tree),
                crate::trees::Side::Line(name),
            )?;
            let mut out: Vec<((Kind, String), bool, bool)> = d
                .objects
                .iter()
                .map(|(k, (a, b))| (k.clone(), a.is_some(), b.is_some()))
                .collect();
            out.extend(d.libraries.iter().map(|((k, n), (a, b))| {
                (
                    (Kind::Library, crate::library_id(k, n)),
                    a.is_some(),
                    b.is_some(),
                )
            }));
            return Ok(out);
        }
        let d = self.diff_to(&rev, &State::of_objects(objects))?;
        let mut out: Vec<((Kind, String), bool, bool)> = d
            .objects
            .iter()
            .map(|c| {
                (
                    (c.kind, c.id.clone()),
                    c.change != Change::Added,
                    c.change != Change::Removed,
                )
            })
            .collect();
        out.extend(d.libraries.iter().map(|c| {
            (
                (Kind::Library, crate::library_id(&c.kind, &c.name)),
                c.change != Change::Added,
                c.change != Change::Removed,
            )
        }));
        Ok(out)
    }

    /// The JSON of object `kind`/`id` of project line `line` as it is now.
    pub fn line_object_value(&self, line: &str, kind: Kind, id: &str) -> Option<crate::Json> {
        self.line_objects_named(line)
            .ok()?
            .get(&(kind, id.to_owned()))
            .map(|o| o.value.clone())
    }

    /// The differences between revisions `a` and `b` (branches, tags or
    /// revision ids): with split trees only the nodes and objects that
    /// differ are read ([`crate::trees`]).
    pub fn diff_revisions(&self, a: &str, b: &str) -> Result<Diff, SessionError> {
        let (ra, rb) = (
            self.revision(&self.resolve_revision(a)?)?,
            self.revision(&self.resolve_revision(b)?)?,
        );
        let d = self.differs(
            crate::trees::Side::Stored(&ra.tree),
            crate::trees::Side::Stored(&rb.tree),
        )?;
        let (sa, sb) = self.partial_states(&d, None, None)?;
        Ok(diff(&sa, &sb))
    }

    /// The two partial states of what `d` says differs (`line_a`,
    /// `line_b`: a side that is a project line, its objects taken from
    /// memory; else read from the store).
    pub(crate) fn partial_states(
        &self,
        d: &crate::trees::Differs,
        line_a: Option<&str>,
        line_b: Option<&str>,
    ) -> Result<(State, State), SessionError> {
        let mut out = [State::default(), State::default()];
        for (k, line) in [line_a, line_b].into_iter().enumerate() {
            let entries = d.objects.iter().filter_map(|(key, (a, b))| {
                let e = if k == 0 { a } else { b };
                e.map(|e| (key.clone(), e))
            });
            out[k].objects = match line {
                Some(name) => {
                    let objects = self.line_objects_named(name)?;
                    entries
                        .filter_map(|(key, _)| {
                            objects.get(&key).map(|o| (key, (o.ord, o.value.clone())))
                        })
                        .collect()
                }
                None => self.stored_values(entries)?,
            };
            for (key, (a, b)) in &d.libraries {
                let Some(h) = (if k == 0 { a } else { b }) else {
                    continue;
                };
                let text = match line {
                    Some(name) => self
                        .line_objects_named(name)?
                        .get(&(Kind::Library, crate::library_id(&key.0, &key.1)))
                        .and_then(|o| crate::library_entry_of(&o.value))
                        .map(|(_, _, t)| t)
                        .ok_or_else(|| store("a library file went while read"))?,
                    None => self.read_blob(&crate::trees::hex(h))?,
                };
                out[k].libraries.insert(key.clone(), text);
            }
        }
        let [a, b] = out;
        Ok((a, b))
    }

    fn revision_of(r: RevisionRow) -> Result<Revision, SessionError> {
        Ok(Revision {
            parents: serde_json::from_str(&r.parents).map_err(store)?,
            id: r.id,
            author: r.author,
            time: r.time,
            message: r.message,
            tree: r.tree,
            seq: r.seq,
        })
    }

    /// Revision `id` (the full id).
    pub fn revision(&self, id: &str) -> Result<Revision, SessionError> {
        let row = self
            .conn
            .revision(id)?
            .ok_or_else(|| refused(format!("no revision {id}")))?;
        Self::revision_of(row)
    }

    /// Every revision, newest first.
    pub fn revisions(&self) -> Result<Vec<Revision>, SessionError> {
        self.conn
            .revisions()?
            .into_iter()
            .map(Self::revision_of)
            .collect()
    }

    /// The branches and tags, by name.
    pub fn refs(&self) -> Result<Vec<Ref>, SessionError> {
        let rows = self.conn.refs()?;
        rows.into_iter()
            .map(|r| {
                let crate::store::RefRow {
                    name,
                    kind,
                    revision,
                    protected,
                    user,
                    time,
                    note,
                } = r;
                Ok(Ref {
                    name,
                    kind: if kind == "tag" {
                        RefKind::Tag
                    } else {
                        RefKind::Branch
                    },
                    revision,
                    protected,
                    user,
                    time,
                    note,
                })
            })
            .collect()
    }

    pub(crate) fn find_ref(&self, name: &str) -> Result<Option<Ref>, SessionError> {
        Ok(self.refs()?.into_iter().find(|r| r.name == name))
    }

    /// Branch `name`'s revision (`None`: no commit yet); refused if there
    /// is no such branch.
    pub fn branch_revision(&self, name: &str) -> Result<Option<String>, SessionError> {
        match self.find_ref(name)? {
            Some(r) if r.kind == RefKind::Branch => Ok(r.revision),
            _ => Err(refused(format!("no branch \"{name}\""))),
        }
    }

    /// What the working state belongs to: the project line worked on
    /// ([`crate::lines`]).
    pub fn head(&self) -> Result<Head, SessionError> {
        Ok(Head::Branch(self.current.clone()))
    }

    /// The head's revision (`None`: no commit yet).
    pub fn head_revision(&self) -> Result<Option<String>, SessionError> {
        match self.head()? {
            Head::Branch(b) => self.branch_revision(&b),
            Head::Detached(id) => Ok(Some(id)),
        }
    }

    /// The revision named `name`: a branch, a tag, `HEAD`, or a revision
    /// id or its start (at least 4 characters, unique).
    pub fn resolve_revision(&self, name: &str) -> Result<String, SessionError> {
        let name = name.trim();
        if name.eq_ignore_ascii_case("head") {
            return self
                .head_revision()?
                .ok_or_else(|| refused("no revision yet: commit first"));
        }
        if let Some(r) = self.find_ref(name)? {
            return r
                .revision
                .ok_or_else(|| refused(format!("branch \"{name}\" has no revision yet")));
        }
        if name.len() >= 4 && name.chars().all(|c| c.is_ascii_hexdigit()) {
            let found: Vec<String> = self.conn.revisions_starting(&name.to_ascii_lowercase())?;
            match found.len() {
                1 => return Ok(found[0].clone()),
                0 => {}
                _ => return Err(refused(format!("\"{name}\" names several revisions"))),
            }
        }
        Err(refused(format!("no branch, tag or revision \"{name}\"")))
    }

    /// [`Session::status`] counted only: the objects and the library files
    /// that differ from the last revision (one more where routes hold other
    /// library releases), in words ([`Status::summary`]), and whether there
    /// is a revision. Before the first commit nothing is
    /// compared or copied.
    pub fn status_counts(&self) -> Result<(usize, usize, String, bool), SessionError> {
        if self.head_revision()?.is_some() {
            let s = self.status()?;
            let libraries = s.changes.libraries.len() + usize::from(s.releases);
            return Ok((s.changes.objects.len(), libraries, s.summary(), true));
        }
        let (mut objects, mut libraries) = (0, BTreeSet::new());
        for ((kind, _), o) in &self.objects {
            if *kind != Kind::Library {
                objects += 1;
            } else if let Some((kind, name, _)) = crate::library_entry_of(&o.value) {
                libraries.insert((kind, name));
            }
        }
        let parts = [("objects", objects), ("library files", libraries.len())];
        let added = Change::Added.as_str();
        let words: Vec<String> = parts
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .map(|(what, n)| format!("{what}: {n} {added}"))
            .collect();
        let words = match words.len() {
            0 => Diff::default().summary(),
            _ => words.join("; "),
        };
        Ok((objects, libraries.len(), words, false))
    }

    /// The working state compared with the head.
    pub fn status(&self) -> Result<Status, SessionError> {
        let head = self.head()?;
        let revision = self.head_revision()?;
        let changes = match &revision {
            // Split trees: what differs from the head, read along the
            // nodes that differ ([`crate::trees`]).
            Some(id) if self.split => {
                let tree = self.revision(id)?.tree;
                let current = self.current.clone();
                if self.line_tree(&current)?.0 == tree {
                    Diff::default()
                } else {
                    let d = self.differs(
                        crate::trees::Side::Stored(&tree),
                        crate::trees::Side::Line(&current),
                    )?;
                    let (a, b) = self.partial_states(&d, None, Some(&current))?;
                    diff(&a, &b)
                }
            }
            // Flat trees: the hashes of the line's tree index (what
            // changed hashed again) compared with those the head's tree
            // lists, kept between calls (2026-12-17: the tree's text was
            // made, the head's read and every object copied after each
            // edit, a third of it on a country network).
            Some(id) => {
                let rev = self.revision(id)?;
                let current = self.current.clone();
                match self.flat_differs(&current, &rev.tree)? {
                    Some(d) if d.objects.is_empty() && d.libraries.is_empty() => {
                        self.mark_line_stored(&current, &rev.tree);
                        Diff::default()
                    }
                    Some(d) => {
                        let (a, b) = self.partial_states(&d, None, Some(&current))?;
                        diff(&a, &b)
                    }
                    // (The head's tree split: its text made and compared.)
                    None => {
                        let (_, now, _) = self.line_flat_tree(&current)?;
                        self.diff_to_tree(&rev, &self.working_state()?, &now)?
                    }
                }
            }
            None => diff(&State::default(), &self.working_state()?),
        };
        let releases = match &revision {
            Some(id) => self.releases_changed(id)?,
            None => false,
        };
        Ok(Status {
            head,
            revision,
            changes,
            releases,
        })
    }

    /// The differences from revision `id` to `state`, reading only the
    /// objects and files whose hashes differ (hashing the state: about
    /// 2 µs per object).
    pub fn diff_to(&self, id: &str, state: &State) -> Result<Diff, SessionError> {
        let rev = self.revision(id)?;
        let (now, _) = tree_of(state);
        if hash(&tree_text(&now)) == rev.tree {
            return Ok(Diff::default());
        }
        self.diff_to_tree(&rev, state, &now)
    }

    /// [`Session::diff_to`] with `state`'s tree `now` given (made from a
    /// line's tree index).
    fn diff_to_tree(
        &self,
        rev: &Revision,
        state: &State,
        now: &Tree,
    ) -> Result<Diff, SessionError> {
        let then = self.stored_tree(&rev.tree)?;
        let read = |h: &str| self.read_blob(h);
        let mut nodes = crate::trees::Stored::new(&read);
        let ia: BTreeMap<(Kind, String), (i64, String)> =
            crate::trees::all_entries(&mut nodes, &then)?
                .into_iter()
                .map(|(k, id, ord, h)| ((k, id), (ord, crate::trees::hex(&h))))
                .collect();
        let ib: BTreeMap<(Kind, String), (i64, String)> = now
            .objects
            .iter()
            .map(|(k, id, ord, h)| ((*k, id.clone()), (*ord, h.clone())))
            .collect();
        let fa: BTreeMap<(String, String), String> = then
            .libraries()
            .iter()
            .map(|(k, h)| (k.clone(), crate::trees::hex(h)))
            .collect();
        let fb: BTreeMap<(String, String), String> = now
            .libraries
            .iter()
            .map(|(k, n, h)| ((k.clone(), n.clone()), h.clone()))
            .collect();
        // Only what differs, on both sides: their diff is the whole diff.
        let (mut a, mut b) = (State::default(), State::default());
        for key in ia.keys().chain(ib.keys()) {
            if ia.get(key) == ib.get(key) || a.objects.contains_key(key) {
                continue;
            }
            if let Some((ord, h)) = ia.get(key) {
                let value: Value = serde_json::from_str(&self.read_blob(h)?).map_err(store)?;
                a.objects
                    .insert(key.clone(), (*ord, crate::Json::of(&value)));
            }
            if let Some(x) = state.objects.get(key) {
                b.objects.insert(key.clone(), x.clone());
            }
        }
        for key in fa.keys().chain(fb.keys()) {
            if fa.get(key) == fb.get(key) {
                continue;
            }
            if let Some(h) = fa.get(key) {
                a.libraries.insert(key.clone(), self.read_blob(h)?);
            }
            if let Some(t) = state.libraries.get(key) {
                b.libraries.insert(key.clone(), t.clone());
            }
        }
        Ok(diff(&a, &b))
    }

    pub(crate) fn require_clean(&self) -> Result<(), SessionError> {
        let status = self.status()?;
        if !status.changes.is_empty() {
            return Err(refused(format!(
                "the working state has uncommitted changes ({}): commit them first",
                status.changes.summary()
            )));
        }
        Ok(())
    }

    fn current_branch(&self) -> Result<String, SessionError> {
        Ok(self.current.clone())
    }

    /// Refuses changes of a protected branch by anyone but an admin
    /// (unless through an approved review).
    pub(crate) fn check_branch_write(
        &self,
        user: &str,
        branch: &str,
        approved: bool,
    ) -> Result<(), SessionError> {
        let protected = self.find_ref(branch)?.is_some_and(|r| r.protected);
        if protected && !approved && self.role(user)? != Some(Role::Admin) {
            return Err(refused(format!(
                "branch \"{branch}\" is protected: its changes come through an approved review, or from an admin"
            )));
        }
        Ok(())
    }

    /// Whether the working state of the line worked on is revision
    /// `rev`'s, its tree flat or split (`tree`: the working state's tree
    /// hash as written now).
    fn current_is(&self, rev: &Revision, tree: &str) -> Result<bool, SessionError> {
        if rev.tree == tree {
            return Ok(true);
        }
        let split_now = self.split;
        let split_then = self.tree_is_split(&rev.tree)?;
        if split_now == split_then {
            return Ok(false);
        }
        // Trees of the two kinds: compared object by object.
        self.line_is_revision(&self.current.clone(), &rev.id)
    }

    /// Writes a revision of the working state of the line worked on and
    /// moves `branch` to it: a flat tree, or a split one costing what
    /// changed since the first parent ([`crate::trees`]).
    pub(crate) fn write_revision(
        &self,
        user: &str,
        parents: Vec<String>,
        message: &str,
        branch: Option<&str>,
    ) -> Result<Revision, SessionError> {
        let message = message.trim();
        if message.is_empty() {
            return Err(refused("a revision needs a message"));
        }
        let first = parents.first().map(|p| self.revision(p)).transpose()?;
        let current = self.current.clone();
        let (tree_hash, flat) = if self.split {
            (self.line_tree(&current)?.0, None)
        } else {
            // Made from the line's tree index; only the objects the first
            // parent's tree does not list are written (R2's question 22).
            let (h, tree, text) = self.line_flat_tree(&current)?;
            let blobs = self.new_flat_blobs(&current, &tree, first.as_ref())?;
            (h, Some((text, blobs)))
        };
        if let ([_], Some(parent)) = (&parents[..], &first)
            && self.current_is(parent, &tree_hash)?
            && !self.releases_changed(&parent.id)?
        {
            return Err(refused(format!(
                "nothing to commit: the working state is that of revision {}",
                parent.short()
            )));
        }
        let id = revision_id(&tree_hash, &parents, user, message);
        let exists = self.conn.has_revision(&id)?;
        if exists {
            return Err(refused(format!("revision {} exists already", short(&id))));
        }
        let seq = self.last_seq()?;
        let tx = crate::Step::begin(&*self.conn)?;
        match &flat {
            Some((text, blobs)) => {
                let mut all: Vec<(String, String)> = blobs.clone();
                all.push((tree_hash.clone(), text.clone()));
                Self::write_blobs(&*tx, &all)?;
            }
            None => {
                let written = self.write_line_tree(
                    &*tx,
                    &self.current,
                    first.as_ref().map(|r| r.tree.as_str()),
                )?;
                debug_assert_eq!(written, tree_hash);
            }
        }
        tx.put_revision(&RevisionRow {
            id: id.clone(),
            parents: serde_json::to_string(&parents).expect("serialises"),
            author: user.to_owned(),
            time: String::new(),
            message: message.to_owned(),
            tree: tree_hash.clone(),
            seq,
        })?;
        self.write_releases(&*tx, &id)?;
        if let Some(b) = branch {
            tx.set_branch_revision(b, &id)?;
            self.review_open_again(&*tx, b)?;
        }
        if tx.route_histories() {
            let time = tx
                .revision(&id)?
                .map(|r| r.time)
                .ok_or_else(|| store("a revision went while written"))?;
            self.record_change(
                &*tx,
                &crate::route_histories::Whole {
                    id: &id,
                    parents: &parents,
                    author: user,
                    message,
                    time: &time,
                    seq,
                    routes_from: self.route_parents.as_ref(),
                    made_now: true,
                },
                branch,
            )?;
        }
        tx.commit()?;
        if flat.is_some() {
            // (Its blobs stored with it: known by its tree's hash, so a
            // revision undone with its unit is never taken for stored.)
            self.mark_line_stored(&current, &tree_hash);
        }
        self.revision(&id)
    }

    /// Project line `name`'s flat tree's hash, made from its tree index
    /// (the objects whose JSON changed since hashed again; kept until one
    /// changes): equal to the hash of its state's tree as
    /// [`tree_of`] makes it (tested).
    pub(crate) fn line_flat_hash(&self, name: &str) -> Result<String, SessionError> {
        let objects = self.line_objects_named(name)?;
        {
            let mut trees = self.trees_lock();
            let index = trees.entry(name.to_owned()).or_default();
            index.update_all(objects);
            if let Some(h) = index.flat() {
                return Ok(h.to_owned());
            }
        }
        Ok(self.line_flat_tree(name)?.0)
    }

    /// Project line `name`'s flat tree from its tree index: its hash, the
    /// tree and its text (the same as [`tree_of`] and [`tree_text`] of its
    /// state, tested).
    pub(crate) fn line_flat_tree(
        &self,
        name: &str,
    ) -> Result<(String, Tree, String), SessionError> {
        let objects = self.line_objects_named(name)?;
        let mut trees = self.trees_lock();
        let index = trees.entry(name.to_owned()).or_default();
        index.update_all(objects);
        let mut tree = Tree::default();
        for (key, o) in objects {
            if key.0 == Kind::Library {
                continue;
            }
            let h = index.hash_of(key, &o.value).ok_or_else(|| {
                SessionError::Store(format!("{} {} not indexed", key.0.as_str(), key.1))
            })?;
            tree.objects
                .push((key.0, key.1.clone(), o.ord, crate::trees::hex(&h)));
        }
        for ((kind, file), h) in index.library_hashes() {
            tree.libraries.push((kind, file, crate::trees::hex(&h)));
        }
        let text = tree_text(&tree);
        let h = hash(&text);
        index.set_flat(&h);
        Ok((h, tree, text))
    }

    /// Project line `name`'s objects as indexed are those of stored flat
    /// tree `tree` (its blobs stored).
    pub(crate) fn mark_line_stored(&self, name: &str, tree: &str) {
        if let Some(index) = self.trees_lock().get_mut(name) {
            index.mark_stored(tree);
        }
    }

    /// The blobs of flat tree `tree` (project line `name`'s, from its tree
    /// index) that the first parent's tree does not list — every one
    /// without a parent or with a split one — and the library files'
    /// texts.
    fn new_flat_blobs(
        &self,
        name: &str,
        tree: &Tree,
        first: Option<&Revision>,
    ) -> Result<Vec<(String, String)>, SessionError> {
        let known = first.and_then(|p| {
            self.trees_lock()
                .get(name)
                .and_then(|i| i.stored_hashes(&p.tree))
        });
        let stored: Option<Arc<HashSet<crate::trees::H>>> = match (known, first) {
            (Some(k), _) => Some(k),
            (None, Some(p)) => match self.stored_tree(&p.tree)? {
                crate::trees::TreeBlob::Flat { objects, .. } => Some(Arc::new(
                    objects.into_iter().map(|(_, _, _, h)| h).collect(),
                )),
                crate::trees::TreeBlob::Split { .. } => None,
            },
            (None, None) => None,
        };
        let objects = self.line_objects_named(name)?;
        let mut out = Vec::new();
        for (kind, id, _, h) in &tree.objects {
            let new = match &stored {
                Some(set) => crate::trees::unhex(h).is_none_or(|x| !set.contains(&x)),
                None => true,
            };
            if new && let Some(o) = objects.get(&(*kind, id.clone())) {
                out.push((h.clone(), o.value.text().into_owned()));
            }
        }
        for (key, o) in objects {
            if key.0 == Kind::Library
                && let Some((_, _, text)) = crate::library_entry_of(&o.value)
            {
                out.push((hash(&text), text));
            }
        }
        Ok(out)
    }

    /// Records the working state as a revision on the current branch.
    pub fn commit(&mut self, user: &str, message: &str) -> Result<Revision, SessionError> {
        self.require(user, Role::Designer)?;
        let branch = self.current_branch()?;
        self.check_branch_write(user, &branch, false)?;
        // On a branch over routes: its maker, a member or an admin (R4).
        self.check_branch_work(user, &branch)?;
        if !self.has_line() {
            return Err(refused("the project holds no line yet"));
        }
        let parent = self.branch_revision(&branch)?;
        self.write_revision(user, parent.into_iter().collect(), message, Some(&branch))
    }

    pub(crate) fn check_ref_name(&self, name: &str) -> Result<String, SessionError> {
        let name = name.trim();
        let ok = !name.is_empty()
            && name.len() <= 100
            && !name.eq_ignore_ascii_case("head")
            && !name.contains(':')
            && !name.chars().any(char::is_control);
        if !ok {
            return Err(refused(format!(
                "\"{name}\": a branch or tag name of 1 to 100 characters, without ':' (and not HEAD)"
            )));
        }
        if self.find_ref(name)?.is_some() {
            return Err(refused(format!(
                "a branch or tag \"{name}\" exists already"
            )));
        }
        Ok(name.to_owned())
    }

    /// Makes branch `name` at `at` (a line, revision or tag; default: the
    /// line worked on): a new project line ([`Session::create_line`]).
    /// Returns its revision (`None`: from a line with nothing committed).
    pub fn create_branch(
        &mut self,
        user: &str,
        name: &str,
        at: Option<&str>,
    ) -> Result<Option<String>, SessionError> {
        let from = at.map_or_else(|| self.current.clone(), str::to_owned);
        self.create_line(user, name, &from)?;
        self.branch_revision(name.trim())
    }

    /// Names revision `at` (default: the head's) for good, e.g. an issued
    /// revision.
    pub fn tag(
        &self,
        user: &str,
        name: &str,
        at: Option<&str>,
        note: &str,
    ) -> Result<String, SessionError> {
        self.require(user, Role::Designer)?;
        let name = self.check_ref_name(name)?;
        let rev = match at {
            Some(a) => self.resolve_revision(a)?,
            None => self
                .head_revision()?
                .ok_or_else(|| refused("no revision yet: commit first"))?,
        };
        self.conn.add_tag(&name, &rev, user, note.trim())?;
        // A tag of its name on every route, and a snapshot.
        self.sync_route_histories()?;
        Ok(rev)
    }

    /// Admin: protects branch `name` (or lifts the protection): a
    /// protected branch changes only through admins or approved reviews.
    pub fn protect_branch(
        &self,
        admin: &str,
        name: &str,
        protected: bool,
    ) -> Result<(), SessionError> {
        self.require(admin, Role::Admin)?;
        self.branch_revision(name)?;
        self.conn.set_protected(name, protected)
    }

    /// Every revision's parents (read once for the walks of one plan).
    fn parents(&self) -> Result<BTreeMap<String, Vec<String>>, SessionError> {
        Ok(self
            .revisions()?
            .into_iter()
            .map(|r| (r.id, r.parents))
            .collect())
    }

    /// Ancestors of `id` (with itself) by distance.
    pub(crate) fn ancestors(&self, id: &str) -> Result<BTreeMap<String, usize>, SessionError> {
        Ok(ancestors_in(&self.parents()?, id))
    }

    /// The common ancestor two revisions are merged against: a **latest**
    /// one — a common ancestor that no other common ancestor descends from
    /// (the nearest by distance is not always one: a short side line
    /// brought in makes an old revision near). Several such (a criss-cross
    /// history): the nearest of them, then by id.
    pub fn merge_base(&self, a: &str, b: &str) -> Result<Option<String>, SessionError> {
        Ok(self.merge_bases(a, b)?.into_iter().next())
    }

    /// How many revisions project line (or tag, or revision) `a` has that
    /// `b` lacks, and `b` that `a` lacks: (ahead, behind) of `a` against
    /// `b`. One read of the history; a line without a revision has none.
    pub fn ahead_behind(&self, a: &str, b: &str) -> Result<(usize, usize), SessionError> {
        let parents = self.parents()?;
        let of = |name: &str| -> Result<BTreeMap<String, usize>, SessionError> {
            Ok(match self.find_ref(name)? {
                Some(r) => r.revision.map(|id| ancestors_in(&parents, &id)),
                None => Some(ancestors_in(&parents, &self.resolve_revision(name)?)),
            }
            .unwrap_or_default())
        };
        let (of_a, of_b) = (of(a)?, of(b)?);
        Ok((
            of_a.keys().filter(|r| !of_b.contains_key(*r)).count(),
            of_b.keys().filter(|r| !of_a.contains_key(*r)).count(),
        ))
    }

    /// The latest common ancestors of two revisions, the one merged
    /// against first ([`Session::merge_base`]).
    pub fn merge_bases(&self, a: &str, b: &str) -> Result<Vec<String>, SessionError> {
        Ok(merge_bases_in(&self.parents()?, a, b))
    }

    /// What deleting branch or tag `name` drops (nothing is changed).
    pub fn ref_deletion(&self, name: &str) -> Result<RefDeletion, SessionError> {
        let r = self
            .find_ref(name)?
            .ok_or_else(|| refused(format!("no branch or tag \"{name}\"")))?;
        let mut only_here = 0;
        if let Some(rev) = &r.revision {
            let mut elsewhere = BTreeSet::new();
            for other in self.refs()? {
                if other.name != r.name
                    && let Some(o) = &other.revision
                {
                    elsewhere.extend(self.ancestors(o)?.into_keys());
                }
            }
            only_here = self
                .ancestors(rev)?
                .keys()
                .filter(|k| !elsewhere.contains(*k))
                .count();
        }
        Ok(RefDeletion {
            name: r.name.clone(),
            kind: r.kind,
            revision: r.revision.clone(),
            only_here,
            reviews: self
                .reviews()?
                .into_iter()
                .filter(|v| {
                    v.state == crate::collab::ReviewState::Open
                        && (v.branch == r.name || v.target == r.name)
                })
                .map(|v| v.id)
                .collect(),
        })
    }

    /// Deletes branch or tag `name`: refused without `confirm` (the
    /// refusal lists what goes with it), and for the current branch.
    /// Revisions stay in the file: a branch or tag made at the listed
    /// revision brings it back. Tags and protected branches: admins only.
    pub fn delete_ref(
        &mut self,
        user: &str,
        name: &str,
        confirm: bool,
    ) -> Result<RefDeletion, SessionError> {
        self.require(user, Role::Designer)?;
        let d = self.ref_deletion(name)?;
        if d.kind == RefKind::Branch && self.is_line(name) {
            if !confirm {
                return Err(refused(format!("{d} — repeat with confirmation to apply")));
            }
            self.delete_line(user, name)?;
            return Ok(d);
        }
        let protected = self.find_ref(name)?.is_some_and(|r| r.protected);
        if d.kind == RefKind::Tag || protected {
            self.require(user, Role::Admin)?;
        }
        if self.head()? == Head::Branch(name.to_owned()) {
            return Err(refused(format!(
                "\"{name}\" is the current branch: check out another first"
            )));
        }
        if !confirm {
            return Err(refused(format!("{d} — repeat with confirmation to apply")));
        }
        let tx = crate::Step::begin(&*self.conn)?;
        tx.delete_ref(name)?;
        for id in &d.reviews {
            tx.set_review_state(*id, "closed")?;
        }
        tx.commit()?;
        Ok(d)
    }

    /// Makes `target` the working state: one logged, undoable command for
    /// the line; library files replaced (not logged, as all library
    /// changes). The library releases of their own that the routes hold stay
    /// ([`crate::held_releases`]); `of`: the revisions the state is of, to
    /// name what differs. Returns the command
    /// applied (`None`: the line did not change) and whether library files
    /// changed.
    pub(crate) fn set_working(
        &mut self,
        user: &str,
        target: &State,
        note: &str,
        of: &crate::held_releases::Brought,
    ) -> Result<(Option<Applied>, bool), SessionError> {
        target.line()?;
        // Names from a revision (a bundle, another copy of the project) are
        // file names when exported: plain ones only, as put_library_file.
        if let Some((kind, name)) = target.libraries.keys().find(|(kind, name)| {
            kind.is_empty() || kind.contains('/') || !crate::safe_file_name(name)
        }) {
            return Err(refused(format!(
                "library file \"{name}\" of \"{kind}\": bad name"
            )));
        }
        let changed = self.working_state()?.libraries != target.libraries;
        // The line's objects and its library files, in one command.
        let mut wanted = target.objects.clone();
        for (k, ((kind, name), text)) in target.libraries.iter().enumerate() {
            wanted.insert(
                (Kind::Library, crate::library_id(kind, name)),
                (
                    k as i64,
                    crate::Json::from(crate::library_value(kind, name, text)),
                ),
            );
        }
        let target_objects = &wanted;
        let mut prims = Vec::new();
        for (key, (ord, value)) in target_objects {
            match self.objects.get(key) {
                Some(o) if o.ord == *ord && same(Some(&o.value), Some(value)) => {}
                _ => prims.push(Command::Put {
                    kind: key.0,
                    id: key.1.clone(),
                    value: value.value(),
                    ord: Some(*ord),
                }),
            }
        }
        for key in self.objects.keys() {
            let of_a_route = key.0 == Kind::Library && crate::country::is_route_entry_id(&key.1);
            if !of_a_route && !target_objects.contains_key(key) {
                prims.push(Command::Delete {
                    kind: key.0,
                    id: key.1.clone(),
                    confirm: false,
                });
            }
        }
        let applied = if prims.is_empty() {
            None
        } else {
            let said = self.releases_said(target, self.same_routes.as_ref(), of)?;
            // The command and its note: one unit.
            Some(self.unit(|s| {
                let mut a = s.apply_as(
                    user,
                    Command::Batch { commands: prims },
                    "do",
                    None,
                    false,
                    false,
                )?;
                s.say_releases(user, &mut a, note, &said)?;
                Ok(a)
            })?)
        };
        Ok((applied, changed))
    }

    /// [`Session::set_working`] for a merge worked out from what differs
    /// ([`MergePlan::local`]): only the objects `keys` compared, the line
    /// validated where it changes as a command is (not whole first); the
    /// library files are the same on both sides.
    pub(crate) fn set_working_on(
        &mut self,
        user: &str,
        target: &State,
        keys: &BTreeSet<(Kind, String)>,
        note: &str,
        of: &crate::held_releases::Brought,
    ) -> Result<(Option<Applied>, bool), SessionError> {
        self.set_working_on_as(user, target, keys, note, "do", of)
    }

    /// As [`Session::set_working_on`], the log entry of kind `kind` (`do`:
    /// undoable; `live`: the routes a branch reads live, R3, not).
    pub(crate) fn set_working_on_as(
        &mut self,
        user: &str,
        target: &State,
        keys: &BTreeSet<(Kind, String)>,
        note: &str,
        kind: &str,
        of: &crate::held_releases::Brought,
    ) -> Result<(Option<Applied>, bool), SessionError> {
        let mut prims = Vec::new();
        for key in keys {
            match (self.objects.get(key), target.objects.get(key)) {
                (Some(o), Some((ord, value)))
                    if o.ord == *ord && same(Some(&o.value), Some(value)) => {}
                (_, Some((ord, value))) => prims.push(Command::Put {
                    kind: key.0,
                    id: key.1.clone(),
                    value: value.value(),
                    ord: Some(*ord),
                }),
                (Some(_), None) => prims.push(Command::Delete {
                    kind: key.0,
                    id: key.1.clone(),
                    confirm: false,
                }),
                (None, None) => {}
            }
        }
        if prims.is_empty() {
            return Ok((None, false));
        }
        let same = self.same_routes.as_ref();
        let said = self.releases_said(target, same, of)?.of_objects_only();
        let applied = self.unit(|s| {
            let mut a = s.apply_as(
                user,
                Command::Batch { commands: prims },
                kind,
                None,
                false,
                false,
            )?;
            s.say_releases(user, &mut a, note, &said)?;
            Ok(a)
        })?;
        Ok((Some(applied), false))
    }

    /// Works on project line `target` from now on ([`Session::select_line`])
    /// and keeps it as the line the file opens on (command-line tools work
    /// on it; the application remembers each user's own). Nothing of the
    /// lines changes. Revisions and tags are not worked on directly: make a
    /// line from them ([`Session::create_line`]). Returns no change of the
    /// line stored (`None`) and no library change.
    pub fn checkout(
        &mut self,
        user: &str,
        target: &str,
    ) -> Result<(Option<Applied>, bool), SessionError> {
        self.require(user, Role::Viewer)?;
        let target = target.trim();
        if !self.is_line(target) {
            self.resolve_revision(target)?;
            return Err(refused(format!(
                "\"{target}\" is a revision, not a branch: make a line from it to work on it"
            )));
        }
        self.select_line(target)?;
        self.conn.set_meta("vc_head", &format!("branch:{target}"))?;
        // A branch over routes reads the routes it does not cover live
        // when it is worked on (R2's question 21, R3): a designer's.
        if self.route_branches()?.contains_key(target)
            && matches!(self.role(user)?, Some(Role::Designer | Role::Admin))
        {
            self.refresh_route_branch(user, target)?;
        }
        Ok((None, false))
    }

    /// Works out merging `other` (branch, tag or revision) into the current
    /// branch with `choices`, changing nothing.
    pub fn merge_plan(&self, other: &str, choices: &Choices) -> Result<MergePlan, SessionError> {
        let theirs = self.resolve_revision(other)?;
        let ours = self.head_revision()?;
        let working = self.working_state()?;
        let mut plan = MergePlan {
            ours: ours.clone(),
            theirs: theirs.clone(),
            base: None,
            kind: MergeKind::UpToDate,
            conflicts: vec![],
            changes: Diff::default(),
            problem: None,
            notes: Vec::new(),
            merged: working.clone(),
            local: None,
        };
        let Some(ours) = ours else {
            plan.kind = MergeKind::FastForward;
            plan.merged = self.revision_state(&theirs)?;
            plan.changes = diff(&working, &plan.merged);
            plan.problem = plan.merged.line().err().map(|e| e.to_string());
            let same = self.same_routes_of(other, None)?;
            let of = crate::held_releases::Brought::state(&plan.theirs);
            let said = self.releases_said(&plan.merged, same.as_ref(), &of)?;
            plan.notes.extend(said.notes());
            return Ok(plan);
        };
        // The history read once for the plan's walks.
        let parents = self.parents()?;
        if ancestors_in(&parents, &ours).contains_key(&theirs) {
            return Ok(plan);
        }
        let bases = merge_bases_in(&parents, &ours, &theirs);
        let base = bases.first().cloned();
        if let [first, rest @ ..] = &bases[..]
            && !rest.is_empty()
        {
            plan.notes.push(format!(
                "the two histories cross: {} latest common revisions ({}); merged against {} — \
                 check what the merge changes",
                bases.len(),
                bases
                    .iter()
                    .map(|b| short(b))
                    .collect::<Vec<_>>()
                    .join(", "),
                short(first)
            ));
        }
        plan.base = base.clone();
        // Split trees, the working state committed, no object kept twice:
        // what differs only ([`Session::merge_local`]).
        let local = self.split
            && !choices.values().any(|c| *c == Side::Both)
            && self.line_matches(&self.current, &ours)?;
        let current = self.current.clone();
        if base.as_deref() == Some(ours.as_str()) {
            plan.kind = MergeKind::FastForward;
            let theirs_tree = self.revision(&theirs)?.tree;
            let d = if local {
                Some(self.differs(
                    crate::trees::Side::Line(&current),
                    crate::trees::Side::Stored(&theirs_tree),
                )?)
            } else {
                None
            };
            match d {
                Some(d) if d.libraries.is_empty() => {
                    let (_, after) = self.partial_states(&d, Some(&current), None)?;
                    let keys: BTreeSet<(Kind, String)> = d.objects.keys().cloned().collect();
                    let mut merged = working.clone();
                    for key in &keys {
                        match after.objects.get(key) {
                            Some(v) => merged.objects.insert(key.clone(), v.clone()),
                            None => merged.objects.remove(key),
                        };
                    }
                    plan.merged = merged;
                    plan.local = Some(keys);
                }
                _ => plan.merged = self.revision_state(&theirs)?,
            }
        } else if let Some((merged, conflicts, keys)) = match (&base, local) {
            (Some(b), true) => {
                let base_tree = self.revision(b)?.tree;
                let theirs_tree = self.revision(&theirs)?.tree;
                self.merge_local(
                    &base_tree,
                    crate::trees::Side::Line(&current),
                    crate::trees::Side::Stored(&theirs_tree),
                    &working,
                    choices,
                )?
            }
            _ => None,
        } {
            plan.kind = MergeKind::ThreeWay;
            plan.merged = merged;
            plan.conflicts = conflicts;
            plan.local = Some(keys);
        } else {
            plan.kind = MergeKind::ThreeWay;
            let base_state = match &base {
                Some(b) => self.revision_state(b)?,
                None => State::default(),
            };
            let ours_state = self.revision_state(&ours)?;
            let theirs_state = self.revision_state(&theirs)?;
            let (patch, kept) = keep_both(&base_state, &ours_state, &theirs_state, None, choices)?;
            let (mut merged, mut conflicts) =
                merge_states_with(&base_state, &ours_state, &theirs_state, &patch, choices);
            conflicts.extend(kept);
            // A structure changed on one side breaking what the other put
            // on it (phase 8, [`crate::shared`]).
            crate::shared::connection_conflicts(
                &base_state,
                &ours_state,
                &theirs_state,
                &mut merged,
                &mut conflicts,
                choices,
                self.shared_rules_in_use(),
            );
            plan.merged = merged;
            plan.conflicts = conflicts;
        }
        if plan.unresolved().is_empty() {
            plan.problem = match &plan.local {
                Some(keys) => settle_local(&mut plan.merged, keys, &mut plan.notes),
                None => {
                    let held = self.route_library_entries();
                    settle_merged(&mut plan.merged, &working, &held, &mut plan.notes)
                }
            };
            if plan.local.is_none() {
                (plan.notes).extend(crate::placed_files::without_structure(
                    &plan.merged,
                    &working,
                ));
            }
        }
        plan.changes = match &plan.local {
            // Only what may differ: the rest is the working state's.
            Some(keys) => diff(&working.only(keys), &plan.merged.only(keys)),
            None => diff(&working, &plan.merged),
        };
        let same = self.same_routes_of(other, plan.base.as_deref())?;
        let of = crate::held_releases::Brought::since(&plan.theirs, plan.base.as_deref());
        let said = self.releases_said(&plan.merged, same.as_ref(), &of)?;
        let said = match &plan.local {
            Some(_) => said.of_objects_only(),
            None => said,
        };
        plan.notes.extend(said.notes());
        Ok(plan)
    }

    /// A three-way merge worked out from what differs (split trees,
    /// [`crate::trees`]): the objects that differ between the base's tree
    /// (`base_tree`) and each side — a project line in memory or a stored
    /// tree — read alone, merged as [`merge_states_with`] merges whole
    /// states (objects not among them are equal on all three sides), and
    /// laid over `working` (the state of the side `ours`). The connection
    /// conflicts of shared towers as on whole states. `None`: library files
    /// differ (their merge and the structure types' check need the whole
    /// states).
    #[allow(clippy::type_complexity)]
    pub(crate) fn merge_local(
        &self,
        base_tree: &str,
        ours: crate::trees::Side<'_>,
        theirs: crate::trees::Side<'_>,
        working: &State,
        choices: &Choices,
    ) -> Result<Option<(State, Vec<Conflict>, BTreeSet<(Kind, String)>)>, SessionError> {
        use crate::trees::Side as S;
        let d_o = self.differs(S::Stored(base_tree), ours)?;
        let d_t = self.differs(S::Stored(base_tree), theirs)?;
        if !d_o.libraries.is_empty() || !d_t.libraries.is_empty() {
            return Ok(None);
        }
        let keys: BTreeSet<(Kind, String)> = d_o
            .objects
            .keys()
            .chain(d_t.objects.keys())
            .cloned()
            .collect();
        // Each side's objects among them: as changed, else as in the base.
        let mut both = crate::trees::Differs::default();
        for key in &keys {
            let base = d_o
                .objects
                .get(key)
                .map(|x| x.0)
                .or_else(|| d_t.objects.get(key).map(|x| x.0))
                .flatten();
            both.objects.insert(key.clone(), (base, None));
        }
        let (base, _) = self.partial_states(&both, None, None)?;
        let side = |d: &crate::trees::Differs, s: S<'_>| -> Result<State, SessionError> {
            let mut out = State::default();
            let mut changed = crate::trees::Differs::default();
            for key in &keys {
                match d.objects.get(key) {
                    Some((_, now)) => {
                        changed.objects.insert(key.clone(), (None, *now));
                    }
                    None => {
                        if let Some(v) = base.objects.get(key) {
                            out.objects.insert(key.clone(), v.clone());
                        }
                    }
                }
            }
            let line = match s {
                S::Line(n) => Some(n),
                S::Stored(_) => None,
            };
            let (_, read) = self.partial_states(&changed, None, line)?;
            out.objects.extend(read.objects);
            Ok(out)
        };
        let o = side(&d_o, ours)?;
        let t = side(&d_t, theirs)?;
        let (part, mut conflicts) = merge_states_with(&base, &o, &t, &Patch::new(), choices);
        // (Objects given another id by the merge itself, a side having
        // renumbered: whole states where one is taken after all.)
        let mut keys = keys;
        for key in part.objects.keys() {
            if keys.insert(key.clone()) && working.objects.contains_key(key) {
                return Ok(None);
            }
        }
        let mut merged = working.clone();
        for key in &keys {
            match part.objects.get(key) {
                Some(v) => merged.objects.insert(key.clone(), v.clone()),
                None => merged.objects.remove(key),
            };
        }
        crate::shared::connection_conflicts(
            &base,
            &o,
            &t,
            &mut merged,
            &mut conflicts,
            choices,
            self.shared_rules_in_use(),
        );
        Ok(Some((merged, conflicts, keys)))
    }

    /// Merges `other` into the current branch: fast-forward when the
    /// branch is behind, else a merge revision with two parents (message:
    /// `message`, or `Merge OTHER into BRANCH`). Refused with uncommitted
    /// changes, unsettled conflicts (listed) or an invalid merged line.
    pub fn merge(
        &mut self,
        user: &str,
        other: &str,
        message: Option<&str>,
        choices: &Choices,
    ) -> Result<MergeOutcome, SessionError> {
        self.merge_as(user, other, None, message, choices, false)
    }

    /// [`Session::merge`]; `line`: the project line `other` is the
    /// revision of (a review's branch); `approved`: through an approved
    /// review.
    pub(crate) fn merge_as(
        &mut self,
        user: &str,
        other: &str,
        line: Option<&str>,
        message: Option<&str>,
        choices: &Choices,
        approved: bool,
    ) -> Result<MergeOutcome, SessionError> {
        // Branches over a working set (phase 11): a branch's changes are
        // checked by the rules of shared towers against its routes where
        // they come in (stale marks for the other routes, a protected line
        // waiting for its owners' review); changes coming into a branch
        // from elsewhere were checked there.
        let current = self.current.clone();
        let other_name = line.unwrap_or(other).trim();
        let routes = match (
            self.branch_scopes.get(other_name),
            self.branch_scopes.get(&current),
        ) {
            (Some(sc), _) if other_name != current => Some(Some(sc.routes.clone())),
            (None, Some(_)) => Some(None),
            _ => None,
        };
        // A branch over routes with a part rejected is not merged whole.
        if current == MAIN && self.route_branch(other_name).is_ok() {
            self.check_no_reject(other_name, None)?;
        }
        let kept_routes = std::mem::replace(&mut self.merge_routes, routes);
        let kept_approved = std::mem::replace(&mut self.approved_merge, approved);
        let same = match self.is_line(other_name) {
            true => self.same_routes_of(other_name, None)?,
            false => None,
        };
        let kept_same = std::mem::replace(&mut self.same_routes, same);
        let out = self.merge_inner(user, other, message, choices, approved);
        self.same_routes = kept_same;
        self.merge_routes = kept_routes;
        self.approved_merge = kept_approved;
        out
    }

    fn merge_inner(
        &mut self,
        user: &str,
        other: &str,
        message: Option<&str>,
        choices: &Choices,
        approved: bool,
    ) -> Result<MergeOutcome, SessionError> {
        self.require(user, Role::Designer)?;
        self.require_unrestricted(user)?;
        let branch = self.current_branch()?;
        self.check_branch_write(user, &branch, approved)?;
        self.require_clean()?;
        let plan = self.merge_plan(other, choices)?;
        if plan.kind == MergeKind::UpToDate {
            return Err(refused(format!(
                "branch \"{branch}\" already contains {other} (changes of it that were \
                 reverted since come back by reverting that revert)"
            )));
        }
        let unresolved = plan.unresolved();
        if !unresolved.is_empty() {
            let list: Vec<String> = unresolved.iter().map(|c| c.key.clone()).collect();
            return Err(refused(format!(
                "{} conflict(s) to settle (choose ours or theirs for each; both where each \
                 side made an object under one id): {}",
                list.len(),
                list.join(", ")
            )));
        }
        if let Some(p) = &plan.problem {
            return Err(refused(format!("the merged line is not valid: {p}")));
        }
        let note = format!("merge {other} ({}) into {branch}", short(&plan.theirs));
        // (The caller puts back what was there.)
        self.same_routes = self.same_routes_of(other, plan.base.as_deref())?;
        // The working state, its log entry and the revision (or the line
        // moved forward): all of them or none ([`Session::unit`]).
        let of = crate::held_releases::Brought::since(&plan.theirs, plan.base.as_deref());
        self.unit(|s| {
            let (applied, libraries_changed) = match &plan.local {
                Some(keys) => s.set_working_on(user, &plan.merged, keys, &note, &of)?,
                None => s.set_working(user, &plan.merged, &note, &of)?,
            };
            let revision = match plan.kind {
                MergeKind::FastForward => {
                    s.conn.set_branch_revision(&branch, &plan.theirs)?;
                    s.review_open_again(&*s.conn, &branch)?;
                    // The routes' mains follow the line's (session schema 8).
                    s.sync_route_histories()?;
                    None
                }
                _ => {
                    let message = message
                        .map(str::trim)
                        .filter(|m| !m.is_empty())
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("Merge {other} into {branch}"));
                    let parents = vec![plan.ours.clone().expect("three-way"), plan.theirs.clone()];
                    Some(s.write_revision(user, parents, &message, Some(&branch))?)
                }
            };
            Ok(MergeOutcome {
                kind: plan.kind,
                revision,
                applied,
                libraries_changed,
            })
        })
    }

    /// Makes a new revision on the current branch undoing the changes of
    /// `revision` (against its first parent), merged three-way with what
    /// came after it; conflicts settled by `choices`.
    pub fn revert(
        &mut self,
        user: &str,
        revision: &str,
        message: Option<&str>,
        choices: &Choices,
    ) -> Result<MergeOutcome, SessionError> {
        self.require(user, Role::Designer)?;
        self.require_unrestricted(user)?;
        let branch = self.current_branch()?;
        self.check_branch_write(user, &branch, false)?;
        self.require_clean()?;
        let id = self.resolve_revision(revision)?;
        let rev = self.revision(&id)?;
        let parent = rev.parents.first().ok_or_else(|| {
            refused(format!(
                "revision {} is the first: there is nothing before it to go back to",
                rev.short()
            ))
        })?;
        let head = self
            .head_revision()?
            .ok_or_else(|| refused("no revision yet"))?;
        let working = self.working_state()?;
        let (base_state, theirs_state) = (self.revision_state(&id)?, self.revision_state(parent)?);
        let (mut merged, mut conflicts) =
            merge_states(&base_state, &working, &theirs_state, choices);
        crate::shared::connection_conflicts(
            &base_state,
            &working,
            &theirs_state,
            &mut merged,
            &mut conflicts,
            choices,
            self.shared_rules_in_use(),
        );
        let unresolved: Vec<String> = conflicts
            .iter()
            .filter(|c| c.chosen.is_none())
            .map(|c| c.key.clone())
            .collect();
        if !unresolved.is_empty() {
            return Err(refused(format!(
                "changed again since {}: {} conflict(s) to settle: {}",
                rev.short(),
                unresolved.len(),
                unresolved.join(", ")
            )));
        }
        if merged == working {
            return Err(refused(format!(
                "nothing to revert: the changes of {} are not in the working state",
                rev.short()
            )));
        }
        merged
            .line()
            .map_err(|e| refused(format!("the line without {}: {e}", rev.short())))?;
        let note = format!("revert {}", rev.short());
        let message = message
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Revert {}: {}", rev.short(), rev.message));
        let of = crate::held_releases::Brought::since(parent, Some(&id));
        // The working state and its revision: both or neither.
        self.unit(|s| {
            let (applied, libraries_changed) = s.set_working(user, &merged, &note, &of)?;
            let revision = s.write_revision(user, vec![head], &message, Some(&branch))?;
            Ok(MergeOutcome {
                kind: MergeKind::ThreeWay,
                revision: Some(revision),
                applied,
                libraries_changed,
            })
        })
    }

    /// Branch `branch` with all its revisions and their blobs, to carry to
    /// another copy of the project ([`Session::import_bundle`]).
    pub fn export_bundle(&self, branch: &str) -> Result<Bundle, SessionError> {
        let head = self
            .branch_revision(branch)?
            .ok_or_else(|| refused(format!("branch \"{branch}\" has no revision")))?;
        let ancestors = self.ancestors(&head)?;
        let mut revisions: Vec<Revision> = self
            .revisions()?
            .into_iter()
            .filter(|r| ancestors.contains_key(&r.id))
            .collect();
        revisions.reverse();
        let mut blobs = BTreeMap::new();
        let read = |h: &str| self.read_blob(h);
        let mut nodes = crate::trees::Stored::new(&read);
        for r in &revisions {
            let text = self.read_blob(&r.tree)?;
            let tree = crate::trees::TreeBlob::parse(&text)?;
            blobs.insert(r.tree.clone(), text);
            // A split tree's nodes travel with it.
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
            let named: Vec<crate::trees::H> = crate::trees::all_entries(&mut nodes, &tree)?
                .into_iter()
                .map(|e| e.3)
                .chain(tree.libraries().values().copied())
                .collect();
            for h in named {
                let h = crate::trees::hex(&h);
                if !blobs.contains_key(&h) {
                    blobs.insert(h.clone(), self.read_blob(&h)?);
                }
            }
        }
        self.carry_releases(revisions.iter().map(|r| r.id.as_str()), &mut blobs)?;
        Ok(Bundle {
            format: BUNDLE_FILE_FORMAT.into(),
            version: BUNDLE_FILE_VERSION,
            branch: branch.to_owned(),
            head,
            revisions,
            blobs,
            plugins: Vec::new(),
        })
    }

    /// Adds a bundle's revisions (checked against their ids) and makes its
    /// branch `as_branch` (default: the bundle's name): a new branch, or an
    /// existing one moved forward. Then merge it as any branch. Returns the
    /// number of new revisions.
    pub fn import_bundle(
        &mut self,
        user: &str,
        bundle: &Bundle,
        as_branch: Option<&str>,
    ) -> Result<usize, SessionError> {
        self.require(user, Role::Designer)?;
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
                return Err(refused(format!("bundle: blob {h} does not match its hash")));
            }
        }
        let releases = crate::revision_releases::carried(&bundle.blobs)?;
        let known: BTreeSet<String> = self.revisions()?.into_iter().map(|r| r.id).collect();
        let mut seen = known.clone();
        let mut new = Vec::new();
        for r in &bundle.revisions {
            if revision_id(&r.tree, &r.parents, &r.author, &r.message) != r.id {
                return Err(refused(format!(
                    "bundle: revision {} is damaged",
                    r.short()
                )));
            }
            if let Some(p) = r.parents.iter().find(|p| !seen.contains(*p)) {
                return Err(refused(format!(
                    "bundle: parent {} of {} missing",
                    short(p),
                    r.short()
                )));
            }
            let has = |h: &str| -> Result<bool, SessionError> {
                Ok(bundle.blobs.contains_key(h) || self.conn.has_blob(h)?)
            };
            if !has(&r.tree)? {
                return Err(refused(format!("bundle: tree of {} missing", r.short())));
            }
            // Everything a new revision's tree names is there too (a
            // bundle cut short was taken, its revisions unreadable later).
            if !known.contains(&r.id) {
                let text = match bundle.blobs.get(&r.tree) {
                    Some(t) => t.clone(),
                    None => self.read_blob(&r.tree)?,
                };
                let tree = crate::trees::TreeBlob::parse(&text)
                    .map_err(|e| refused(format!("bundle: tree of {}: {e}", r.short())))?;
                // A split tree's nodes: from the bundle, else the store (one
                // missing: the bundle is not whole).
                let read = |h: &str| -> Result<String, SessionError> {
                    match bundle.blobs.get(h) {
                        Some(t) => Ok(t.clone()),
                        None if self.conn.has_blob(h)? => self.read_blob(h),
                        None => Err(refused(format!(
                            "bundle: a tree node of revision {} is missing (the file is not whole)",
                            r.short()
                        ))),
                    }
                };
                let mut nodes = crate::trees::Stored::new(&read);
                let objects = crate::trees::all_entries(&mut nodes, &tree)?;
                let named = objects
                    .iter()
                    .map(|o| (crate::trees::hex(&o.3), format!("{} {}", o.0.as_str(), o.1)))
                    .chain(tree.libraries().iter().map(|((k, n), h)| {
                        (crate::trees::hex(h), format!("library file {k}/{n}"))
                    }));
                for (h, what) in named {
                    if !has(&h)? {
                        return Err(refused(format!(
                            "bundle: {what} of revision {} is missing (the file is not whole)",
                            r.short()
                        )));
                    }
                }
            }
            seen.insert(r.id.clone());
            if !known.contains(&r.id) {
                new.push(r);
            }
        }
        if !seen.contains(&bundle.head) {
            return Err(refused("bundle: its head is not among its revisions"));
        }
        let name = as_branch.unwrap_or(&bundle.branch).trim().to_owned();
        let existing = self.find_ref(&name)?;
        match &existing {
            Some(r) if r.kind == RefKind::Tag => {
                return Err(refused(format!("\"{name}\" is a tag")));
            }
            Some(r) => {
                if self.head()? == Head::Branch(name.clone()) {
                    return Err(refused(format!(
                        "\"{name}\" is the current branch: import under another name and merge it"
                    )));
                }
                if self.is_line(&name)
                    && self.with_line(&name, |s| Ok(!s.status()?.changes.is_empty()))?
                {
                    return Err(refused(format!(
                        "branch \"{name}\" has uncommitted changes: import under another name and bring it in"
                    )));
                }
                self.check_branch_write(user, &name, false)?;
                if let Some(at) = &r.revision {
                    // Moved forward only: the branch's revision must be in
                    // the bundle's history.
                    if !bundle.revisions.iter().any(|x| x.id == *at) {
                        return Err(refused(format!(
                            "branch \"{name}\" has revisions the bundle lacks: import under another name and merge"
                        )));
                    }
                }
            }
            None => {
                self.check_ref_name(&name)?;
            }
        }
        // The blobs, the revisions and the line: all of it or nothing.
        self.unit(|s| {
            let tx = crate::Step::begin(&*s.conn)?;
            for (h, text) in &bundle.blobs {
                Self::write_blob(&*tx, h, text)?;
            }
            for r in &new {
                tx.put_revision_with_time(&RevisionRow {
                    id: r.id.clone(),
                    parents: serde_json::to_string(&r.parents).expect("serialises"),
                    author: r.author.clone(),
                    time: r.time.clone(),
                    message: r.message.clone(),
                    tree: r.tree.clone(),
                    seq: r.seq,
                })?;
            }
            Self::take_releases(&*tx, releases.as_ref(), new.iter().map(|r| r.id.as_str()))?;
            if existing.is_some() {
                tx.set_ref_revision(&name, &bundle.head)?;
            }
            tx.commit()?;
            // The route histories of the revisions brought in.
            s.sync_route_histories()?;
            // The line's working state: the bundle's head.
            if existing.is_some() && s.is_line(&name) {
                let state = s.revision_state(&bundle.head)?;
                s.with_line(&name, |s| {
                    let of = crate::held_releases::Brought::state(&bundle.head);
                    let note = format!("bundle {} imported", bundle.branch);
                    s.set_working(user, &state, &note, &of)
                })?;
            } else if existing.is_none() {
                s.create_line(user, &name, &bundle.head)?;
            }
            Ok(())
        })?;
        Ok(new.len())
    }
}

/// The line of `state` with its structure types placed and its strings'
/// insulator assemblies from its own libraries (`structures`,
/// `insulators`; one that keeps no insulators takes the shipped ones, as
/// OHL-Server and `ohl` do): the line as solved.
pub fn resolved_line(state: &State) -> Result<Line, String> {
    resolved_line_with(state, &[])
}

/// [`resolved_line`], its routes on the library releases of their own that
/// `entries` hold ([`Session::route_library_entries`]: a state does not keep
/// them).
pub fn resolved_line_with(
    state: &State,
    entries: &[crate::country::RouteEntry],
) -> Result<Line, String> {
    use ohl_structures::LibraryItem;
    let mut line = state.line().map_err(|e| e.to_string())?;
    if !entries.is_empty() {
        line.route_libraries = std::sync::Arc::new(crate::route_libraries_from(entries));
    }
    if !crate::libraries::needed(&line) {
        return Ok(line);
    }
    let mut structures = ohl_structures::StructureLibrary::default();
    for (name, text) in state.library_files("structures") {
        let path = std::path::Path::new(name);
        let item = ohl_structures::StructureType::parse(path, text).map_err(|e| e.to_string())?;
        structures.insert(path, item).map_err(|e| e.to_string())?;
    }
    for (name, text) in engine_files(entries, "structures")? {
        let path = std::path::Path::new(&name);
        let item = ohl_structures::StructureType::parse(path, &text).map_err(|e| e.to_string())?;
        structures.insert(path, item).map_err(|e| e.to_string())?;
    }
    let files = state.library_files("insulators");
    let mut insulators = if files.is_empty() {
        let shipped = ohl_core::files::shipped_library("insulators");
        ohl_structures::InsulatorLibrary::load_dir(&shipped).map_err(|e| e.to_string())?
    } else {
        ohl_structures::InsulatorLibrary::default()
    };
    for (name, text) in files {
        let path = std::path::Path::new(name);
        let item =
            ohl_structures::InsulatorAssembly::parse(path, text).map_err(|e| e.to_string())?;
        insulators.insert(path, item).map_err(|e| e.to_string())?;
    }
    for (name, text) in engine_files(entries, "insulators")? {
        let path = std::path::Path::new(&name);
        let item =
            ohl_structures::InsulatorAssembly::parse(path, &text).map_err(|e| e.to_string())?;
        insulators.insert(path, item).map_err(|e| e.to_string())?;
    }
    line.resolve(&structures, &insulators)
        .map_err(|e| e.to_string())
}

/// The files the engine reads the entries of `kind` from, by name.
pub(crate) fn engine_files(
    entries: &[crate::country::RouteEntry],
    kind: &str,
) -> Result<Vec<(String, String)>, String> {
    (entries.iter().filter(|e| e.kind == kind))
        .map(crate::country::RouteEntry::engine_file)
        .collect()
}
