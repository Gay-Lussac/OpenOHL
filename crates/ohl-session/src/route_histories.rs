// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Route histories** (roadmap O17, *Versions per route*, R1; ADR-0013):
//! each route keeps its own history beside the history of the whole line
//! ([`crate::versions`]).
//!
//! - A **route revision** records one route: the trie of its objects
//!   ([`crate::trees`], always split, so that a project file, a network's
//!   model, a replica and an offline copy make the same ids), its parents
//!   (the route's revisions before), author and message. Its id is the
//!   SHA-256 of these and of the route's name.
//! - **What belongs to which route**: the rules of shared towers
//!   ([`crate::shared`]: a structure on the routes it names, those of its
//!   tied alignment points and of every alignment within 5 m; a section on
//!   the routes all its structures share, else on all of theirs; a jumper
//!   on its sections', a spacer on its sections'), an electrical system on
//!   the routes of its sections, a circuit on those of the sections in it,
//!   a structure group on those of its structures, a circuit start on its
//!   structure's, an annotation on those of the structures and sections it
//!   is attached to. **An object on several routes is recorded on each**:
//!   its value stored once (blobs by hash), its tree entry on each route.
//! - **The model's own history** (route `""`, [`MODEL`]): the objects on
//!   no route (the line settings, performed checks' reports, a system or
//!   group with no member yet, an annotation attached to nothing) and the
//!   library files.
//! - A **change** links the route revisions one revision of the whole line
//!   made: every route whose objects differ from the first parent's (a
//!   merge's route revisions have the route's revision on each side as
//!   parents). One change per revision, made in the same unit of work
//!   when a commit, merge or revert writes the revision; revisions of
//!   before (a project of session schema 7 or older, a bundle brought in)
//!   have theirs **derived** when the project opens, by the same rule, so
//!   that a route revision made live and one derived are the same, id for
//!   id.
//! - **A route's main** is a ref of its own (`vc_route_ref`, name
//!   `main`): the route's revision at the line's `main`. **Tags per route**
//!   name a route revision; a **network snapshot** names every route's
//!   main at one moment (made by an admin). A tag of the whole line makes a
//!   tag of its name on every route and a snapshot of its name.
//! - **Rebuilt to the bit**: every revision's state is the union of its
//!   route revisions' objects and the model's ([`Session::rebuild_revision`],
//!   checked by [`Session::check_route_histories`]).
//!
//! Tables (session schema 8):
//!
//! ```sql
//! vc_change(id PRIMARY KEY, revision UNIQUE, kind, author, time, message, seq)
//! vc_route_revision(id PRIMARY KEY, route, parents, tree, change)   -- route '': the model's
//! vc_route_ref(route, name, kind, revision, user, time, note, PRIMARY KEY(route, name))
//! vc_snapshot(name PRIMARY KEY, id, routes, revision, user, time, note)
//! ```

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use ohl_line::Line;
use ohl_line::index::LineIndex;
use serde::Serialize;
use serde_json::Value;

use crate::shared::RouteOf;
use crate::store::{ChangeRow, RouteRefRow, RouteRevisionRow, SnapshotRow, Store};
use crate::trees::{self, H, Prefix, Stored, TreeBlob, TreeIndex, hex, sha};
use crate::versions::{MAIN, State, canonical, hash};
use crate::{Kind, Object, Role, Session, SessionError, refused};

/// The route name of the model's own history.
pub const MODEL: &str = "";

/// A route revision, with its change's author, time and message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteRevision {
    /// Id (SHA-256, hexadecimal).
    pub id: String,
    /// The route (`""`: the model's own history).
    pub route: String,
    /// The route's revisions before (two for a merge).
    pub parents: Vec<String>,
    /// Its tree's hash.
    pub tree: String,
    /// The change it was made in.
    pub change: String,
    /// The revision of the whole line of that change.
    pub revision: String,
    /// Who made it.
    pub author: String,
    /// When (UTC).
    pub time: String,
    /// Why.
    pub message: String,
    /// Last operation log entry when it was made.
    pub seq: i64,
}

impl RouteRevision {
    /// The first ten characters of the id.
    pub fn short(&self) -> &str {
        crate::versions::short(&self.id)
    }
}

/// A tag of a route, or a route's main.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteRef {
    /// The route (`""`: the model's own history).
    pub route: String,
    /// Name.
    pub name: String,
    /// `branch` (a route's main) or `tag`.
    pub kind: String,
    /// The route revision.
    pub revision: String,
    /// Who made it.
    pub user: String,
    /// When.
    pub time: String,
    /// Note.
    pub note: String,
}

/// A network snapshot: every route's revision at one moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// Name.
    pub name: String,
    /// Id: SHA-256 of its route revisions.
    pub id: String,
    /// The route revisions, by route (`""`: the model's own history).
    pub routes: BTreeMap<String, String>,
    /// The revision of the whole line it was taken at.
    pub revision: Option<String>,
    /// Who made it.
    pub user: String,
    /// When.
    pub time: String,
    /// Note.
    pub note: String,
}

/// What a route revision changed against its first parent: per object,
/// `added` (new to the model), `joined` (on the route now, in the model
/// before on other routes), `changed`, `deleted` (gone from the model) or
/// `left` (off the route, still in the model).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteChange {
    /// Its kind.
    pub kind: Kind,
    /// Its id.
    pub id: String,
    /// What happened to it on the route.
    pub what: &'static str,
}

/// What [`Session::check_route_histories`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RouteCheck {
    /// Revisions rebuilt from their route revisions, equal to their trees.
    pub revisions: usize,
    /// Route revisions read.
    pub route_revisions: usize,
    /// Tree entries of objects on more than one route, over all revisions'
    /// routes (an object on two routes: one extra entry).
    pub extra_entries: usize,
    /// What differed (empty: every revision rebuilt to the bit).
    pub problems: Vec<String>,
}

