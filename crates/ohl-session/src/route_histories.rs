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
//!   SHA-256 of these, of the route's name and of what its change makes
//!   on every route (each route revision's tree and parents): two changes
//!   making the same route revision but differing elsewhere make two
//!   (since 2026-12-12; ids made before keep the rule of then, without
//!   what the change makes, and are checked by it).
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
    /// Revisions that keep the library releases their routes held
    /// ([`crate::revision_releases`]), each list and text read.
    pub releases_kept: usize,
    /// What differed (empty: every revision rebuilt to the bit, every
    /// route revision's id its content's, every change holding the route
    /// revisions it made).
    pub problems: Vec<String>,
}

/// A whole revision's route heads: per route, its revision's id and tree.
pub(crate) type Heads = BTreeMap<String, (String, String)>;

/// An object's value hash when known from its JSON.
pub(crate) type Known<'a> = &'a dyn Fn(&(Kind, String), &crate::Json) -> Option<H>;

/// A tree's objects: (kind, id) → (place, value hash).
type Entries = BTreeMap<(Kind, String), (i64, H)>;

/// An object's key: kind and id.
type Key = (Kind, String);

/// The routes of each object (empty: the model's own history).
pub(crate) type Members = HashMap<Key, BTreeSet<String>>;

/// The routes of the sections of each electrical system and of each
/// circuit (by circuit name), the sections' routes given by `section`.
pub(crate) type BySystem = (
    HashMap<String, BTreeSet<String>>,
    HashMap<String, BTreeSet<String>>,
);