/// A whole revision's route heads: per route, its revision's id and tree.
pub(crate) type Heads = BTreeMap<String, (String, String)>;

/// An object's value hash when known from its JSON.
pub(crate) type Known<'a> = &'a dyn Fn(&(Kind, String), &Arc<Value>) -> Option<H>;

/// A tree's objects: (kind, id) → (place, value hash).
type Entries = BTreeMap<(Kind, String), (i64, H)>;

/// The routes of each object of a line's state, as the module's notes
/// count them (empty: the model's own history). `objects`: the state's
/// objects (library files left out by the caller or ignored).
pub(crate) fn membership(
    line: &Line,
    route_of: &RouteOf<'_>,
    objects: &BTreeMap<(Kind, String), Object>,
) -> HashMap<(Kind, String), BTreeSet<String>> {
    // Sections' routes by system and by circuit, worked out when first
    // needed.
    let mut by_system: Option<HashMap<String, BTreeSet<String>>> = None;
    let mut by_circuit: Option<HashMap<String, BTreeSet<String>>> = None;
    let sections = |by_system: &mut Option<HashMap<String, BTreeSet<String>>>,
                    by_circuit: &mut Option<HashMap<String, BTreeSet<String>>>| {
        if by_system.is_some() {
            return;
        }
        let (mut s, mut c): (
            HashMap<String, BTreeSet<String>>,
            HashMap<String, BTreeSet<String>>,
        ) = (HashMap::new(), HashMap::new());
        for x in &line.sections {
            let r = route_of.of(Kind::Section, &x.id);
            if let Some(system) = &x.system {
                s.entry(system.clone())
                    .or_default()
                    .extend(r.iter().cloned());
            }
            if !x.circuit_name.is_empty() {
                c.entry(x.circuit_name.clone())
                    .or_default()
                    .extend(r.iter().cloned());
            }
        }
        *by_system = Some(s);
        *by_circuit = Some(c);
    };
    let mut out = HashMap::with_capacity(objects.len());
    for ((kind, id), o) in objects {
        let routes: BTreeSet<String> = match kind {
            Kind::Route
            | Kind::Alignment
            | Kind::AlignmentPoint
            | Kind::Structure
            | Kind::Section
            | Kind::Jumper
            | Kind::Spacer => route_of.of(*kind, id),
            Kind::System => {
                sections(&mut by_system, &mut by_circuit);
                by_system
                    .as_ref()
                    .and_then(|m| m.get(id))
                    .cloned()
                    .unwrap_or_default()
            }
            Kind::Circuit => {
                sections(&mut by_system, &mut by_circuit);
                let m = by_circuit.as_ref().expect("made above");
                let mut r = m.get(id).cloned().unwrap_or_default();
                if let Some(name) = o.value.get("name").and_then(Value::as_str)
                    && let Some(more) = m.get(name)
                {
                    r.extend(more.iter().cloned());
                }
                r
            }
            Kind::StructureGroup => o
                .value
                .get("structures")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(Value::as_str)
                        .flat_map(|s| route_of.of(Kind::Structure, s))
                        .collect()
                })
                .unwrap_or_default(),
            Kind::CircuitStart => id
                .rsplit_once('@')
                .map(|(_, s)| route_of.of(Kind::Structure, s))
                .unwrap_or_default(),
            Kind::Annotation => {
                let mut r = BTreeSet::new();
                if let Some(anchors) = o.value.get("anchors") {
                    attached(anchors, &mut |kind, id| r.extend(route_of.of(kind, id)));
                }
                r
            }
            Kind::Meta | Kind::Report | Kind::Library | Kind::PointCloud => BTreeSet::new(),
        };
        out.insert((*kind, id.clone()), routes);
    }
    out
}

/// The structures and sections an annotation's anchors name.
fn attached(v: &Value, f: &mut dyn FnMut(Kind, &str)) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                match (k.as_str(), x) {
                    ("structure", Value::String(s)) => f(Kind::Structure, s),
                    ("section", Value::String(s)) => f(Kind::Section, s),
                    _ => attached(x, f),
                }
            }
        }
        Value::Array(list) => {
            for x in list {
                attached(x, f);
            }
        }
        _ => {}
    }
}

/// What one object is in the route tries: its JSON as hashed, place,
/// value hash and routes (`""` for the model's own history).
type Held = (Arc<Value>, i64, H, BTreeSet<String>);

/// The route tries of one project line's state, kept so that the next
/// change costs what changed (as [`TreeIndex`] for the whole line's tree).
#[derive(Debug, Default)]
pub(crate) struct RouteTrees {
    objects: HashMap<(Kind, String), Held>,
    libraries: BTreeMap<(String, String), H>,
    tries: BTreeMap<String, TreeIndex>,
    /// The whole revision whose route heads `heads` are.
    heads: Option<(String, Heads)>,
}

impl RouteTrees {
    /// Brings the tries to `objects` (library files skipped), their
    /// routes `routes` and the library files `libraries`. `known`: an
    /// object's value hash when known from its JSON (none: hashed here).
    pub(crate) fn advance(
        &mut self,
        objects: &BTreeMap<(Kind, String), Object>,
        known: Known<'_>,
        routes: &HashMap<(Kind, String), BTreeSet<String>>,
        libraries: &BTreeMap<(String, String), H>,
    ) {
        let model: BTreeSet<String> = [MODEL.to_owned()].into();
        let mut count = 0usize;
        for (key, o) in objects {
            if key.0 == Kind::Library {
                continue;
            }
            count += 1;
            let mut on = routes.get(key).cloned().unwrap_or_default();
            if on.is_empty() {
                on.clone_from(&model);
            }
            let held = self.objects.get(key);
            let h = match held {
                Some((v, _, h, _)) if Arc::ptr_eq(v, &o.value) => *h,
                _ => known(key, &o.value).unwrap_or_else(|| sha(&canonical(&o.value))),
            };
            if let Some((_, ord, hh, r)) = held
                && *ord == o.ord
                && *hh == h
                && *r == on
            {
                if !Arc::ptr_eq(&held.expect("matched").0, &o.value) {
                    let e = self.objects.get_mut(key).expect("matched");
                    e.0 = Arc::clone(&o.value);
                }
                continue;
            }
            if let Some((_, _, _, was)) = held {
                for r in was.difference(&on) {
                    if let Some(t) = self.tries.get_mut(r) {
                        t.remove_entry(key);
                    }
                }
            }
            for r in &on {
                self.tries
                    .entry(r.clone())
                    .or_default()
                    .put_entry(key, o.ord, h);
            }
            self.objects
                .insert(key.clone(), (Arc::clone(&o.value), o.ord, h, on));
        }
        if self.objects.len() > count {
            let gone: Vec<(Kind, String)> = self
                .objects
                .keys()
                .filter(|k| !objects.contains_key(*k))
                .cloned()
                .collect();
            for key in gone {
                if let Some((_, _, _, was)) = self.objects.remove(&key) {
                    for r in &was {
                        if let Some(t) = self.tries.get_mut(r) {
                            t.remove_entry(&key);
                        }
                    }
                }
            }
        }
        if *libraries != self.libraries {
            self.tries
                .entry(MODEL.to_owned())
                .or_default()
                .set_library_hashes(libraries);
            self.libraries.clone_from(libraries);
        }
    }
}

/// A route revision's id.
pub(crate) fn route_revision_id(
    route: &str,
    tree: &str,
    parents: &[String],
    author: &str,
    message: &str,
) -> String {
    hash(&canonical(&serde_json::json!({
        "route": route,
        "tree": tree,
        "parents": parents,
        "author": author,
        "message": message,
    })))
}

/// A change's id.
fn change_id(revision: &str, kind: &str, routes: &BTreeMap<String, String>) -> String {
    hash(&canonical(&serde_json::json!({
        "revision": revision,
        "kind": kind,
        "routes": routes,
    })))
}

/// A snapshot's id.
fn snapshot_id(routes: &BTreeMap<String, String>) -> String {
    hash(&canonical(&serde_json::json!({ "routes": routes })))
}

/// The text of an empty route tree (a route whose objects all went).
fn empty_root() -> (H, String) {
    let text = trees::root_text(None, &BTreeMap::new());
    (sha(&text), text)
}

/// The revision of the whole line a change records, as the change needs it.
pub(crate) struct Whole<'a> {
    pub(crate) id: &'a str,
    pub(crate) parents: &'a [String],
    pub(crate) author: &'a str,
    pub(crate) message: &'a str,
    pub(crate) time: &'a str,
    pub(crate) seq: i64,
}

impl Session {
    /// Whether this project keeps route histories (session schema 8).
    pub fn route_histories_kept(&self) -> bool {
        self.conn.route_histories()
    }