fn by_system(line: &Line, section: &dyn Fn(&str) -> BTreeSet<String>) -> BySystem {
    let (mut s, mut c): BySystem = (HashMap::new(), HashMap::new());
    for x in &line.sections {
        let r = section(&x.id);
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
    (s, c)
}

/// The routes of object `kind`/`id` (value `o`), the systems' and
/// circuits' made by `systems` when first needed.
fn object_routes(
    kind: Kind,
    id: &str,
    o: &Object,
    route_of: &RouteOf<'_>,
    systems: &mut dyn FnMut() -> std::rc::Rc<BySystem>,
) -> BTreeSet<String> {
    match kind {
        Kind::Route
        | Kind::Alignment
        | Kind::AlignmentPoint
        | Kind::Structure
        | Kind::Section
        | Kind::Jumper
        | Kind::Spacer => route_of.of(kind, id),
        Kind::System => systems().0.get(id).cloned().unwrap_or_default(),
        Kind::Circuit => {
            let m = systems();
            let mut r = m.1.get(id).cloned().unwrap_or_default();
            if let Some(name) = o.value.get_str("name")
                && let Some(more) = m.1.get(&name)
            {
                r.extend(more.iter().cloned());
            }
            r
        }
        Kind::StructureGroup => match o.value.get("structures") {
            Some(Value::Array(list)) => list
                .iter()
                .filter_map(Value::as_str)
                .flat_map(|s| route_of.of(Kind::Structure, s))
                .collect(),
            _ => BTreeSet::new(),
        },
        Kind::CircuitStart => id
            .rsplit_once('@')
            .map(|(_, s)| route_of.of(Kind::Structure, s))
            .unwrap_or_default(),
        Kind::Annotation => {
            let mut r = BTreeSet::new();
            if let Some(anchors) = o.value.get("anchors") {
                attached(&anchors, &mut |kind, id| r.extend(route_of.of(kind, id)));
            }
            r
        }
        Kind::Meta | Kind::Report | Kind::Library | Kind::PointCloud | Kind::Surface => {
            BTreeSet::new()
        }
    }
}

/// The routes of each object of a line's state, as the module's notes
/// count them (empty: the model's own history). `objects`: the state's
/// objects (library files left out).
pub(crate) fn membership(
    line: &Line,
    route_of: &RouteOf<'_>,
    objects: &BTreeMap<Key, Object>,
) -> Members {
    let mut made: Option<std::rc::Rc<BySystem>> = None;
    let mut systems = || {
        made.get_or_insert_with(|| {
            std::rc::Rc::new(by_system(line, &|id| route_of.of(Kind::Section, id)))
        })
        .clone()
    };
    let mut out = HashMap::with_capacity(objects.len());
    for ((kind, id), o) in objects {
        if *kind == Kind::Library {
            continue;
        }
        let routes = object_routes(*kind, id, o, route_of, &mut systems);
        out.insert((*kind, id.clone()), routes);
    }
    out
}

/// The routes of one object of `line` (`key`, value `o`) as [`membership`]
/// counts them (empty: the model's own history); the systems' and
/// circuits' routes made in `made` when first needed (R3's page).
pub(crate) fn routes_of_object(
    line: &Line,
    key: &Key,
    o: &Object,
    route_of: &RouteOf<'_>,
    made: &mut Option<std::rc::Rc<BySystem>>,
) -> BTreeSet<String> {
    if key.0 == Kind::Library {
        return BTreeSet::new();
    }
    let mut systems = || {
        made.get_or_insert_with(|| {
            std::rc::Rc::new(by_system(line, &|id| route_of.of(Kind::Section, id)))
        })
        .clone()
    };
    object_routes(key.0, &key.1, o, route_of, &mut systems)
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

/// The systems and circuits, never asked where they are counted apart.
fn no_systems() -> std::rc::Rc<BySystem> {
    unreachable!("systems and circuits are counted apart")
}

/// The objects of kind `kind` of `objects`.
fn of_kind_in(objects: &BTreeMap<Key, Object>, kind: Kind) -> impl Iterator<Item = &String> {
    objects
        .range((kind, String::new())..)
        .take_while(move |((k, _), _)| *k == kind)
        .map(|((_, id), _)| id)
}

/// Brings `members` (as [`membership`] counts them) to `objects` after
/// the objects `changed` changed (added, changed or gone), counting again
/// only what they can move: a structure's routes depend on itself, the
/// routes and alignments; a section's on its structures'; a jumper's and
/// a spacer's on sections and structures; a system's and a circuit's on
/// their sections'; a structure group's and a circuit start's on
/// structures'; an annotation's on structures' and sections'. An
/// alignment point moved or tied anew moves the routes of the structures
/// it is or was tied to and of those within reach of the alignments'
/// pieces on either side of it, where it was and where it is (`before`:
/// the values of the objects changed as they were). Returns the objects
/// counted again; `None` when only a whole count is right (a route or an
/// alignment changed, an alignment point added or gone).
pub(crate) fn update_members(
    members: &mut Members,
    line: &Line,
    index: &LineIndex,
    route_of: &RouteOf<'_>,
    objects: &BTreeMap<Key, Object>,
    changed: &BTreeSet<Key>,
    before: &HashMap<Key, crate::Json>,
) -> Option<BTreeSet<Key>> {
    use ohl_line::index::Of;
    if changed.iter().any(|(k, id)| match k {
        Kind::Route | Kind::Alignment => true,
        Kind::AlignmentPoint => {
            index.position(Of::AlignmentPoint, id).is_none()
                || !before.contains_key(&(Kind::AlignmentPoint, id.clone()))
        }
        _ => false,
    }) {
        return None;
    }
    let has = |kind: Kind| changed.iter().any(|(k, _)| *k == kind);
    let changed_of = |kind: Kind| {
        changed
            .iter()
            .filter(move |(k, _)| *k == kind)
            .map(|(_, id)| id.clone())
    };
    let mut touched: BTreeSet<Key> = BTreeSet::new();
    let count = |members: &mut Members,
                 touched: &mut BTreeSet<Key>,
                 key: Key,
                 routes: &mut dyn FnMut(&Object) -> BTreeSet<String>|
     -> bool {
        let now = objects.get(&key).map(&mut *routes);
        let moved = members.get(&key) != now.as_ref();
        match now {
            Some(r) => members.insert(key.clone(), r),
            None => members.remove(&key),
        };
        touched.insert(key);
        moved
    };
    // Alignment points, and the structures they can move.
    let mut structures: BTreeSet<String> = changed_of(Kind::Structure).collect();
    let points: Vec<String> = changed_of(Kind::AlignmentPoint).collect();
    if !points.is_empty() {
        let plan = |v: &Value| -> Option<[f64; 2]> {
            let p = v.get("position")?.as_array()?;
            Some([p.first()?.as_f64()?, p.get(1)?.as_f64()?])
        };
        let tied = |v: &Value| {
            v.get("structure")
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        // Where a point is now and was (a point not changed: now only).
        let places = |id: &str| -> Vec<[f64; 2]> {
            let mut out = Vec::new();
            if let Some(p) = index.alignment_point(line, id) {
                out.push([p.position[0], p.position[1]]);
            }
            if let Some(v) = before.get(&(Kind::AlignmentPoint, id.to_owned())) {
                out.extend(plan(&v.value()));
            }
            out
        };
        // Per point changed: the bounds of where it is and was and of its
        // neighbours on each alignment (the pieces on either side).
        let mut boxes: Vec<[f64; 4]> = Vec::new();
        for id in &points {
            let key = (Kind::AlignmentPoint, id.clone());
            count(members, &mut touched, key.clone(), &mut |o| {
                object_routes(Kind::AlignmentPoint, id, o, route_of, &mut no_systems)
            });
            structures.extend(objects.get(&key).and_then(|o| tied(&o.value.value())));
            structures.extend(before.get(&key).and_then(|v| tied(&v.value())));
            let mut at = places(id);
            for a in index.referrers_of(Of::AlignmentPoint, id, Of::Alignment) {
                let Some(a) = index
                    .position(Of::Alignment, a)
                    .and_then(|k| line.alignments.get(k))
                else {
                    continue;
                };
                for (k, q) in a.points.iter().enumerate() {
                    if q == id {
                        for n in [k.checked_sub(1), Some(k + 1)].into_iter().flatten() {
                            if let Some(n) = a.points.get(n) {
                                at.extend(places(n));
                            }
                        }
                    }
                }
            }
            if let Some(first) = at.first() {
                let mut b = [first[0], first[1], first[0], first[1]];
                for p in &at {
                    b = [
                        b[0].min(p[0]),
                        b[1].min(p[1]),
                        b[2].max(p[0]),
                        b[3].max(p[1]),
                    ];
                }
                boxes.push(b);
            }
        }
        // The structures within reach of a box (reach as the rule counts
        // it, and a metre more), the boxes looked up in cells.
        let reach = ohl_line::route::NEAR_ALIGNMENT + 1.0;
        const CELL: f64 = 250.0;
        let cell = |v: f64| (v / CELL).floor() as i64;
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (k, b) in boxes.iter().enumerate() {
            let (lo, hi) = ([b[0] - reach, b[1] - reach], [b[2] + reach, b[3] + reach]);
            let Some(mine) = ohl_core::grid::Cells::touched(lo, hi, CELL, 4096) else {
                // (A piece across a country: every structure looked at.)
                cells.clear();
                cells.insert((i64::MIN, i64::MIN), (0..boxes.len()).collect());
                break;
            };
            for c in mine.iter() {
                cells.entry(c).or_default().push(k);
            }
        }
        let every = cells.get(&(i64::MIN, i64::MIN)).cloned();
        for x in &line.structures {
            let p = x.position;
            let near = every
                .as_ref()
                .or_else(|| cells.get(&(cell(p[0]), cell(p[1]))));
            if near.is_some_and(|ks| {
                ks.iter().any(|&k| {
                    let b = boxes[k];
                    p[0] >= b[0] - reach
                        && p[0] <= b[2] + reach
                        && p[1] >= b[1] - reach
                        && p[1] <= b[3] + reach
                })
            }) {
                structures.insert(x.id.clone());
            }
        }
    }
    // Structures.
    let mut structures_moved: Vec<String> = Vec::new();
    for id in structures {
        let key = (Kind::Structure, id.clone());
        if count(members, &mut touched, key, &mut |o| {
            object_routes(Kind::Structure, &id, o, route_of, &mut no_systems)
        }) {
            structures_moved.push(id);
        }
    }
    // Sections: those changed and those through a structure whose routes
    // moved.
    let mut sections: BTreeSet<String> = changed_of(Kind::Section).collect();
    for s in &structures_moved {
        sections.extend(index.referrers_of(Of::Structure, s, Of::Section).cloned());
    }
    let mut sections_moved = false;
    for id in sections {
        let key = (Kind::Section, id.clone());
        sections_moved |= count(members, &mut touched, key, &mut |o| {
            object_routes(Kind::Section, &id, o, route_of, &mut no_systems)
        });
    }
    let routes_moved = !structures_moved.is_empty() || sections_moved;
    let wires_all = routes_moved || has(Kind::Section) || has(Kind::Jumper);
    // Jumpers and spacers.
    for kind in [Kind::Jumper, Kind::Spacer] {
        let ids: BTreeSet<String> = if wires_all {
            of_kind_in(objects, kind)
                .cloned()
                .chain(changed_of(kind))
                .collect()
        } else {
            changed_of(kind).collect()
        };
        for id in ids {
            count(members, &mut touched, (kind, id.clone()), &mut |o| {
                object_routes(kind, &id, o, route_of, &mut no_systems)
            });
        }
    }
    // Systems and circuits.
    let systems_all = routes_moved || has(Kind::Section);
    let mut made: Option<std::rc::Rc<BySystem>> = None;
    let mut systems = || {
        made.get_or_insert_with(|| {
            std::rc::Rc::new(by_system(line, &|id| {
                members
                    .get(&(Kind::Section, id.to_owned()))
                    .cloned()
                    .unwrap_or_default()
            }))
        })
        .clone()
    };
    let mut later: Vec<(Key, BTreeSet<String>)> = Vec::new();
    let mut gone: Vec<Key> = Vec::new();
    for kind in [Kind::System, Kind::Circuit] {
        let ids: BTreeSet<String> = if systems_all {
            of_kind_in(objects, kind)
                .cloned()
                .chain(changed_of(kind))
                .collect()
        } else {
            changed_of(kind).collect()
        };
        for id in ids {
            let key = (kind, id.clone());
            match objects.get(&key) {
                Some(o) => later.push((key, object_routes(kind, &id, o, route_of, &mut systems))),
                None => gone.push(key),
            }
        }
    }
    drop(systems);
    for key in gone {
        members.remove(&key);
        touched.insert(key);
    }
    for (key, r) in later {
        members.insert(key.clone(), r);
        touched.insert(key);
    }
    // Structure groups, circuit starts, annotations and the rest.
    for kind in [
        Kind::StructureGroup,
        Kind::CircuitStart,
        Kind::Annotation,
        Kind::Meta,
        Kind::Report,
        Kind::PointCloud,
        Kind::Surface,
    ] {
        let all = match kind {
            Kind::StructureGroup | Kind::CircuitStart => !structures_moved.is_empty(),
            Kind::Annotation => routes_moved,
            _ => false,
        };
        let ids: BTreeSet<String> = if all {
            of_kind_in(objects, kind)
                .cloned()
                .chain(changed_of(kind))
                .collect()
        } else {
            changed_of(kind).collect()
        };
        for id in ids {
            count(members, &mut touched, (kind, id.clone()), &mut |o| {
                object_routes(kind, &id, o, route_of, &mut no_systems)
            });
        }
    }
    Some(touched)
}

/// What one object is in the route tries: its JSON as hashed, place,
/// value hash and routes (`""` for the model's own history).
type Held = (crate::Json, i64, H, BTreeSet<String>);

/// Which objects' routes were counted again: all, or these.
pub(crate) enum Touched {
    All,
    These(BTreeSet<Key>),
}

/// Counts the routes after a change: given the objects changed since the
/// last count (added, changed or gone), their values before (those that
/// were there), the routes as last counted (empty before the first count)
/// and whether nothing was counted yet.
pub(crate) type Count<'a> = &'a mut dyn FnMut(
    &BTreeSet<Key>,
    &HashMap<Key, crate::Json>,
    &mut Members,
    bool,
) -> Result<Touched, SessionError>;

/// The route tries of one project line's state, kept so that the next
/// change costs what changed (as [`TreeIndex`] for the whole line's tree).
#[derive(Debug, Default)]
pub(crate) struct RouteTrees {
    objects: HashMap<Key, Held>,
    /// The routes as last counted.
    members: Members,
    libraries: BTreeMap<(String, String), H>,
    tries: BTreeMap<String, TreeIndex>,
    /// The whole revision whose route heads `heads` are.
    heads: Option<(String, Heads)>,
    /// Nodes of the route trees written or read (the next change's parent
    /// nodes found here, not read again), and each tree's top node.
    nodes: trees::Nodes,
    tops: HashMap<String, Option<H>>,
}

/// The nodes kept between changes, at most (then forgotten).
const NODES_KEPT: usize = 200_000;

impl RouteTrees {
    /// Brings the tries to `objects` (library files skipped) and the
    /// library files `libraries`: what changed since the last state is
    /// found (`known`: an object's value hash when known from its JSON;
    /// none: hashed here), `count` brings the routes up to date, and only
    /// the objects changed or counted again are put again.
    pub(crate) fn advance(
        &mut self,
        objects: &BTreeMap<Key, Object>,
        known: Known<'_>,
        count: Count<'_>,
        libraries: &BTreeMap<(String, String), H>,
    ) -> Result<(), SessionError> {
        let first = self.objects.is_empty() && self.members.is_empty();
        let mut changed: BTreeSet<Key> = BTreeSet::new();
        let mut hashes: HashMap<Key, H> = HashMap::new();
        let mut present = 0usize;
        let mut added = 0usize;
        for (key, o) in objects {
            if key.0 == Kind::Library {
                continue;
            }
            present += 1;
            match self.objects.get_mut(key) {
                Some(held) if crate::Json::ptr_eq(&held.0, &o.value) => {
                    if held.1 != o.ord {
                        changed.insert(key.clone());
                        hashes.insert(key.clone(), held.2);
                    }
                }
                held => {
                    let h = known(key, &o.value).unwrap_or_else(|| sha(&o.value.text()));
                    match held {
                        Some(held) if held.2 == h && held.1 == o.ord => {
                            held.0 = o.value.clone();
                        }
                        held => {
                            if held.is_none() {
                                added += 1;
                            }
                            changed.insert(key.clone());
                            hashes.insert(key.clone(), h);
                        }
                    }
                }
            }
        }
        if self.objects.len() + added > present {
            for key in self.objects.keys() {
                if !objects.contains_key(key) {
                    changed.insert(key.clone());
                }
            }
        }
        let before: HashMap<Key, crate::Json> = changed
            .iter()
            .filter_map(|k| Some((k.clone(), self.objects.get(k)?.0.clone())))
            .collect();
        let touched = count(&changed, &before, &mut self.members, first)?;
        let model: BTreeSet<String> = [MODEL.to_owned()].into();
        let mut put = |key: &Key| {
            let Some(o) = objects.get(key).filter(|_| key.0 != Kind::Library) else {
                self.members.remove(key);
                if let Some((_, _, _, was)) = self.objects.remove(key) {
                    for r in &was {
                        if let Some(t) = self.tries.get_mut(r) {
                            t.remove_entry(key);
                        }
                    }
                }
                return;
            };
            let mut on = self.members.get(key).cloned().unwrap_or_default();
            if on.is_empty() {
                on.clone_from(&model);
            }
            let held = self.objects.get(key);
            let h = match (hashes.get(key), held) {
                (Some(h), _) => *h,
                (None, Some((_, _, h, _))) => *h,
                (None, None) => sha(&o.value.text()),
            };
            if let Some((_, ord, hh, r)) = held
                && *ord == o.ord
                && *hh == h
                && *r == on
            {
                return;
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
                .insert(key.clone(), (o.value.clone(), o.ord, h, on));
        };
        match touched {
            Touched::All => {
                for key in objects.keys() {
                    put(key);
                }
                for key in &changed {
                    if !objects.contains_key(key) {
                        put(key);
                    }
                }
            }
            Touched::These(these) => {
                for key in changed.iter().chain(these.iter()) {
                    put(key);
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
        Ok(())
    }
}

/// A route revision's id: of its route, tree, parents, author and
/// message, and of what its change makes (`made`, [`made_hash`]) — so
/// that two changes from one base making the same route revision under
/// one message by one user, but differing on another route, make two
/// (2026-12-12: they made one before, and the second change missed the
/// route). Store-independent as before: a project file and a network's
/// model make the same ids. Two changes making the same on every route
/// from bases whose routes are the same (a merge changing nothing
/// between) still make the same: a commit making a route revision stored
/// already is refused ([`Session::write_change`]).
pub(crate) fn route_revision_id(
    route: &str,
    tree: &str,
    parents: &[String],
    author: &str,
    message: &str,
    made: &str,
) -> String {
    hash(&canonical(&serde_json::json!({
        "route": route,
        "tree": tree,
        "parents": parents,
        "author": author,
        "message": message,
        "made": made,
    })))
}

/// One route revision of a change as [`made_hash`] reads it: its route,
/// tree and parents.
pub(crate) type Made<'a> = (&'a str, &'a str, &'a [String]);

/// What a change makes, hashed: per route, its route revision's tree and
/// parents (SHA-256 of the canonical JSON `{route: {"tree", "parents"}}`).
pub(crate) fn made_hash<'a>(made: impl IntoIterator<Item = Made<'a>>) -> String {
    let map: serde_json::Map<String, Value> = made
        .into_iter()
        .map(|(route, tree, parents)| {
            (
                route.to_owned(),
                serde_json::json!({ "tree": tree, "parents": parents }),
            )
        })
        .collect();
    hash(&canonical(&Value::Object(map)))
}

/// A route revision's id by the rule of before 2026-12-12 (without what
/// its change makes): the ids made then keep it, and are checked by it.
fn route_revision_id_before(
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
pub(crate) fn change_id(revision: &str, kind: &str, routes: &BTreeMap<String, String>) -> String {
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
    /// Per route, a second parent of its route revision when the whole
    /// line's revision has none: a branch over routes merged by group
    /// ([`crate::route_branches`]).
    pub(crate) routes_from: Option<&'a BTreeMap<String, String>>,
    /// Made now (a commit, merge or revert): a route revision of its
    /// stored already is refused. Derived (a revision of before): kept as
    /// stored, as before 2026-12-12.
    pub(crate) made_now: bool,
}

/// Per route, its tree, from the heads.
pub(crate) fn tree_heads(heads: &Heads) -> BTreeMap<String, String> {
    heads
        .iter()
        .map(|(r, (_, tree))| (r.clone(), tree.clone()))
        .collect()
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
        if trees.nodes.len() > NODES_KEPT {
            trees.nodes.clear();
            trees.tops.clear();
        }
        let mut stored = Stored::with_cache(&read, std::mem::take(&mut trees.nodes));
        // Per route changed: its tree and parents.
        let mut made: Vec<(String, String, Vec<String>)> = Vec::new();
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
            if second.is_none()
                && let Some(other) = whole.routes_from.and_then(|f| f.get(&route))
                && head.is_none_or(|(id, _)| id != other)
            {
                parents.push(other.clone());
            }
            // The nodes new to this route's tree (the objects' blobs are
            // the whole revision's).
            if let Some(t) = trees.tries.get_mut(&route) {
                let parent_top = match head {
                    Some((_, ph)) => match trees.tops.get(ph) {
                        Some(top) => *top,
                        None => match TreeBlob::parse(&self.read_blob(ph)?)? {
                            TreeBlob::Split { objects, .. } => objects,
                            TreeBlob::Flat { .. } => None,
                        },
                    },
                    None => None,
                };
                let mut nodes = Vec::new();
                t.new_nodes(&mut stored, Prefix::ROOT, parent_top.as_ref(), &mut nodes)?;
                for (h, text) in &nodes {
                    stored.remember(*h, text)?;
                }
                trees.tops.insert(tree.clone(), t.top());
                blobs.extend(nodes.into_iter().map(|(h, text)| (hex(&h), text)));
            }
            blobs.push((tree.clone(), root_text));
            made.push((route, tree, parents));
        }
        trees.nodes = stored.into_cache();
        // The ids, of what the change makes on every route.
        let made_by = made_hash(
            made.iter()
                .map(|(r, t, p)| (r.as_str(), t.as_str(), p.as_slice())),
        );
        let mut rows = Vec::with_capacity(made.len());
        for (route, tree, parents) in made {
            let id = route_revision_id(
                &route,
                &tree,
                &parents,
                whole.author,
                whole.message,
                &made_by,
            );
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
        let new = tx.put_change(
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
        // A route revision is one change's (else the second change would
        // miss it): two changes making the same on every route from bases
        // whose routes are the same make the same ids — refused when made
        // now (the unit of work undone); derived, kept as stored.
        if whole.made_now && new < rows.len() {
            return Err(refused(
                "the same change was committed from a revision with the same routes already \
                 (another line): commit it with another message",
            ));
        }
        trees.heads = Some((whole.id.to_owned(), after.clone()));
        Ok(after)
    }

    /// Counts the routes of the line worked on's objects again after the
    /// objects `changed` changed (the place index used when the session
    /// has one): only what they can move, else (`first`, a route or
    /// alignment changed) all.
    fn count_now(
        &self,
        changed: &BTreeSet<Key>,
        before: &HashMap<Key, crate::Json>,
        members: &mut Members,
        first: bool,
    ) -> Touched {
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
        let touched = if first {
            None
        } else {
            update_members(
                members,
                &self.line,
                index,
                &route_of,
                &self.objects,
                changed,
                before,
            )
        };
        let touched = match touched {
            Some(t) => Touched::These(t),
            None => {
                *members = membership(&self.line, &route_of, &self.objects);
                Touched::All
            }
        };
        // (Every count kept equal to a whole one: checked in the tests.)
        #[cfg(debug_assertions)]
        {
            let again = match &self.places {
                Some(p) => RouteOf::new(&self.line, index, p),
                None => RouteOf::fresh(&self.line, index),
            };
            let whole = membership(&self.line, &again, &self.objects);
            debug_assert!(
                *members == whole,
                "the routes counted again differ from a whole count"
            );
        }
        touched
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
        let mut all = self.routes_lock();
        let trees = all.entry(self.current.clone()).or_default();
        self.advance_route_trees(trees)?;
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

    /// The route tries of the line worked on made now (R1's question 20,
    /// taken as recommended 2026-12-11): its objects' routes counted,
    /// every route's trie and top node made and the route heads at the
    /// line's revision read, so that the first commit after a model
    /// opens costs what changed instead of every route's trie. A
    /// network's server calls it when it opens a model, beside
    /// [`Session::index_trees`]. Returns the routes indexed (none: the
    /// store keeps no route histories, or the trees are flat).
    pub fn index_route_trees(&self) -> Result<usize, SessionError> {
        if !self.conn.route_histories() || !self.split {
            return Ok(0);
        }
        let head = self.branch_revision(&self.current)?;
        let mut all = self.routes_lock();
        let trees = all.entry(self.current.clone()).or_default();
        self.advance_route_trees(trees)?;
        for t in trees.tries.values_mut() {
            let (root, _) = t.root();
            let top = t.top();
            t.drop_texts();
            trees.tops.insert(hex(&root), top);
        }
        if let Some(rev) = head
            && trees.heads.as_ref().is_none_or(|(at, _)| *at != rev)
            && self.conn.change_of(&rev)?.is_some()
        {
            let heads = self.heads_at(&*self.conn, &rev, &HashMap::new())?;
            trees.heads = Some((rev, heads));
        }
        Ok(trees.tries.len())
    }

    /// Brings `trees` (the route tries of the line worked on) to its
    /// objects: the routes counted again where a change can move them.
    fn advance_route_trees(&self, trees: &mut RouteTrees) -> Result<(), SessionError> {
        let mut libraries = BTreeMap::new();
        let line_trees = self.trees_lock();
        let index = line_trees.get(&self.current);
        // The library files' hashes: the line's tree index's, else hashed.
        for (_, o) in self
            .objects
            .range((Kind::Library, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Library)
        {
            let known = index.and_then(|i| i.library_hash_of(&o.value));
            if let Some((kind, name, text)) = crate::library_entry_of(&o.value) {
                libraries.insert((kind, name), known.unwrap_or_else(|| sha(&text)));
            }
        }
        let known = |key: &(Kind, String), v: &crate::Json| index.and_then(|i| i.hash_of(key, v));
        trees.advance(
            &self.objects,
            &known,
            &mut |changed, before, members, first| {
                Ok(self.count_now(changed, before, members, first))
            },
            &libraries,
        )?;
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
        let mut values: HashMap<H, crate::Json> = HashMap::new();
        let mut trees = RouteTrees::default();
        // The line of the last state counted, with its index (none: made
        // again at the next state).
        let mut kept: Option<(Line, LineIndex)> = None;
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
                    Some(v) => v.clone(),
                    None => {
                        let v = crate::Json::of_blob(read(&hex(&h))?)
                            .map_err(|e| SessionError::Store(format!("an object: {e}")))?;
                        values.insert(h, v.clone());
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
            let known_hash = |key: &(Kind, String), _: &crate::Json| hashes.get(key).copied();
            trees.advance(
                &objects,
                &known_hash,
                &mut |changed, before, members, first| {
                    Ok(count_derived(
                        &mut kept, &objects, changed, before, members, first,
                    ))
                },
                tree.libraries(),
            )?;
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
                    routes_from: None,
                    made_now: false,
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

    /// Each route's main with who made it, when and why — read at once,
    /// not route by route (the network's Routes page).
    pub fn route_last_changes(&self) -> Result<BTreeMap<String, RouteRevision>, SessionError> {
        self.conn
            .route_mains_with_changes()?
            .into_iter()
            .map(|(r, c)| {
                let r = route_revision_with(r, &c)?;
                Ok((r.route.clone(), r))
            })
            .collect()
    }

    /// A page of the route revisions of route `route`, newest first: `skip`
    /// left out, at most `limit`; and how many there are.
    pub fn route_history_page(
        &self,
        route: &str,
        skip: usize,
        limit: usize,
    ) -> Result<(Vec<RouteRevision>, usize), SessionError> {
        let (rows, total) = self.conn.route_revisions_page(route, skip, limit)?;
        Ok((
            rows.into_iter()
                .map(|(r, c)| route_revision_with(r, &c))
                .collect::<Result<_, _>>()?,
            total,
        ))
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
    /// several routes the same on each. Every route revision's id is its
    /// content's (by the rule of today, else by that of before
    /// 2026-12-12), and every change holds the route revisions it made.
    pub fn check_route_histories(&self) -> Result<RouteCheck, SessionError> {
        let mut check = RouteCheck::default();
        if !self.conn.route_histories() {
            return Ok(check);
        }
        let mut known: HashMap<String, Heads> = HashMap::new();
        let mut revisions = self.conn.revisions()?;
        revisions.reverse();
        // Each route revision's id its content's: by the rule of today
        // (what its change makes in it), else — made before 2026-12-12 —
        // by the rule of then.
        let change_rows = self.conn.changes()?;
        let changes: HashMap<&str, &ChangeRow> =
            change_rows.iter().map(|c| (c.id.as_str(), c)).collect();
        let route_revisions = self.conn.route_revisions(None)?;
        check.route_revisions = route_revisions.len();
        let mut parents_of: HashMap<&str, Vec<String>> = HashMap::new();
        let mut made: HashMap<&str, Vec<Made<'_>>> = HashMap::new();
        for rr in &route_revisions {
            let parents: Vec<String> = serde_json::from_str(&rr.parents)
                .map_err(|e| SessionError::Store(e.to_string()))?;
            parents_of.insert(rr.id.as_str(), parents);
        }
        for rr in &route_revisions {
            made.entry(rr.change.as_str()).or_default().push((
                rr.route.as_str(),
                rr.tree.as_str(),
                parents_of[rr.id.as_str()].as_slice(),
            ));
        }
        let made: HashMap<&str, String> = made
            .into_iter()
            .map(|(change, mut list)| {
                list.sort_by_key(|(route, ..)| *route);
                (change, made_hash(list))
            })
            .collect();
        for rr in &route_revisions {
            let Some(c) = changes.get(rr.change.as_str()) else {
                check.problems.push(format!(
                    "route revision {}: its change {} is missing",
                    crate::versions::short(&rr.id),
                    crate::versions::short(&rr.change)
                ));
                continue;
            };
            let parents = &parents_of[rr.id.as_str()];
            if route_revision_id(
                &rr.route,
                &rr.tree,
                parents,
                &c.author,
                &c.message,
                &made[rr.change.as_str()],
            ) != rr.id
                && route_revision_id_before(&rr.route, &rr.tree, parents, &c.author, &c.message)
                    != rr.id
            {
                check.problems.push(format!(
                    "route revision {}: its id is not that of its content",
                    crate::versions::short(&rr.id)
                ));
            }
        }
        // Each change holding every route revision it made (its id names
        // them all): a change missing one had it taken for another's
        // (route revision ids shared by two changes, before 2026-12-12).
        let mut by_change: HashMap<&str, BTreeMap<String, String>> = HashMap::new();
        for rr in &route_revisions {
            by_change
                .entry(rr.change.as_str())
                .or_default()
                .insert(rr.route.clone(), rr.id.clone());
        }
        for c in &change_rows {
            let routes = by_change.remove(c.id.as_str()).unwrap_or_default();
            if change_id(&c.revision, &c.kind, &routes) != c.id {
                check.problems.push(format!(
                    "{}: its change misses route revisions (one taken for another \
                     change's: two changes made the same route revision before 2026-12-12)",
                    crate::versions::short(&c.revision)
                ));
            }
        }
        let (kept, bad) = self.check_releases(revisions.iter().map(|r| r.id.as_str()))?;
        check.releases_kept = kept;
        check.problems.extend(bad);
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

/// Counts the routes of a derived state (`objects`) after the objects
/// `changed` changed (`before`: their values as they were): the line of
/// the last state (`kept`) brought along when its objects changed in place
/// (no route or alignment, none added or gone), else
/// made again. A state whose line cannot be made: its objects on no
/// route; a line in the form before alignments: made again each time.
fn count_derived(
    kept: &mut Option<(Line, LineIndex)>,
    objects: &BTreeMap<Key, Object>,
    changed: &BTreeSet<Key>,
    before: &HashMap<Key, crate::Json>,
    members: &mut Members,
    first: bool,
) -> Touched {
    if !first && let Some((line, index)) = kept.as_mut() {
        let mut in_place = true;
        for (kind, id) in changed {
            let Some(of) = crate::in_place::of_kind(*kind) else {
                continue;
            };
            let item = match objects.get(&(*kind, id.clone())) {
                Some(o)
                    if index.position(of, id).is_some()
                        && !matches!(kind, Kind::Route | Kind::Alignment) =>
                {
                    crate::in_place::parse(of, &o.value).ok()
                }
                _ => None,
            };
            match item {
                Some(item) => {
                    index.replace(line, item);
                }
                None => {
                    in_place = false;
                    break;
                }
            }
        }
        if in_place {
            let route_of = RouteOf::fresh(line, index);
            if let Some(t) =
                update_members(members, line, index, &route_of, objects, changed, before)
            {
                return Touched::These(t);
            }
            *members = membership(line, &route_of, objects);
            return Touched::All;
        }
    }
    *kept = None;
    *members = match crate::line_of(objects) {
        Ok(line) if !objects.is_empty() => {
            let index = LineIndex::of(&line);
            let counted = membership(&line, &RouteOf::fresh(&line, &index), objects);
            let legacy = objects
                .iter()
                .filter(|((k, _), _)| matches!(k, Kind::Route | Kind::Alignment))
                .any(|((k, _), o)| match k {
                    Kind::Route => o
                        .value
                        .parse::<ohl_line::Route>()
                        .map_or(true, |r| r.is_legacy()),
                    _ => o.value.get("legacy").is_some_and(|v| !v.is_null()),
                });
            if !legacy {
                *kept = Some((line, index));
            }
            counted
        }
        _ => HashMap::new(),
    };
    Touched::All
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
    route_revision_with(r, c)
}

fn route_revision_with(r: RouteRevisionRow, c: &ChangeRow) -> Result<RouteRevision, SessionError> {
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