    pub(crate) fn routes_lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, RouteTrees>> {
        self.route_trees
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The route heads at revision `rev` of the whole line: per route, the
    /// route revision of the nearest change on its first-parent chain
    /// recording the route.
    pub(crate) fn heads_at(
        &self,
        store: &dyn Store,
        rev: &str,
        known: &HashMap<String, Heads>,
    ) -> Result<Heads, SessionError> {
        let mut chain = Vec::new();
        let mut cur = Some(rev.to_owned());
        let mut heads = Heads::new();
        while let Some(r) = cur {
            if let Some(h) = known.get(&r) {
                heads.clone_from(h);
                break;
            }
            let row = store
                .revision(&r)?
                .ok_or_else(|| refused(format!("no revision {}", crate::versions::short(&r))))?;
            let parents: Vec<String> = serde_json::from_str(&row.parents)
                .map_err(|e| SessionError::Store(e.to_string()))?;
            chain.push(r);
            cur = parents.into_iter().next();
        }
        for r in chain.iter().rev() {
            let change = store.change_of(r)?.ok_or_else(|| {
                SessionError::Store(format!(
                    "revision {} has no change of the route histories",
                    crate::versions::short(r)
                ))
            })?;
            for rr in store.route_revisions_of(&change.id)? {
                heads.insert(rr.route, (rr.id, rr.tree));
            }
        }
        Ok(heads)
    }

    /// Makes and writes into `tx` the change recording revision `whole`:
    /// a route revision for each route whose trie (`trees`, brought to
    /// the revision's state) differs from the route's head at the first
    /// parent. Returns the heads after it.
    pub(crate) fn write_change(
        &self,
        tx: &dyn Store,
        trees: &mut RouteTrees,
        whole: &Whole<'_>,
        known: &HashMap<String, Heads>,
    ) -> Result<Heads, SessionError> {
        let first = whole.parents.first();
        let before = match (first, &trees.heads) {
            (None, _) => Heads::new(),
            (Some(p), Some((at, h))) if at == p => h.clone(),
            (Some(p), _) => self.heads_at(tx, p, known)?,
        };
        let second = match whole.parents.get(1) {
            Some(p) => Some(self.heads_at(tx, p, known)?),
            None => None,
        };
        let kind = if whole.parents.len() > 1 {
            "merge"
        } else {
            "commit"
        };
        let mut routes: BTreeSet<String> = trees.tries.keys().cloned().collect();
        routes.extend(before.keys().cloned());
        let read = |h: &str| self.read_blob(h);
        let mut stored = Stored::new(&read);
        let mut rows = Vec::new();
        let mut blobs: Vec<(String, String)> = Vec::new();
        let mut after = before.clone();
        let empty = empty_root();
        for route in routes {
            let (root_h, root_text) = match trees.tries.get_mut(&route) {
                Some(t) => t.root(),
                None => empty.clone(),
            };
            let tree = hex(&root_h);
            let head = before.get(&route);
            match head {
                Some((_, t)) if *t == tree => continue,
                None if root_h == empty.0 => continue,
                _ => {}
            }
            let mut parents: Vec<String> = head.map(|(id, _)| id.clone()).into_iter().collect();
            if let Some(other) = second.as_ref().and_then(|s| s.get(&route))
                && head.is_none_or(|(id, _)| *id != other.0)
            {
                parents.push(other.0.clone());
            }
            let id = route_revision_id(&route, &tree, &parents, whole.author, whole.message);
            // The nodes new to this route's tree (the objects' blobs are
            // the whole revision's).
            if let Some(t) = trees.tries.get_mut(&route) {
                let parent_top = match head {
                    Some((_, ph)) => match TreeBlob::parse(&self.read_blob(ph)?)? {
                        TreeBlob::Split { objects, .. } => objects,
                        TreeBlob::Flat { .. } => None,
                    },
                    None => None,
                };
                let mut nodes = Vec::new();
                t.new_nodes(&mut stored, Prefix::ROOT, parent_top.as_ref(), &mut nodes)?;
                blobs.extend(nodes.into_iter().map(|(h, text)| (hex(&h), text)));
            }
            blobs.push((tree.clone(), root_text));
            after.insert(route.clone(), (id.clone(), tree.clone()));
            rows.push(RouteRevisionRow {
                id,
                route,
                parents: serde_json::to_string(&parents).expect("serialises"),
                tree,
                change: String::new(),
            });
        }
        Self::write_blobs(tx, &blobs)?;
        let by_route: BTreeMap<String, String> = rows
            .iter()
            .map(|r| (r.route.clone(), r.id.clone()))
            .collect();
        let id = change_id(whole.id, kind, &by_route);
        for r in &mut rows {
            r.change.clone_from(&id);
        }
        tx.put_change(
            &ChangeRow {
                id,
                revision: whole.id.to_owned(),
                kind: kind.to_owned(),
                author: whole.author.to_owned(),
                time: whole.time.to_owned(),
                message: whole.message.to_owned(),
                seq: whole.seq,
            },
            &rows,
        )?;
        trees.heads = Some((whole.id.to_owned(), after.clone()));
        Ok(after)
    }

    /// The routes of the line worked on's objects now (the place index
    /// used when the session has one).
    fn routes_now(&self) -> HashMap<(Kind, String), BTreeSet<String>> {
        let made;
        let index = match &self.index {
            Some(i) => i,
            None => {
                made = LineIndex::of(&self.line);
                &made
            }
        };
        let route_of = match &self.places {
            Some(p) => RouteOf::new(&self.line, index, p),
            None => RouteOf::fresh(&self.line, index),
        };
        membership(&self.line, &route_of, &self.objects)
    }

    /// Writes into `tx` the change of revision `whole`, just written from
    /// the working state of the line worked on, and moves the routes'
    /// mains when `branch` is `main`.
    pub(crate) fn record_change(
        &self,
        tx: &dyn Store,
        whole: &Whole<'_>,
        branch: Option<&str>,
    ) -> Result<(), SessionError> {
        let started = std::time::Instant::now();
        let routes = self.routes_now();
        let mut libraries = BTreeMap::new();
        let line_trees = self.trees_lock();
        let index = line_trees.get(&self.current);
        let mut all = self.routes_lock();
        let trees = all.entry(self.current.clone()).or_default();
        for ((k, _), o) in &self.objects {
            if *k == Kind::Library
                && let Some((kind, name, text)) = crate::library_entry(&o.value)
            {
                libraries.insert((kind, name), sha(&text));
            }
        }
        let known = |key: &(Kind, String), v: &Arc<Value>| index.and_then(|i| i.hash_of(key, v));
        trees.advance(&self.objects, &known, &routes, &libraries);
        drop(line_trees);
        let heads = self.write_change(tx, trees, whole, &HashMap::new())?;
        if branch == Some(MAIN) {
            Self::write_mains(tx, &heads, whole.author)?;
        }
        *self
            .route_ms
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) +=
            started.elapsed().as_secs_f64() * 1e3;
        Ok(())
    }

    /// The routes' mains (`vc_route_ref` `main`) set to `heads`.
    fn write_mains(tx: &dyn Store, heads: &Heads, user: &str) -> Result<(), SessionError> {
        let now: BTreeMap<String, String> = tx
            .route_refs()?
            .into_iter()
            .filter(|r| r.name == MAIN && r.kind == "branch")
            .map(|r| (r.route, r.revision))
            .collect();
        for (route, (id, _)) in heads {
            if now.get(route) != Some(id) {
                tx.put_route_ref(&RouteRefRow {
                    route: route.clone(),
                    name: MAIN.to_owned(),
                    kind: "branch".to_owned(),
                    revision: id.clone(),
                    user: user.to_owned(),
                    time: String::new(),
                    note: String::new(),
                })?;
            }
        }
        for route in now.keys() {
            if !heads.contains_key(route) {
                tx.delete_route_ref(route, MAIN)?;
            }
        }
        Ok(())
    }

    /// Brings the route histories up to date with the history of the
    /// whole line: a change derived for each revision that has none (a
    /// project of before session schema 8, a bundle brought in), parents
    /// first; the routes' mains moved to the line's `main`; a tag of the
    /// whole line given a tag of its name on every route and a snapshot.
    /// Returns the changes derived. A store keeping no route histories:
    /// nothing.
    pub fn sync_route_histories(&self) -> Result<usize, SessionError> {
        if !self.conn.route_histories() {
            return Ok(0);
        }
        let missing = self.conn.revisions_without_change()?;
        let mut derived = 0;
        let tx = crate::Step::begin(&*self.conn)?;
        if !missing.is_empty() {
            derived = self.derive_changes(&*tx, missing)?;
        }
        let refs = tx.refs()?;
        let mut known: HashMap<String, Heads> = HashMap::new();
        if let Some(main) = refs
            .iter()
            .find(|r| r.name == MAIN && r.kind == "branch")
            .and_then(|r| r.revision.clone())
        {
            let heads = self.heads_at(&*tx, &main, &known)?;
            known.insert(main.clone(), heads.clone());
            Self::write_mains(&*tx, &heads, "")?;
        }
        let snapshots: BTreeSet<String> = tx.snapshots()?.into_iter().map(|s| s.name).collect();
        let route_tags: BTreeSet<(String, String)> = tx
            .route_refs()?
            .into_iter()
            .map(|r| (r.route, r.name))
            .collect();
        for r in refs.iter().filter(|r| r.kind == "tag") {
            let Some(rev) = &r.revision else { continue };
            if snapshots.contains(&r.name) {
                continue;
            }
            let heads = self.heads_at(&*tx, rev, &known)?;
            let routes = live_heads(&heads);
            for (route, id) in &routes {
                if !route_tags.contains(&(route.clone(), r.name.clone())) {
                    tx.put_route_ref(&RouteRefRow {
                        route: route.clone(),
                        name: r.name.clone(),
                        kind: "tag".to_owned(),
                        revision: id.clone(),
                        user: r.user.clone(),
                        time: r.time.clone(),
                        note: r.note.clone(),
                    })?;
                }
            }
            tx.put_snapshot(&SnapshotRow {
                name: r.name.clone(),
                id: snapshot_id(&routes),
                routes: serde_json::to_string(&routes).expect("serialises"),
                revision: Some(rev.clone()),
                user: r.user.clone(),
                time: r.time.clone(),
                note: r.note.clone(),
            })?;
        }
        tx.commit()?;
        Ok(derived)
    }

    /// Derives the changes of revisions `missing` (parents first) into
    /// `tx`, each revision's objects read from its tree (a blob read once,
    /// its JSON shared between revisions), its line made and its objects'
    /// routes counted as a live change counts them.
    fn derive_changes(&self, tx: &dyn Store, missing: Vec<String>) -> Result<usize, SessionError> {
        let mut rows: BTreeMap<String, (Vec<String>, crate::store::RevisionRow)> = BTreeMap::new();
        for id in &missing {
            let row = tx
                .revision(id)?
                .ok_or_else(|| SessionError::Store(format!("revision {id} went")))?;
            let parents: Vec<String> = serde_json::from_str(&row.parents)
                .map_err(|e| SessionError::Store(e.to_string()))?;
            rows.insert(id.clone(), (parents, row));
        }
        // Parents first, in the order the revisions were made.
        let mut order = Vec::new();
        let mut done: BTreeSet<String> = BTreeSet::new();
        let mut left: Vec<String> = missing;
        while !left.is_empty() {
            let before = left.len();
            left.retain(|id| {
                let (parents, _) = &rows[id];
                if parents
                    .iter()
                    .all(|p| !rows.contains_key(p) || done.contains(p))
                {
                    order.push(id.clone());
                    done.insert(id.clone());
                    false
                } else {
                    true
                }
            });
            if left.len() == before {
                return Err(SessionError::Store(
                    "the history of the whole line has a cycle".into(),
                ));
            }
        }
        let mut values: HashMap<H, Arc<Value>> = HashMap::new();
        let mut trees = RouteTrees::default();
        let mut known: HashMap<String, Heads> = HashMap::new();
        // (The unit of work's own writes are read on its connection.)
        let read = |h: &str| self.read_blob(h);
        for id in &order {
            let (parents, row) = &rows[id];
            let tree = TreeBlob::parse(&read(&row.tree)?)?;
            let mut nodes = Stored::new(&read);
            let entries = trees::all_entries(&mut nodes, &tree)?;
            let mut objects: BTreeMap<(Kind, String), Object> = BTreeMap::new();
            let mut hashes: HashMap<(Kind, String), H> = HashMap::with_capacity(entries.len());
            for (kind, oid, ord, h) in entries {
                let v = match values.get(&h) {
                    Some(v) => Arc::clone(v),
                    None => {
                        let v: Value = serde_json::from_str(&read(&hex(&h))?)
                            .map_err(|e| SessionError::Store(format!("an object: {e}")))?;
                        let v = Arc::new(v);
                        values.insert(h, Arc::clone(&v));
                        v
                    }
                };
                hashes.insert((kind, oid.clone()), h);
                objects.insert(
                    (kind, oid),
                    Object {
                        ord,
                        version: 1,
                        value: v,
                    },
                );
            }
            // (A state whose line cannot be made, none known: its
            // objects on no route.)
            let routes = match crate::line_of(&objects) {
                Ok(line) if !objects.is_empty() => {
                    let index = LineIndex::of(&line);
                    let route_of = RouteOf::fresh(&line, &index);
                    membership(&line, &route_of, &objects)
                }
                _ => HashMap::new(),
            };
            let known_hash = |key: &(Kind, String), _: &Arc<Value>| hashes.get(key).copied();
            trees.advance(&objects, &known_hash, &routes, tree.libraries());
            let heads = self.write_change(
                tx,
                &mut trees,
                &Whole {
                    id,
                    parents,
                    author: &row.author,
                    message: &row.message,
                    time: &row.time,
                    seq: row.seq,
                },
                &known,
            )?;
            known.insert(id.clone(), heads);
        }
        Ok(order.len())
    }

    /// The route revisions of route `route` (`""`: the model's own
    /// history), newest first.
    pub fn route_history(&self, route: &str) -> Result<Vec<RouteRevision>, SessionError> {
        let changes: HashMap<String, ChangeRow> = self
            .conn
            .changes()?
            .into_iter()
            .map(|c| (c.id.clone(), c))
            .collect();
        let mut out = Vec::new();
        for r in self.conn.route_revisions(Some(route))? {
            out.push(route_revision_of(r, &changes)?);
        }
        out.reverse();
        Ok(out)
    }

    /// Route revision `id` (or a unique beginning of it, or a route's tag
    /// as `ROUTE:TAG`, or `ROUTE:main`).
    pub fn route_revision(&self, id: &str) -> Result<RouteRevision, SessionError> {
        let id = self.resolve_route_revision(id)?;
        let row = self
            .conn
            .route_revision(&id)?
            .ok_or_else(|| refused(format!("no route revision {id}")))?;
        let change = self
            .conn
            .changes()?
            .into_iter()
            .find(|c| c.id == row.change)
            .ok_or_else(|| SessionError::Store(format!("change {} missing", row.change)))?;
        route_revision_of(row, &HashMap::from([(change.id.clone(), change)]))
    }

    /// The full id of route revision `name`: an id, a unique beginning of
    /// one, or `ROUTE:NAME` naming a route's tag or main.
    pub fn resolve_route_revision(&self, name: &str) -> Result<String, SessionError> {
        let name = name.trim();
        if let Some((route, r)) = name.rsplit_once(':') {
            return self
                .conn
                .route_refs()?
                .into_iter()
                .find(|x| x.route == route && x.name == r)
                .map(|x| x.revision)
                .ok_or_else(|| refused(format!("route \"{route}\" has no tag or main \"{r}\"")));
        }
        if name.len() < 4 {
            return Err(refused(format!(
                "\"{name}\": a route revision by at least 4 characters of its id, or ROUTE:TAG"
            )));
        }
        let found: Vec<String> = self
            .conn
            .route_revisions(None)?
            .into_iter()
            .map(|r| r.id)
            .filter(|id| id.starts_with(name))
            .take(2)
            .collect();
        match found.as_slice() {
            [one] => Ok(one.clone()),
            [] => Err(refused(format!("no route revision \"{name}\""))),
            _ => Err(refused(format!("\"{name}\" names several route revisions"))),
        }
    }

    /// The objects of route revision `id` (the model's own history: with
    /// the library files).
    pub fn route_revision_state(&self, id: &str) -> Result<State, SessionError> {
        let r = self.route_revision(id)?;
        self.tree_state(&r.tree)
    }

    /// The state of a stored split tree.
    fn tree_state(&self, tree: &str) -> Result<State, SessionError> {
        let tree = self.stored_tree(tree)?;
        let read = |h: &str| self.read_blob(h);
        let mut nodes = Stored::new(&read);
        let entries = trees::all_entries(&mut nodes, &tree)?;
        let mut state = State {
            objects: self
                .stored_values(entries.into_iter().map(|(k, id, o, h)| ((k, id), (o, h))))?,
            libraries: BTreeMap::new(),
        };
        for ((kind, name), h) in tree.libraries() {
            state
                .libraries
                .insert((kind.clone(), name.clone()), self.read_blob(&hex(h))?);
        }
        Ok(state)
    }

    /// The entries of a stored tree: (kind, id) → (place, value hash).
    fn tree_entries(&self, tree: &str) -> Result<Entries, SessionError> {
        let tree = self.stored_tree(tree)?;
        let read = |h: &str| self.read_blob(h);
        let mut nodes = Stored::new(&read);
        Ok(trees::all_entries(&mut nodes, &tree)?
            .into_iter()
            .map(|(k, id, o, h)| ((k, id), (o, h)))
            .collect())
    }

    /// What route revision `id` changed against its first parent (see
    /// [`RouteChange`]).
    pub fn route_changes(&self, id: &str) -> Result<Vec<RouteChange>, SessionError> {
        let r = self.route_revision(id)?;
        let now = self.tree_entries(&r.tree)?;
        let then = match r.parents.first() {
            Some(p) => {
                let p = self
                    .conn
                    .route_revision(p)?
                    .ok_or_else(|| SessionError::Store(format!("route revision {p} missing")))?;
                self.tree_entries(&p.tree)?
            }
            None => BTreeMap::new(),
        };
        // The whole line before and after, to tell joined from added.
        let whole_now = self.tree_entries(&self.revision(&r.revision)?.tree)?;
        let whole_then = match self.revision(&r.revision)?.parents.first() {
            Some(p) => self.tree_entries(&self.revision(p)?.tree)?,
            None => BTreeMap::new(),
        };
        let mut out = Vec::new();
        for key in now.keys().chain(then.keys()).collect::<BTreeSet<_>>() {
            let what = match (then.get(key), now.get(key)) {
                (None, Some(_)) if whole_then.contains_key(key) => "joined",
                (None, Some(_)) => "added",
                (Some(_), None) if whole_now.contains_key(key) => "left",
                (Some(_), None) => "deleted",
                (Some(a), Some(b)) if a != b => "changed",
                _ => continue,
            };
            out.push(RouteChange {
                kind: key.0,
                id: key.1.clone(),
                what,
            });
        }
        Ok(out)
    }

    /// The operation log's entries of route revision `id`: those made
    /// since the route's revision before it (its first parent; the log
    /// entry each revision was made after) up to its own that changed an
    /// object on the route before or after them (the model's own history:
    /// its library files too). The log's routes are worked out from the
    /// route trees, not kept in the log.
    pub fn route_log(&self, id: &str) -> Result<Vec<crate::LogEntry>, SessionError> {
        let r = self.route_revision(id)?;
        let keys = |tree: &str| -> Result<BTreeSet<(Kind, String)>, SessionError> {
            let mut out: BTreeSet<(Kind, String)> = self.tree_entries(tree)?.into_keys().collect();
            for (kind, name) in self.stored_tree(tree)?.libraries().keys() {
                out.insert((Kind::Library, crate::library_id(kind, name)));
            }
            Ok(out)
        };
        let mut on = keys(&r.tree)?;
        let from = match r.parents.first() {
            Some(p) => {
                let p = self.route_revision(p)?;
                on.extend(keys(&p.tree)?);
                p.seq
            }
            None => 0,
        };
        Ok(self
            .log()?
            .into_iter()
            .filter(|e| e.seq > from && e.seq <= r.seq && e.objects.iter().any(|k| on.contains(k)))
            .collect())
    }

    /// The tree entries of the routes at revision `at` of the whole line
    /// (a branch, tag or revision): every route's and the model's, and
    /// how many of them are extra — an object on two routes: one extra.
    pub fn route_entries(&self, at: &str) -> Result<(usize, usize), SessionError> {
        let rev = self.resolve_revision(at)?;
        let heads = self.heads_at(&*self.conn, &rev, &HashMap::new())?;
        let (entries, _, extra) = self.rebuilt_entries(&heads)?;
        Ok((entries.len() + extra, extra))
    }

    /// The time spent recording the route histories of the commits,
    /// merges and reverts of this session, ms (measurements).
    pub fn route_histories_ms(&self) -> f64 {
        *self
            .route_ms
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The routes' refs: their mains and tags, by route and name.
    pub fn route_refs(&self) -> Result<Vec<RouteRef>, SessionError> {
        Ok(self
            .conn
            .route_refs()?
            .into_iter()
            .map(|r| RouteRef {
                route: r.route,
                name: r.name,
                kind: r.kind,
                revision: r.revision,
                user: r.user,
                time: r.time,
                note: r.note,
            })
            .collect())
    }

    /// Each route's main: its revision at the line's `main` (the routes
    /// whose objects all went included, their trees empty).
    pub fn route_mains(&self) -> Result<BTreeMap<String, String>, SessionError> {
        Ok(self
            .route_refs()?
            .into_iter()
            .filter(|r| r.name == MAIN && r.kind == "branch")
            .map(|r| (r.route, r.revision))
            .collect())
    }

    /// The route revisions at revision `at` of the whole line (a branch,
    /// tag or revision), by route; routes whose objects all went left out.
    pub fn route_heads(&self, at: &str) -> Result<BTreeMap<String, String>, SessionError> {
        let rev = self.resolve_revision(at)?;
        let heads = self.heads_at(&*self.conn, &rev, &HashMap::new())?;
        Ok(live_heads(&heads))
    }

    /// Tags route revision `at` (default: the route's main) of route
    /// `route` as `name`. Made by who may edit the route: a designer
    /// whose working set, if any, holds it.
    pub fn tag_route(
        &self,
        user: &str,
        route: &str,
        name: &str,
        at: Option<&str>,
        note: &str,
    ) -> Result<String, SessionError> {
        self.require(user, Role::Designer)?;
        if route != MODEL
            && let Some(w) = self.working_routes(user)
            && !w.contains(route)
        {
            return Err(refused(format!(
                "route \"{route}\" is not in {user}'s working set: its tags are made by who edits it"
            )));
        }
        let name = name.trim();
        let ok = !name.is_empty()
            && name.len() <= 100
            && !name.eq_ignore_ascii_case(MAIN)
            && !name.contains(':')
            && !name.chars().any(char::is_control);
        if !ok {
            return Err(refused(format!(
                "\"{name}\": a route's tag of 1 to 100 characters, without ':' (and not main)"
            )));
        }
        let refs = self.conn.route_refs()?;
        if refs.iter().any(|r| r.route == route && r.name == name) {
            return Err(refused(format!(
                "route \"{route}\" has a tag \"{name}\" already"
            )));
        }
        let rev = match at {
            Some(a) => {
                let id = self.resolve_route_revision(a)?;
                let r = self
                    .conn
                    .route_revision(&id)?
                    .ok_or_else(|| refused(format!("no route revision {a}")))?;
                if r.route != route {
                    return Err(refused(format!(
                        "route revision {} is of route \"{}\", not \"{route}\"",
                        crate::versions::short(&id),
                        r.route
                    )));
                }
                id
            }
            None => refs
                .iter()
                .find(|r| r.route == route && r.name == MAIN)
                .map(|r| r.revision.clone())
                .ok_or_else(|| refused(format!("route \"{route}\" has no revision on main yet")))?,
        };
        self.conn.put_route_ref(&RouteRefRow {
            route: route.to_owned(),
            name: name.to_owned(),
            kind: "tag".to_owned(),
            revision: rev.clone(),
            user: user.to_owned(),
            time: String::new(),
            note: note.trim().to_owned(),
        })?;
        Ok(rev)
    }

    /// Takes a network snapshot `name`: every route's main now. Admins only.
    pub fn take_snapshot(
        &self,
        admin: &str,
        name: &str,
        note: &str,
    ) -> Result<Snapshot, SessionError> {
        self.require(admin, Role::Admin)?;
        let name = name.trim();
        if name.is_empty() || name.len() > 100 || name.chars().any(char::is_control) {
            return Err(refused(format!(
                "\"{name}\": a snapshot's name of 1 to 100 characters"
            )));
        }
        if self.conn.snapshots()?.iter().any(|s| s.name == name) {
            return Err(refused(format!("a snapshot \"{name}\" exists already")));
        }
        let main = self.branch_revision(MAIN)?;
        let Some(main) = main else {
            return Err(refused("no revision on main yet: commit first"));
        };
        let heads = self.heads_at(&*self.conn, &main, &HashMap::new())?;
        let routes = live_heads(&heads);
        self.conn.put_snapshot(&SnapshotRow {
            name: name.to_owned(),
            id: snapshot_id(&routes),
            routes: serde_json::to_string(&routes).expect("serialises"),
            revision: Some(main),
            user: admin.to_owned(),
            time: String::new(),
            note: note.trim().to_owned(),
        })?;
        self.snapshots()?
            .into_iter()
            .find(|s| s.name == name)
            .ok_or_else(|| SessionError::Store("a snapshot went while written".into()))
    }

    /// The network snapshots, by name.
    pub fn snapshots(&self) -> Result<Vec<Snapshot>, SessionError> {
        self.conn
            .snapshots()?
            .into_iter()
            .map(|s| {
                Ok(Snapshot {
                    routes: serde_json::from_str(&s.routes)
                        .map_err(|e| SessionError::Store(e.to_string()))?,
                    name: s.name,
                    id: s.id,
                    revision: s.revision,
                    user: s.user,
                    time: s.time,
                    note: s.note,
                })
            })
            .collect()
    }

    /// The state of revision `rev` of the whole line rebuilt from its
    /// route revisions: the objects of every route's tree and of the
    /// model's (an object on several routes taken once: refused when its
    /// entries differ), the library files from the model's.
    pub fn rebuild_revision(&self, rev: &str) -> Result<State, SessionError> {
        let rev = self.resolve_revision(rev)?;
        let heads = self.heads_at(&*self.conn, &rev, &HashMap::new())?;
        let (entries, libraries, _) = self.rebuilt_entries(&heads)?;
        let mut state = State {
            objects: self.stored_values(entries.into_iter())?,
            libraries: BTreeMap::new(),
        };
        for (k, h) in libraries {
            state.libraries.insert(k, self.read_blob(&hex(&h))?);
        }
        Ok(state)
    }

    /// The entries of every route tree of `heads`, joined; the library
    /// files; the extra entries of objects on several routes.
    #[allow(clippy::type_complexity)]
    fn rebuilt_entries(
        &self,
        heads: &Heads,
    ) -> Result<
        (
            BTreeMap<(Kind, String), (i64, H)>,
            BTreeMap<(String, String), H>,
            usize,
        ),
        SessionError,
    > {
        let mut entries: BTreeMap<(Kind, String), (i64, H)> = BTreeMap::new();
        let mut libraries = BTreeMap::new();
        let mut extra = 0;
        for (route, (_, tree)) in heads {
            let blob = self.stored_tree(tree)?;
            if route == MODEL {
                libraries.clone_from(blob.libraries());
            }
            for (key, e) in self.tree_entries(tree)? {
                match entries.get(&key) {
                    Some(x) if *x != e => {
                        return Err(SessionError::Store(format!(
                            "{} {} differs between the routes holding it",
                            key.0.as_str(),
                            key.1
                        )));
                    }
                    Some(_) => extra += 1,
                    None => {
                        entries.insert(key, e);
                    }
                }
            }
        }
        Ok((entries, libraries, extra))
    }

    /// Checks every revision of the whole line against its route
    /// revisions: rebuilt, its objects and library files are its tree's,
    /// to the bit (each object's place and value hash); an object on
    /// several routes the same on each.
    pub fn check_route_histories(&self) -> Result<RouteCheck, SessionError> {
        let mut check = RouteCheck::default();
        if !self.conn.route_histories() {
            return Ok(check);
        }
        let mut known: HashMap<String, Heads> = HashMap::new();
        let mut revisions = self.conn.revisions()?;
        revisions.reverse();
        check.route_revisions = self.conn.route_revisions(None)?.len();
        for r in revisions {
            let heads = match self.heads_at(&*self.conn, &r.id, &known) {
                Ok(h) => h,
                Err(e) => {
                    check
                        .problems
                        .push(format!("{}: {e}", crate::versions::short(&r.id)));
                    continue;
                }
            };
            let tree = self.stored_tree(&r.tree)?;
            let read = |h: &str| self.read_blob(h);
            let mut nodes = Stored::new(&read);
            let whole: BTreeMap<(Kind, String), (i64, H)> = trees::all_entries(&mut nodes, &tree)?
                .into_iter()
                .map(|(k, id, o, h)| ((k, id), (o, h)))
                .collect();
            match self.rebuilt_entries(&heads) {
                Ok((entries, libraries, extra)) => {
                    check.extra_entries += extra;
                    if entries != whole {
                        let differ = whole
                            .iter()
                            .filter(|(k, v)| entries.get(*k) != Some(*v))
                            .count()
                            + entries.keys().filter(|k| !whole.contains_key(*k)).count();
                        check.problems.push(format!(
                            "{}: {differ} objects differ from the revision's",
                            crate::versions::short(&r.id)
                        ));
                    } else if libraries != *tree.libraries() {
                        check.problems.push(format!(
                            "{}: the library files differ from the revision's",
                            crate::versions::short(&r.id)
                        ));
                    }
                }
                Err(e) => check
                    .problems
                    .push(format!("{}: {e}", crate::versions::short(&r.id))),
            }
            known.insert(r.id.clone(), heads);
            check.revisions += 1;
        }
        Ok(check)
    }
}

/// The route revisions of `heads` whose trees hold something (a route
/// whose objects all went left out), by route.
fn live_heads(heads: &Heads) -> BTreeMap<String, String> {
    let empty = hex(&empty_root().0);
    heads
        .iter()
        .filter(|(_, (_, tree))| *tree != empty)
        .map(|(route, (id, _))| (route.clone(), id.clone()))
        .collect()
}

/// A route revision with its change's author, time and message.
fn route_revision_of(
    r: RouteRevisionRow,
    changes: &HashMap<String, ChangeRow>,
) -> Result<RouteRevision, SessionError> {
    let c = changes
        .get(&r.change)
        .ok_or_else(|| SessionError::Store(format!("change {} missing", r.change)))?;
    Ok(RouteRevision {
        parents: serde_json::from_str(&r.parents)
            .map_err(|e| SessionError::Store(e.to_string()))?,
        id: r.id,
        route: r.route,
        tree: r.tree,
        change: r.change,
        revision: c.revision.clone(),
        author: c.author.clone(),
        time: c.time.clone(),
        message: c.message.clone(),
        seq: c.seq,
    })
}
