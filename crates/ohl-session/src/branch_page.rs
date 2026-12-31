// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What this branch changes** (roadmap O17, *Versions per route*, R3;
//! ADR-0013): one page per branch over routes ([`crate::route_branches`]),
//! worked out from the branch's own rows and kept current with each
//! command.
//!
//! - **What it changed** is exactly its objects that differ from its
//!   bases: its committed head's route trees against the bases (the cost
//!   of what differs, [`Session::route_branch_work`]) and, while some of
//!   its work is not committed, its working state against its head. The
//!   values before are read from the base route trees by hash; no state is
//!   compared whole. An object whose place in its list alone moved (its
//!   value the same) is no change, as for the route coverage (decided
//!   2026-12-13).
//! - **Kept current**: each command applied on the branch marks the
//!   objects it changed (a cost of those objects); the page reads them
//!   again when next asked (their routes, their values at the bases). The
//!   page is made whole again only when the branch's record changed (made,
//!   widened, brought in, merged by group, read live) or its log moved
//!   without this session (another session's command).
//! - **The overlap index** (R2's question 24): per object, the open
//!   branches that changed it; per id, the branches whose changed objects
//!   name it; the structures added, by 1 m cell. Kept per command as the
//!   page is; equal to the overlaps worked out when asked
//!   ([`Session::route_branch_overlaps`], tested).
//! - **The engineering impact and the checks** are worked out on demand
//!   ([`Session::branch_impact`], [`Session::branch_checks`]), kept by the
//!   branch's log position and marked stale by the next command.
//! - **Rights**: the page is filtered by one function (an object shown or
//!   not); a hidden object is counted ("3 objects you have no access to"),
//!   never named.
//!
//! As HTML ([`BranchPage::to_html`]) and JSON (`serde`), in the desktop
//! application's Routes page and from the command line (`ohl project
//! branch-summary`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::revision_releases::HeldAt;
use crate::route_branches::{
    BranchState, NEAR_M, Overlap, Overlaps, Place, RouteBranch, place, position, same_place,
};
use crate::route_histories::MODEL;
use crate::trees::{H, Side as TreeSide, sha};
use crate::versions::{MAIN, State};
use crate::{Kind, Session, SessionError};

type Key = (Kind, String);

/// A structure added: branch, id, x, y.
type Added = (String, String, f64, f64);

/// An object at the bases (if there) and the routes it lies on there.
type AtBases = (Option<(i64, H)>, BTreeSet<String>);

/// The route trees' nodes a page keeps at most (then read again).
const NODES_KEPT: usize = 200_000;

/// One object the branch changed: its value hash at the bases and now,
/// and the routes it lies on (at the bases or now).
#[derive(Debug, Clone, PartialEq)]
struct KeyState {
    base: Option<(i64, H)>,
    now: Option<(i64, H)>,
    routes: BTreeSet<String>,
}

impl KeyState {
    /// Whether the object differs from the bases: added, deleted or of
    /// another value — not only moved in its list (decided 2026-12-13:
    /// order-only changes are not counted).
    fn changed(&self) -> bool {
        !crate::trees::same_value(self.base, self.now)
    }

    /// The routes an object the branch added lies on (none: not added).
    fn added_on(&self) -> Option<Vec<String>> {
        (how(self) == How::Added).then(|| {
            let on = self.routes.iter().filter(|r| r.as_str() != MODEL);
            on.cloned().collect()
        })
    }
}

/// What the page is made from, kept per branch between commands.
#[derive(Debug, Default)]
pub(crate) struct Core {
    /// The record, log position and head it was made at.
    stamp: Option<(String, i64, Option<String>)>,
    /// Per route, the objects that differ on it between the bases and the
    /// committed head (joining or leaving it included): the routes changed
    /// and the merge groups, as the route histories count them.
    route_keys: BTreeMap<String, BTreeSet<Key>>,
    /// The base route trees (by route).
    bases: BTreeMap<String, String>,
    /// The objects that differ from the bases.
    keys: BTreeMap<Key, KeyState>,
    /// Library files that differ: text hash at the bases, now.
    libraries: BTreeMap<(String, String), (Option<H>, Option<H>)>,
    /// Objects changed by commands since, to read again.
    dirty: BTreeSet<Key>,
    /// Library files changed by commands since.
    libraries_dirty: bool,
    /// The base route trees' tops and nodes read (kept between reads).
    tops: HashMap<String, Option<Option<H>>>,
    nodes: crate::trees::Nodes,
    /// The page as last made (every object shown) and the overlap
    /// index's generation it was made at.
    page: Option<((u64, Option<String>), BranchPage)>,
}

/// Whether each object of overlap `x` is `shown`.
fn overlap_shown(x: &Overlap, shown: &dyn Fn(Kind, &str) -> bool) -> bool {
    match x {
        Overlap::Same(k) => shown(k.0, &k.1),
        Overlap::Uses { deleted, by } => shown(deleted.0, &deleted.1) && shown(by.0, &by.1),
        Overlap::Near { ours, theirs, .. } => {
            shown(Kind::Structure, ours) && shown(Kind::Structure, theirs)
        }
    }
}

/// Whether an object of a branch is told of: the branch, the object, and the
/// routes it lies on there if the branch added it.
pub type ShownOnBranch<'a> = dyn Fn(&str, Kind, &str, Option<&[String]>) -> bool + 'a;

/// What a branch changes, in numbers ([`Session::branches_counted`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BranchCount {
    /// Objects changed.
    pub objects: usize,
    /// Routes changed that it does not cover.
    pub reached: BTreeSet<String>,
    /// The open branches changing the same objects.
    pub overlaps: Vec<String>,
}

/// The pages kept by a session, and the overlap index.
#[derive(Debug, Default)]
pub(crate) struct Pages {
    cores: HashMap<String, Core>,
    index: Option<OverlapIndex>,
    /// The trees of the route revisions branches are based on.
    pub(crate) base_trees: HashMap<String, String>,
    /// The tops of those trees (as [`Core::tops`]).
    tops: HashMap<String, Option<Option<H>>>,
}

/// The overlap index (R2's question 24).
#[derive(Debug, Default)]
struct OverlapIndex {
    /// Per branch: what it holds in the index.
    of: BTreeMap<String, Indexed>,
    /// Per object: the branches that changed it.
    by_key: HashMap<Key, BTreeSet<String>>,
    /// Per id: per branch, its added or changed objects naming it.
    names: HashMap<String, BTreeMap<String, BTreeSet<Key>>>,
    /// Per 1 m cell: the structures added (branch, id, x, y).
    cells: HashMap<(i64, i64), Vec<Added>>,
    /// Changed with each update (a page kept is read again when it
    /// moved).
    generation: u64,
}

/// One branch's part of the index.
#[derive(Debug, Default, Clone)]
struct Indexed {
    /// Its changed objects and how (added, changed, deleted).
    keys: BTreeMap<Key, How>,
    /// Per object added or changed: the ids it names.
    named: BTreeMap<Key, BTreeSet<String>>,
    /// Structures added: id and position.
    added: BTreeMap<String, (f64, f64)>,
    /// Per object added: its place (two branches' objects added under one
    /// id compared by it, [`crate::route_branches::same_place`]).
    places: BTreeMap<Key, Place>,
}

/// How an object changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// New on the branch.
    Added,
    /// Changed.
    Changed,
    /// Deleted.
    Deleted,
    /// A new structure standing within 1 m of a deleted one (a rule of
    /// the page: by place alone, 2026-12-12), and the one it replaces.
    Replaced,
}

impl How {
    /// In words.
    pub fn as_str(self) -> &'static str {
        match self {
            How::Added => "added",
            How::Changed => "changed",
            How::Deleted => "deleted",
            How::Replaced => "replaced",
        }
    }
}

fn how(s: &KeyState) -> How {
    match (s.base, s.now) {
        (None, _) => How::Added,
        (_, None) => How::Deleted,
        _ => How::Changed,
    }
}

/// An object on the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObjectRow {
    /// Its kind.
    pub kind: String,
    /// Its id.
    pub id: String,
    /// How it changed.
    pub how: How,
    /// The routes it lies on (before or after; `""`: the model's own).
    pub routes: Vec<String>,
}

/// The counts of one kind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KindCount {
    /// The kind.
    pub kind: String,
    /// Added.
    pub added: usize,
    /// Changed.
    pub changed: usize,
    /// Deleted.
    pub deleted: usize,
    /// Replaced (structures).
    pub replaced: usize,
}

/// A structure replaced by a new one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Replacement {
    /// The structure deleted.
    pub old: String,
    /// The new one.
    pub new: String,
    /// Their distance, m.
    pub distance: f64,
    /// The sections that named the old one and name the new one (none
    /// when they were made again with it).
    pub sections: Vec<String>,
}

impl Replacement {
    /// In words: "Structure A replaced by B (0.00 m away; sections S1, S2)".
    pub fn words(&self) -> String {
        let sections = if self.sections.is_empty() {
            String::new()
        } else {
            format!("; sections {}", self.sections.join(", "))
        };
        format!(
            "Structure {} replaced by {} ({:.2} m away{sections})",
            self.old, self.new, self.distance
        )
    }
}

/// A library file the branch changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryRow {
    /// Library kind.
    pub kind: String,
    /// File name.
    pub name: String,
    /// added (new to the network: a library request), changed, removed,
    /// or renamed (the same content as a removed file).
    pub how: String,
    /// For a renamed file: the name it had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
}

/// A shared tower changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedRow {
    /// The structure.
    pub structure: String,
    /// The routes it lies on.
    pub routes: Vec<String>,
    /// Those the branch does not cover (reached through it).
    pub reached: Vec<String>,
    /// Whether a review is needed: it reaches a route not covered (the
    /// route's approval, R4).
    pub review: bool,
}

/// A circuit changed, or a circuit whose sections changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CircuitRow {
    /// The circuit's name.
    pub circuit: String,
    /// Its routes.
    pub routes: Vec<String>,
    /// Its sections changed.
    pub sections: Vec<String>,
}

/// How a route not covered is read by the branch (R2's question 21).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteRead {
    /// The route.
    pub route: String,
    /// `live` (as its main is now), `behind` (its main moved on: read live
    /// when the branch is next worked on), `changed` (the branch changed
    /// it: at its base until brought in), `merged` (merged already).
    pub read: String,
}

/// The overlaps with one other open branch, as listed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlapRow {
    /// The other branch.
    pub branch: String,
    /// What overlaps, in words.
    pub objects: Vec<String>,
}

/// The page of one branch.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BranchPage {
    /// The branch.
    pub branch: String,
    /// Who made it.
    pub by: String,
    /// What the work is.
    pub description: String,
    /// Where it stands.
    pub state: String,
    /// The branch it is a stage of.
    pub parent: Option<String>,
    /// The revision its bases are taken at.
    pub from: String,
    /// Its head (none: nothing committed).
    pub head: Option<String>,
    /// Whether some of its work is not committed (counted here).
    pub uncommitted: bool,
    /// Routes covered.
    pub covered: Vec<String>,
    /// Routes reached (changed, not covered).
    pub reached: Vec<String>,
    /// Routes merged already.
    pub merged: Vec<String>,
    /// Alignments touched.
    pub alignments: Vec<String>,
    /// Its merge groups.
    pub groups: Vec<Vec<String>>,
    /// How each route not covered is read.
    pub reads: Vec<RouteRead>,
    /// The counts by kind.
    pub counts: Vec<KindCount>,
    /// Every object changed (shown ones).
    pub objects: Vec<ObjectRow>,
    /// Structures replaced.
    pub replaced: Vec<Replacement>,
    /// Sections whose wire changes (changed, or through a structure
    /// changed).
    pub sections: Vec<String>,
    /// Structures whose loads change (on those sections, changed, or in a
    /// changed structure group).
    pub structures: Vec<String>,
    /// Library files changed.
    pub libraries: Vec<LibraryRow>,
    /// Wire types and structure types named by changed objects.
    pub entries_used: Vec<String>,
    /// Shared towers changed.
    pub shared: Vec<SharedRow>,
    /// Circuits changed.
    pub circuits: Vec<CircuitRow>,
    /// Overlaps with other open branches.
    pub overlaps: Vec<OverlapRow>,
    /// Objects not shown (no access): counted, never named.
    pub hidden: usize,
    /// Routes not covered and read live, counted in place of listed in
    /// `reads` ([`BranchPage::shorten`]: a page a server sends).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub live_more: usize,
    /// Objects changed left out of `objects` (counted in `counts`;
    /// [`BranchPage::shorten`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub objects_more: usize,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// A part of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Routes covered, reached, merged; merge groups; how others are read.
    Routes,
    /// Objects changed (with the table of [`BranchPage::counts`]).
    Objects,
    /// Sections whose wire and structures whose loads change.
    Wires,
    /// Library files.
    Library,
    /// Shared towers and circuits.
    Shared,
    /// Overlaps with other open branches.
    Overlaps,
}

impl Part {
    /// Its title.
    pub fn title(self) -> &'static str {
        match self {
            Part::Routes => "Routes",
            Part::Objects => "Objects",
            Part::Wires => "Wires and loads",
            Part::Library => "Library",
            Part::Shared => "Shared towers and circuits",
            Part::Overlaps => "Overlaps with other open branches",
        }
    }
}

/// A line of a part, in words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageLine {
    /// The words.
    pub text: String,
    /// More on it (empty: nothing).
    pub tip: String,
    /// Said beside (nothing there), not a finding.
    pub weak: bool,
}

/// Routes read live listed one by one at most (more: counted).
const LIVE_LISTED: usize = 12;

/// Overlapping objects named per branch.
const OVERLAPS_NAMED: usize = 8;

/// Ids named in a line's tip.
const TIP_IDS: usize = 40;

/// The routes an object of `line` lies on, as the route histories count
/// them.
fn routes_now(
    s: &Session,
    name: &str,
    keys: &BTreeSet<Key>,
) -> Result<BTreeMap<Key, BTreeSet<String>>, SessionError> {
    // (Of none: a line at rest stays so.)
    if keys.is_empty() {
        return Ok(BTreeMap::new());
    }
    let objects = s.line_objects_named(name)?;
    let (line, index, places) = s.line_parts(name)?;
    let made;
    let index = match index {
        Some(i) => i,
        None => {
            made = ohl_line::index::LineIndex::of(line);
            &made
        }
    };
    let route_of = match places {
        Some(p) => crate::shared::RouteOf::new(line, index, p),
        None => crate::shared::RouteOf::fresh(line, index),
    };
    let mut out = BTreeMap::new();
    let mut systems = None;
    for k in keys {
        if let Some(o) = objects.get(k) {
            let r = crate::route_histories::routes_of_object(line, k, o, &route_of, &mut systems);
            out.insert(k.clone(), r);
        }
    }
    Ok(out)
}

/// The value hash of an object as the trees keep it.
fn value_hash(s: &Session, name: &str, key: &Key, o: &crate::Object) -> H {
    s.trees_lock()
        .get(name)
        .and_then(|t| t.hash_of(key, &o.value))
        .unwrap_or_else(|| sha(&o.value.text()))
}

/// Every text in JSON `v` (the ids it may name).
fn texts(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::String(s) => {
            out.insert(s.clone());
        }
        Value::Array(a) => a.iter().for_each(|x| texts(x, out)),
        Value::Object(m) => m.values().for_each(|x| texts(x, out)),
        _ => {}
    }
}

fn cell(x: f64, y: f64) -> (i64, i64) {
    #[allow(clippy::cast_possible_truncation)]
    ((x / NEAR_M).floor() as i64, (y / NEAR_M).floor() as i64)
}

impl OverlapIndex {
    /// Takes object `k` of branch `name` out of the index.
    fn remove_key(&mut self, name: &str, k: &Key) {
        let Some(part) = self.of.get_mut(name) else {
            return;
        };
        part.keys.remove(k);
        part.places.remove(k);
        if let Some(b) = self.by_key.get_mut(k) {
            b.remove(name);
            if b.is_empty() {
                self.by_key.remove(k);
            }
        }
        for id in part.named.remove(k).unwrap_or_default() {
            if let Some(m) = self.names.get_mut(&id) {
                if let Some(set) = m.get_mut(name) {
                    set.remove(k);
                    if set.is_empty() {
                        m.remove(name);
                    }
                }
                if m.is_empty() {
                    self.names.remove(&id);
                }
            }
        }
        if k.0 == Kind::Structure
            && let Some((x, y)) = part.added.remove(&k.1)
            && let Some(v) = self.cells.get_mut(&cell(x, y))
        {
            v.retain(|(b, i, _, _)| !(b == name && *i == k.1));
            if v.is_empty() {
                self.cells.remove(&cell(x, y));
            }
        }
    }

    /// Puts object `k` of branch `name` in the index as `part` holds it.
    fn add_key(&mut self, name: &str, k: &Key, part: &Indexed) {
        let Some(h) = part.keys.get(k) else {
            return;
        };
        let mine = self.of.entry(name.to_owned()).or_default();
        mine.keys.insert(k.clone(), *h);
        if let Some(p) = part.places.get(k) {
            mine.places.insert(k.clone(), p.clone());
        }
        self.by_key
            .entry(k.clone())
            .or_default()
            .insert(name.to_owned());
        if let Some(ids) = part.named.get(k) {
            mine.named.insert(k.clone(), ids.clone());
            for id in ids {
                self.names
                    .entry(id.clone())
                    .or_default()
                    .entry(name.to_owned())
                    .or_default()
                    .insert(k.clone());
            }
        }
        if k.0 == Kind::Structure
            && let Some((x, y)) = part.added.get(&k.1)
        {
            mine.added.insert(k.1.clone(), (*x, *y));
            self.cells.entry(cell(*x, *y)).or_default().push((
                name.to_owned(),
                k.1.clone(),
                *x,
                *y,
            ));
        }
    }

    /// Puts branch `name`'s part `new` in place of its part before.
    fn set(&mut self, name: &str, new: &Indexed) {
        let old: Vec<Key> = self
            .of
            .get(name)
            .map(|p| p.keys.keys().cloned().collect())
            .unwrap_or_default();
        for k in &old {
            self.remove_key(name, k);
        }
        self.of.remove(name);
        for k in new.keys.keys() {
            self.add_key(name, k, new);
        }
        self.generation += 1;
    }

    /// Objects `keys` of branch `name` brought to `new` (their part).
    fn update(&mut self, name: &str, keys: &BTreeSet<Key>, new: &Indexed) {
        for k in keys {
            self.remove_key(name, k);
            self.add_key(name, k, new);
        }
        if self.of.get(name).is_some_and(|p| p.keys.is_empty()) {
            self.of.remove(name);
        }
        self.generation += 1;
    }

    /// Branch `name`'s overlaps with the others in the index (`open`: the
    /// branches open or kept as a stage).
    fn overlaps(&self, name: &str, open: &BTreeSet<String>) -> Vec<Overlaps> {
        let Some(mine) = self.of.get(name) else {
            return Vec::new();
        };
        let mut out: BTreeMap<String, Vec<Overlap>> = BTreeMap::new();
        for (k, h) in &mine.keys {
            for other in self.by_key.get(k).into_iter().flatten() {
                if other == name || !open.contains(other) {
                    continue;
                }
                // Added by both under one id: the same object only at one
                // place.
                if *h == How::Added
                    && let Some(theirs) = self.of.get(other)
                    && theirs.keys.get(k) == Some(&How::Added)
                    && !same_place(mine.places.get(k), theirs.places.get(k))
                {
                    continue;
                }
                out.entry(other.clone())
                    .or_default()
                    .push(Overlap::Same(k.clone()));
            }
        }
        // One deleted what the other's changed objects name.
        for (k, h) in &mine.keys {
            if *h != How::Deleted {
                continue;
            }
            for (other, by) in self.names.get(&k.1).into_iter().flatten() {
                if other == name || !open.contains(other) {
                    continue;
                }
                for b in by.iter().filter(|b| *b != k) {
                    out.entry(other.clone()).or_default().push(Overlap::Uses {
                        deleted: k.clone(),
                        by: b.clone(),
                    });
                }
            }
        }
        for (other, theirs) in &self.of {
            if other == name || !open.contains(other) {
                continue;
            }
            for (k, h) in &theirs.keys {
                if *h != How::Deleted {
                    continue;
                }
                for b in mine
                    .named
                    .iter()
                    .filter(|(b, ids)| *b != k && ids.contains(&k.1))
                {
                    out.entry(other.clone()).or_default().push(Overlap::Uses {
                        deleted: k.clone(),
                        by: b.0.clone(),
                    });
                }
            }
        }
        // Structures added within 1 m of each other.
        for (id, (x, y)) in &mine.added {
            let (cx, cy) = cell(*x, *y);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for (other, oid, ox, oy) in
                        self.cells.get(&(cx + dx, cy + dy)).into_iter().flatten()
                    {
                        if other == name || !open.contains(other) || oid == id {
                            continue;
                        }
                        let d = (x - ox).hypot(y - oy);
                        if d < NEAR_M {
                            out.entry(other.clone()).or_default().push(Overlap::Near {
                                ours: id.clone(),
                                theirs: oid.clone(),
                                distance: d,
                            });
                        }
                    }
                }
            }
        }
        out.into_iter()
            .map(|(branch, overlaps)| Overlaps { branch, overlaps })
            .collect()
    }
}

impl Session {
    /// Line `name`'s line, reference index and place index (when made).
    pub(crate) fn line_parts(
        &self,
        name: &str,
    ) -> Result<
        (
            &ohl_line::Line,
            Option<&ohl_line::index::LineIndex>,
            Option<&crate::places::PlaceIndex>,
        ),
        SessionError,
    > {
        if name == self.current {
            return Ok((&self.line, self.index.as_deref(), self.places.as_ref()));
        }
        let o = self.other(name)?;
        Ok((&o.line, o.index.as_deref(), o.places.as_ref()))
    }

    pub(crate) fn pages_lock(&self) -> std::sync::MutexGuard<'_, Pages> {
        self.pages
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A command applied on the line worked on: the objects it changed
    /// marked on that line's page, if one is kept (R3: a cost of those
    /// objects).
    pub(crate) fn note_applied(&self, applied: &crate::Applied) {
        let mut pages = self.pages_lock();
        let Some(core) = pages.cores.get_mut(&self.current) else {
            return;
        };
        let Some((record, seq, head)) = core.stamp.take() else {
            return;
        };
        // Only the next entry of the line kept up with; else made again.
        if applied.seq <= seq {
            return;
        }
        for k in &applied.objects {
            if k.0 == Kind::Library {
                core.libraries_dirty = true;
            }
            core.dirty.insert(k.clone());
        }
        core.stamp = Some((record, applied.seq, head));
    }

    /// The page's core of branch `name`: made whole, or brought up to
    /// date from the objects marked since (`Some(n)`: n objects read
    /// again).
    fn core_up_to_date(&self, name: &str, b: &RouteBranch) -> Result<Option<usize>, SessionError> {
        let seq = self.conn.last_seq_of_line(name)?;
        let head = self.branch_revision(name)?;
        self.core_at(name, b, seq, head)
    }

    /// The last operation and the head of each of `names`, each read once
    /// for all of them.
    #[allow(clippy::type_complexity)]
    fn branch_places(
        &self,
        names: &BTreeSet<String>,
    ) -> Result<Vec<(String, i64, Option<String>)>, SessionError> {
        let names: Vec<String> = names.iter().cloned().collect();
        let seqs = self.conn.last_seqs_of_lines(&names)?;
        let mut heads: HashMap<String, Option<String>> = self
            .refs()?
            .into_iter()
            .filter(|r| r.kind == crate::versions::RefKind::Branch)
            .map(|r| (r.name, r.revision))
            .collect();
        names
            .into_iter()
            .zip(seqs)
            .map(|(n, seq)| match heads.remove(&n) {
                Some(h) => Ok((n, seq, h)),
                None => Err(crate::refused(format!("no branch \"{n}\""))),
            })
            .collect()
    }

    /// The open branches of `all` (stages too).
    fn open_of(all: &BTreeMap<String, RouteBranch>) -> BTreeSet<String> {
        all.iter()
            .filter(|(_, b)| matches!(b.state, BranchState::Open | BranchState::Stage))
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// Reads what each open branch changes, for the branches' list and
    /// their pages: the branches not read yet or changed since, one after
    /// the other, until `within` has passed (always one at least); then
    /// the overlap index. Returns how many are left for the next time.
    pub fn read_branches(&self, within: std::time::Duration) -> Result<usize, SessionError> {
        let started = std::time::Instant::now();
        let all = self.route_branches()?;
        let open = Self::open_of(&all);
        let (mut left, mut done) = (0, 0);
        for (n, seq, head) in self.branch_places(&open)? {
            if self.core_is_kept(&n, &all[&n], seq, head.as_ref()) {
                continue;
            }
            if done > 0 && started.elapsed() >= within {
                left += 1;
                continue;
            }
            // The tree index made to see the branch's work not recorded is
            // not kept: tens of megabytes for each branch of a country,
            // made again from the main line's when the branch is worked on.
            let had = self.trees_lock().contains_key(&n);
            self.core_at(&n, &all[&n], seq, head)?;
            if !had {
                self.forget_tree(&n);
            }
            done += 1;
        }
        if left == 0 && self.pages_lock().index.is_none() {
            self.make_index(&open)?;
        }
        Ok(left)
    }

    /// The branches read ([`Session::read_branches`]) and kept.
    #[doc(hidden)]
    pub fn branches_read(&self) -> usize {
        self.pages_lock().cores.len()
    }

    /// The overlap index made from the pages' cores of the branches
    /// `open`, all read already.
    fn make_index(&self, open: &BTreeSet<String>) -> Result<(), SessionError> {
        let mut ix = OverlapIndex::default();
        for n in open {
            let pages = self.pages_lock();
            let Some(core) = pages.cores.get(n) else {
                continue;
            };
            let all: BTreeSet<Key> = core.keys.keys().cloned().collect();
            let part = self.indexed_part(n, core, &all)?;
            drop(pages);
            ix.set(n, &part);
        }
        self.pages_lock().index = Some(ix);
        Ok(())
    }

    /// The objects branch `name` added, with the routes they lie on there
    /// (main has no place for them: whom they are shown to is decided by
    /// these).
    pub fn branch_added(
        &self,
        name: &str,
    ) -> Result<BTreeMap<(Kind, String), Vec<String>>, SessionError> {
        let b = self.route_branch(name)?;
        self.core_up_to_date(name, &b)?;
        let pages = self.pages_lock();
        let core = pages.cores.get(name).expect("made");
        Ok(core
            .keys
            .iter()
            .filter_map(|(k, s)| Some((k.clone(), s.added_on()?)))
            .collect())
    }

    /// What each open branch changes, counted from what is read of it
    /// ([`Session::read_branches`]; a branch not read yet is left out):
    /// the objects `shown` says, as its page counts them (last: the routes
    /// of an object the branch added, as [`Session::branch_added`]).
    pub fn branches_counted(
        &self,
        shown: &ShownOnBranch,
    ) -> Result<BTreeMap<String, BranchCount>, SessionError> {
        let all = self.route_branches()?;
        let open = Self::open_of(&all);
        let pages = self.pages_lock();
        let mut out = BTreeMap::new();
        for n in &open {
            let Some(core) = pages.cores.get(n) else {
                continue;
            };
            let covered = &all[n].covered;
            let shown = |k: Kind, id: &str| {
                let added = core
                    .keys
                    .get(&(k, id.to_owned()))
                    .and_then(KeyState::added_on);
                shown(n, k, id, added.as_deref())
            };
            let mut c = BranchCount {
                objects: core.keys.keys().filter(|k| shown(k.0, &k.1)).count(),
                ..BranchCount::default()
            };
            c.reached = core
                .route_keys
                .keys()
                .chain(core.keys.values().flat_map(|s| s.routes.iter()))
                .filter(|r| r.as_str() != MODEL && !covered.contains(*r))
                .cloned()
                .collect();
            if let Some(ix) = &pages.index {
                c.overlaps = ix
                    .overlaps(n, &open)
                    .into_iter()
                    .filter(|o| o.overlaps.iter().any(|x| overlap_shown(x, &shown)))
                    .map(|o| o.branch)
                    .collect();
            }
            out.insert(n.clone(), c);
        }
        Ok(out)
    }

    /// Whether the core of branch `name` is kept as of `seq` and `head`,
    /// nothing of it to read again.
    fn core_is_kept(&self, name: &str, b: &RouteBranch, seq: i64, head: Option<&String>) -> bool {
        self.pages_lock().cores.get(name).is_some_and(|c| {
            c.dirty.is_empty()
                && !c.libraries_dirty
                && c.stamp.as_ref().is_some_and(|(r, s, h)| {
                    *s == seq
                        && h.as_ref() == head
                        && *r == serde_json::to_string(b).expect("serialises")
                })
        })
    }

    /// [`Session::core_up_to_date`], the line's last operation and head
    /// read already.
    fn core_at(
        &self,
        name: &str,
        b: &RouteBranch,
        seq: i64,
        head: Option<String>,
    ) -> Result<Option<usize>, SessionError> {
        let record = serde_json::to_string(b).expect("serialises");
        let mut pages = self.pages_lock();
        let kept = pages
            .cores
            .get(name)
            .and_then(|c| c.stamp.as_ref())
            .is_some_and(|(r, s, h)| *r == record && *s == seq && *h == head);
        if !kept {
            drop(pages);
            let mut core = self.make_core(name, b)?;
            core.stamp = Some((record, seq, head));
            let all: BTreeSet<Key> = core.keys.keys().cloned().collect();
            let indexed = self.indexed_part(name, &core, &all)?;
            let mut pages = self.pages_lock();
            pages.cores.insert(name.to_owned(), core);
            if let Some(ix) = &mut pages.index {
                ix.set(name, &indexed);
            }
            return Ok(None);
        }
        let core = pages.cores.get_mut(name).expect("kept");
        if core.dirty.is_empty() && !core.libraries_dirty {
            return Ok(Some(0));
        }
        let dirty = std::mem::take(&mut core.dirty);
        let libraries_dirty = std::mem::replace(&mut core.libraries_dirty, false);
        let mut core = std::mem::take(core);
        drop(pages);
        let n = dirty.len();
        core.page = None;
        let out = self.read_again(name, b, &mut core, &dirty, libraries_dirty);
        let indexed = self.indexed_part(name, &core, &dirty);
        let mut pages = self.pages_lock();
        match (out, indexed) {
            (Ok(()), Ok(indexed)) => {
                if let Some(ix) = &mut pages.index {
                    ix.update(name, &dirty, &indexed);
                }
                pages.cores.insert(name.to_owned(), core);
                Ok(Some(n))
            }
            (Err(e), _) | (_, Err(e)) => {
                pages.cores.remove(name);
                Err(e)
            }
        }
    }

    /// The page's core made whole: the committed head's route trees
    /// against the bases, the working state against the head.
    fn make_core(&self, name: &str, b: &RouteBranch) -> Result<Core, SessionError> {
        let timed = std::env::var_os("OHL_PAGE_TIMES").is_some();
        let t0 = std::time::Instant::now();
        let mut core = Core {
            bases: self.base_trees(b)?,
            ..Core::default()
        };
        let head = self.branch_revision(name)?;
        let mut joined: Vec<(String, Key, bool)> = Vec::new();
        if let Some(head) = &head {
            let heads = crate::route_histories::tree_heads(&self.heads_at(
                &*self.conn,
                head,
                &Default::default(),
            )?);
            let mut routes: BTreeSet<String> =
                core.bases.keys().chain(heads.keys()).cloned().collect();
            routes.retain(|r| !b.merged.contains(r));
            for (route, d) in self.route_diffs(&routes, &core.bases, &heads)? {
                for (key, (was, now)) in d.objects {
                    // An object joining or leaving the route: kept apart
                    // (the route changes, the object may not).
                    if was.is_some() != now.is_some() {
                        joined.push((route.clone(), key.clone(), was.is_some()));
                    }
                    let e = core.keys.entry(key).or_insert(KeyState {
                        base: None,
                        now: None,
                        routes: BTreeSet::new(),
                    });
                    e.base = e.base.or(was);
                    e.now = e.now.or(now);
                    e.routes.insert(route.clone());
                }
                for (key, (was, now)) in d.libraries {
                    core.libraries.insert(key, (was, now));
                }
            }
            // An object joining or leaving a route: its values at the
            // bases and at the head read on every route (it may stay on
            // another, unchanged).
            let moved: BTreeSet<Key> = joined.iter().map(|(_, k, _)| k.clone()).collect();
            if !moved.is_empty() {
                let (mut tops, mut nodes) = (HashMap::new(), HashMap::new());
                let mut at = |trees: &BTreeMap<String, String>| -> Result<BTreeMap<Key, (i64, H)>, SessionError> {
                    let mut out = BTreeMap::new();
                    for (r, t) in trees {
                        if !b.merged.contains(r) {
                            out.extend(self.stored_entries_kept(t, &moved, &mut tops, &mut nodes)?);
                        }
                    }
                    Ok(out)
                };
                let (was, now) = (at(&core.bases)?, at(&heads)?);
                for k in &moved {
                    if let Some(e) = core.keys.get_mut(k) {
                        e.base = was.get(k).copied();
                        e.now = now.get(k).copied();
                    }
                }
            }
        }
        if timed {
            eprintln!("page core: committed part {:.1?}", t0.elapsed());
        }
        // The work not committed: the working state against the head (or
        // the revision it starts from).
        if self.has_uncommitted(name)? {
            let rev = head.clone().unwrap_or_else(|| b.from.clone());
            let tree = self.revision(&rev)?.tree;
            let d = if self.at_rest(name) {
                self.differs_at_rest(&tree, name)?
            } else {
                self.differs(TreeSide::Stored(&tree), TreeSide::Line(name))?
            };
            let mut fresh = BTreeSet::new();
            for (key, (was, now)) in d.objects {
                match core.keys.get_mut(&key) {
                    Some(e) => e.now = now,
                    None => {
                        core.keys.insert(
                            key.clone(),
                            KeyState {
                                base: was,
                                now,
                                routes: BTreeSet::new(),
                            },
                        );
                    }
                }
                fresh.insert(key);
            }
            for (key, (was, now)) in d.libraries {
                let e = core.libraries.entry(key).or_insert((was, now));
                e.1 = now;
            }
            self.place(name, b, &mut core, &fresh, false)?;
        }
        core.keys.retain(|_, s| s.changed());
        core.libraries.retain(|_, (x, y)| x != y);
        // Joining or leaving a route counted where the working state still
        // differs from the base on that route (not where the route was
        // read live since the head).
        let asked: BTreeSet<Key> = joined.iter().map(|(_, k, _)| k.clone()).collect();
        let now = routes_now(self, name, &asked)?;
        for (route, key, was) in joined {
            let is = now
                .get(&key)
                .is_some_and(|r| r.contains(&route) || (r.is_empty() && route == MODEL));
            if is != was {
                core.route_keys.entry(route).or_default().insert(key);
            }
        }
        // The base route trees' tops read once: a command's objects are
        // then looked up in them reading only the nodes on their paths.
        // (Most branches have the same ones: read once for all.)
        for tree in core.bases.values() {
            if !core.tops.contains_key(tree) {
                let kept = self.pages_lock().tops.get(tree).copied();
                let top = match kept {
                    Some(t) => t,
                    None => {
                        let t = match self.stored_tree(tree)? {
                            crate::trees::TreeBlob::Split { objects, .. } => Some(objects),
                            crate::trees::TreeBlob::Flat { .. } => None,
                        };
                        self.pages_lock().tops.insert(tree.clone(), t);
                        t
                    }
                };
                core.tops.insert(tree.clone(), top);
            }
        }
        if timed {
            eprintln!("page core: made in {:.1?}", t0.elapsed());
        }
        Ok(core)
    }

    /// The objects `keys` read again: their values now, their values at
    /// the bases when `lookup` (or not known yet), and their routes.
    fn place(
        &self,
        name: &str,
        b: &RouteBranch,
        core: &mut Core,
        keys: &BTreeSet<Key>,
        lookup: bool,
    ) -> Result<(), SessionError> {
        let objects = self.objects_among(name, keys)?;
        let present: BTreeSet<Key> = objects.keys().cloned().collect();
        let now_routes = routes_now(self, name, &present)?;
        // At the bases: looked up in each base route tree.
        let mut base: BTreeMap<Key, AtBases> = BTreeMap::new();
        let (mut tops, mut nodes) = (
            std::mem::take(&mut core.tops),
            std::mem::take(&mut core.nodes),
        );
        if nodes.len() > NODES_KEPT {
            nodes.clear();
        }
        for (route, tree) in &core.bases {
            if b.merged.contains(route) {
                continue;
            }
            for (k, e) in self.stored_entries_kept(tree, keys, &mut tops, &mut nodes)? {
                let e = base.entry(k).or_insert((Some(e), BTreeSet::new()));
                e.1.insert(route.clone());
            }
        }
        core.tops = tops;
        core.nodes = nodes;
        for k in keys {
            let now = objects
                .get(k)
                .map(|o| (o.ord, value_hash(self, name, k, o)));
            let (was, mut routes) = base.remove(k).unwrap_or((None, BTreeSet::new()));
            if let Some(r) = now_routes.get(k) {
                if r.is_empty() {
                    routes.insert(MODEL.to_owned());
                } else {
                    routes.extend(r.iter().cloned());
                }
            }
            let e = core.keys.entry(k.clone()).or_insert(KeyState {
                base: was,
                now,
                routes: BTreeSet::new(),
            });
            if lookup {
                e.base = was;
            }
            e.now = now;
            e.routes = routes;
        }
        // An object only on routes merged already is no change left here.
        for k in keys {
            if let Some(e) = core.keys.get(k)
                && !e.routes.is_empty()
                && e.routes.iter().all(|r| b.merged.contains(r))
            {
                core.keys.remove(k);
            }
        }
        Ok(())
    }

    /// The objects `dirty` (changed by commands since) read again.
    fn read_again(
        &self,
        name: &str,
        b: &RouteBranch,
        core: &mut Core,
        dirty: &BTreeSet<Key>,
        libraries_dirty: bool,
    ) -> Result<(), SessionError> {
        let objects: BTreeSet<Key> = dirty
            .iter()
            .filter(|k| k.0 != Kind::Library)
            .cloned()
            .collect();
        // Known ones keep their value at the bases; the others are looked
        // up (their value before the command was the bases').
        let unknown: BTreeSet<Key> = objects
            .iter()
            .filter(|k| !core.keys.contains_key(*k))
            .cloned()
            .collect();
        let known: BTreeSet<Key> = objects.difference(&unknown).cloned().collect();
        let mut kept: BTreeMap<Key, Option<(i64, H)>> = BTreeMap::new();
        for k in &known {
            kept.insert(k.clone(), core.keys[k].base);
        }
        self.place(name, b, core, &objects, true)?;
        for (k, was) in kept {
            if let Some(e) = core.keys.get_mut(&k) {
                e.base = was;
            }
        }
        if libraries_dirty {
            let tree = core.bases.get(MODEL).cloned();
            let at_base: BTreeMap<(String, String), H> = match tree {
                Some(t) => self.stored_tree(&t)?.libraries().clone(),
                None => BTreeMap::new(),
            };
            let objects = self.line_objects_named(name)?;
            let mut now: BTreeMap<(String, String), H> = BTreeMap::new();
            for ((k, _), o) in objects.range((Kind::Library, String::new())..) {
                if *k != Kind::Library {
                    break;
                }
                if let Some((kind, file, text)) = crate::library_entry_of(&o.value) {
                    now.insert((kind, file), sha(&text));
                }
            }
            core.libraries.clear();
            for key in at_base.keys().chain(now.keys()) {
                let (x, y) = (at_base.get(key).copied(), now.get(key).copied());
                if x != y {
                    core.libraries.insert(key.clone(), (x, y));
                }
            }
        }
        core.keys.retain(|_, s| s.changed());
        Ok(())
    }

    /// Branch `name`'s part of the overlap index.
    fn indexed_part(
        &self,
        name: &str,
        core: &Core,
        keys: &BTreeSet<Key>,
    ) -> Result<Indexed, SessionError> {
        let changed: BTreeSet<Key> = (keys.iter())
            .filter(|k| core.keys.contains_key(*k))
            .cloned()
            .collect();
        let objects = self.objects_among(name, &changed)?;
        let mut out = Indexed::default();
        for (k, s) in keys.iter().filter_map(|k| Some((k, core.keys.get(k)?))) {
            let h = how(s);
            out.keys.insert(k.clone(), h);
            if h == How::Deleted {
                continue;
            }
            if let Some(o) = objects.get(k) {
                let mut t = BTreeSet::new();
                texts(&o.value.value(), &mut t);
                out.named.insert(k.clone(), t);
                if h == How::Added
                    && k.0 == Kind::Structure
                    && let Some(p) = position(&o.value.value())
                {
                    out.added.insert(k.1.clone(), p);
                }
                if h == How::Added
                    && let Some(p) = place(&o.value.value())
                {
                    out.places.insert(k.clone(), p);
                }
            }
        }
        Ok(out)
    }

    /// The routes branch `name` changed (its objects that differ from its
    /// bases lie on them; `""`: the model's own history), as its page
    /// counts them.
    pub(crate) fn changed_routes_of(
        &self,
        name: &str,
        b: &RouteBranch,
    ) -> Result<BTreeSet<String>, SessionError> {
        self.core_up_to_date(name, b)?;
        let pages = self.pages_lock();
        let core = pages.cores.get(name).expect("made");
        let mut out: BTreeSet<String> = core
            .keys
            .values()
            .flat_map(|s| s.routes.iter().cloned())
            .collect();
        out.extend(core.route_keys.keys().cloned());
        if !core.libraries.is_empty() {
            out.insert(MODEL.to_owned());
        }
        Ok(out)
    }

    /// The objects on branch `name`'s page and how they changed (tests).
    #[cfg(test)]
    pub(crate) fn page_keys(&self, name: &str) -> BTreeMap<Key, How> {
        let b = self.route_branch(name).unwrap();
        self.core_up_to_date(name, &b).unwrap();
        self.pages_lock().cores[name]
            .keys
            .iter()
            .map(|(k, s)| (k.clone(), how(s)))
            .collect()
    }

    /// Branch `name`'s page forgotten: made whole when next asked (the
    /// benchmark).
    pub fn forget_branch_page(&self, name: &str) {
        let mut pages = self.pages_lock();
        pages.cores.remove(name);
        if let Some(ix) = &mut pages.index {
            ix.set(name, &Indexed::default());
        }
    }

    /// The pages kept forgotten: made whole when next asked (the tests
    /// and the benchmark).
    pub fn forget_branch_pages(&self) {
        *self.pages_lock() = Pages::default();
    }

    /// Whether branch `name`'s page is kept between commands (for the
    /// tests and the benchmark: `Some(n)`, brought up to date reading n
    /// objects again; `None`, made whole).
    pub fn branch_page_refresh(&self, name: &str) -> Result<Option<usize>, SessionError> {
        let b = self.route_branch(name)?;
        self.core_up_to_date(name, &b)
    }

    /// The overlaps of branch `name` with the other open branches, from
    /// the overlap index (kept per command; the index made first when
    /// needed from every open branch's page).
    pub fn indexed_overlaps(&self, name: &str) -> Result<Vec<Overlaps>, SessionError> {
        let all = self.route_branches()?;
        let open = Self::open_of(&all);
        for (n, seq, head) in self.branch_places(&open)? {
            self.core_at(&n, &all[&n], seq, head)?;
        }
        if self.pages_lock().index.is_none() {
            self.make_index(&open)?;
        }
        if !open.contains(name) {
            return Ok(Vec::new());
        }
        let pages = self.pages_lock();
        Ok(pages
            .index
            .as_ref()
            .map(|ix| ix.overlaps(name, &open))
            .unwrap_or_default())
    }

    /// The page of branch `name`, every object shown (kept until the
    /// branch or an overlapping one changes).
    pub fn branch_page(&self, name: &str) -> Result<BranchPage, SessionError> {
        // Every open branch brought up to date first (the overlaps).
        self.indexed_overlaps(name)?;
        let main = self.branch_revision(MAIN)?;
        let generation = (
            self.pages_lock().index.as_ref().map_or(0, |i| i.generation),
            main.clone(),
        );
        let b = self.route_branch(name)?;
        self.core_up_to_date(name, &b)?;
        if let Some((g, p)) = self
            .pages_lock()
            .cores
            .get(name)
            .and_then(|c| c.page.as_ref())
            && *g == generation
        {
            return Ok(p.clone());
        }
        let page = self.branch_page_for(name, &|_, _| true)?;
        let generation = (
            self.pages_lock().index.as_ref().map_or(0, |i| i.generation),
            main,
        );
        if let Some(c) = self.pages_lock().cores.get_mut(name) {
            c.page = Some((generation, page.clone()));
        }
        Ok(page)
    }

    /// The page of branch `name` for a user who sees the objects `shown`
    /// says (the others counted, never named).
    pub fn branch_page_for(
        &self,
        name: &str,
        shown: &dyn Fn(Kind, &str) -> bool,
    ) -> Result<BranchPage, SessionError> {
        let b = self.route_branch(name)?;
        self.core_up_to_date(name, &b)?;
        let pages = self.pages_lock();
        let core = pages.cores.get(name).expect("made");
        let keys = core.keys.clone();
        let libraries = core.libraries.clone();
        let bases = core.bases.clone();
        let route_keys = core.route_keys.clone();
        drop(pages);
        let objects = self.line_objects_named(name)?;
        let (line, ..) = self.line_parts(name)?;
        let mut page = BranchPage {
            branch: name.to_owned(),
            by: b.by.clone(),
            description: b.description.clone(),
            state: b.state.as_str().to_owned(),
            parent: b.parent.clone(),
            from: b.from.clone(),
            head: self.branch_revision(name)?,
            uncommitted: self.has_uncommitted(name)?,
            covered: b.covered.iter().cloned().collect(),
            merged: b.merged.iter().cloned().collect(),
            ..BranchPage::default()
        };
        // Routes reached and the merge groups.
        let mut on_routes: BTreeMap<String, Vec<&Key>> = BTreeMap::new();
        for (r, ks) in &route_keys {
            on_routes.entry(r.clone()).or_default().extend(ks.iter());
        }
        for (k, s) in &keys {
            for r in &s.routes {
                on_routes.entry(r.clone()).or_default().push(k);
            }
        }
        if !libraries.is_empty() {
            on_routes.entry(MODEL.to_owned()).or_default();
        }
        page.reached = on_routes
            .keys()
            .filter(|r| !b.covered.contains(*r) && r.as_str() != MODEL)
            .cloned()
            .collect();
        page.groups = groups_of(&on_routes);
        // How the routes not covered are read (R2's question 21).
        let mains = self.route_mains()?;
        for r in &line.routes {
            if b.covered.contains(&r.id) {
                continue;
            }
            let read = if b.merged.contains(&r.id) {
                "merged"
            } else if on_routes.contains_key(&r.id) {
                "changed"
            } else if mains.get(&r.id) == b.bases.get(&r.id) {
                "live"
            } else {
                "behind"
            };
            page.reads.push(RouteRead {
                route: r.id.clone(),
                read: read.to_owned(),
            });
        }
        // The objects, shown or counted.
        let mut counts: BTreeMap<&'static str, KindCount> = BTreeMap::new();
        let mut hows: BTreeMap<&Key, How> = BTreeMap::new();
        for (k, s) in &keys {
            hows.insert(k, how(s));
        }
        // Replacements, by place alone (2026-12-12): a structure added
        // within 1 m of one deleted, each paired once, the nearest pair
        // first; the sections that named the old one and name the new one
        // listed (none when the sections were made again).
        let deleted: Vec<&Key> = hows
            .iter()
            .filter(|(k, h)| k.0 == Kind::Structure && **h == How::Deleted)
            .map(|(k, _)| *k)
            .collect();
        if !deleted.is_empty() {
            let sections: Vec<&Key> = hows
                .iter()
                .filter(|(k, h)| k.0 == Kind::Section && **h != How::Added)
                .map(|(k, _)| *k)
                .collect();
            let wanted: Vec<&Key> = deleted.iter().chain(&sections).copied().collect();
            let before = self.values_at_bases(&bases, &b, &wanted)?;
            let added: Vec<(&Key, (f64, f64))> = hows
                .iter()
                .filter(|(k, h)| k.0 == Kind::Structure && **h == How::Added)
                .filter_map(|(k, _)| Some((*k, position(&objects.get(*k)?.value.value())?)))
                .collect();
            let mut by_cell: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
            for (i, (_, q)) in added.iter().enumerate() {
                by_cell.entry(cell(q.0, q.1)).or_default().push(i);
            }
            // Every pair nearer than 1 m: (distance, deleted, added).
            let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
            for (j, d) in deleted.iter().enumerate() {
                let Some(p) = before.get(*d).and_then(position) else {
                    continue;
                };
                let (cx, cy) = cell(p.0, p.1);
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for &i in by_cell.get(&(cx + dx, cy + dy)).into_iter().flatten() {
                            let q = added[i].1;
                            let dist = (p.0 - q.0).hypot(p.1 - q.1);
                            if dist < NEAR_M {
                                pairs.push((dist, j, i));
                            }
                        }
                    }
                }
            }
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
            let (mut old_taken, mut new_taken) =
                (vec![false; deleted.len()], vec![false; added.len()]);
            for (dist, j, i) in pairs {
                if old_taken[j] || new_taken[i] {
                    continue;
                }
                (old_taken[j], new_taken[i]) = (true, true);
                let (old, new) = (&deleted[j].1, &added[i].0.1);
                let took: Vec<String> = sections
                    .iter()
                    .filter(|k| before.get(**k).is_some_and(|v| section_names(v, old)))
                    .filter(|k| {
                        objects
                            .get(**k)
                            .is_some_and(|o| section_names(&o.value.value(), new))
                    })
                    .map(|k| k.1.clone())
                    .collect();
                page.replaced.push(Replacement {
                    old: old.clone(),
                    new: new.clone(),
                    distance: dist,
                    sections: took,
                });
            }
            page.replaced.sort_by(|a, b| a.old.cmp(&b.old));
        }
        let replaced_new: BTreeSet<&str> = page.replaced.iter().map(|r| r.new.as_str()).collect();
        let replaced_old: BTreeSet<&str> = page.replaced.iter().map(|r| r.old.as_str()).collect();
        for (k, s) in &keys {
            if !shown(k.0, &k.1) {
                page.hidden += 1;
                continue;
            }
            let mut h = hows[k];
            if k.0 == Kind::Structure
                && (replaced_new.contains(k.1.as_str()) || replaced_old.contains(k.1.as_str()))
            {
                h = How::Replaced;
            }
            let c = counts.entry(k.0.as_str()).or_insert_with(|| KindCount {
                kind: k.0.as_str().to_owned(),
                ..KindCount::default()
            });
            match h {
                How::Added => c.added += 1,
                How::Changed => c.changed += 1,
                How::Deleted => c.deleted += 1,
                How::Replaced => c.replaced += 1,
            }
            page.objects.push(ObjectRow {
                kind: k.0.as_str().to_owned(),
                id: k.1.clone(),
                how: h,
                routes: s.routes.iter().cloned().collect(),
            });
        }
        page.counts = counts.into_values().collect();
        page.replaced
            .retain(|r| shown(Kind::Structure, &r.old) && shown(Kind::Structure, &r.new));
        // Alignments touched.
        let mut alignments = BTreeSet::new();
        for k in keys.keys() {
            match k.0 {
                Kind::Alignment => {
                    alignments.insert(k.1.clone());
                }
                Kind::AlignmentPoint => {
                    if let Some(a) = line.alignments.iter().find(|a| a.points.contains(&k.1)) {
                        alignments.insert(a.id.clone());
                    }
                }
                _ => {}
            }
        }
        page.alignments = alignments.into_iter().collect();
        // Sections whose wire changes and structures whose loads change.
        let changed_structures: BTreeSet<&str> = keys
            .keys()
            .filter(|k| k.0 == Kind::Structure)
            .map(|k| k.1.as_str())
            .collect();
        let mut sections: BTreeSet<String> = keys
            .keys()
            .filter(|k| k.0 == Kind::Section)
            .map(|k| k.1.clone())
            .collect();
        for s in &line.sections {
            if s.points
                .iter()
                .any(|p| changed_structures.contains(p.structure.as_str()))
            {
                sections.insert(s.id.clone());
            }
        }
        let mut structures: BTreeSet<String> =
            changed_structures.iter().map(|s| (*s).to_owned()).collect();
        for s in &line.sections {
            if sections.contains(&s.id) {
                structures.extend(s.points.iter().map(|p| p.structure.clone()));
            }
        }
        for k in keys.keys().filter(|k| k.0 == Kind::StructureGroup) {
            if let Some(Value::Array(list)) = objects.get(k).and_then(|o| o.value.get("structures"))
            {
                structures.extend(list.iter().filter_map(Value::as_str).map(str::to_owned));
            }
        }
        page.sections = sections
            .into_iter()
            .filter(|s| shown(Kind::Section, s))
            .collect();
        page.structures = structures
            .into_iter()
            .filter(|s| !s.is_empty() && shown(Kind::Structure, s))
            .collect();
        // Library files: added, changed, removed, renamed (the same text).
        let removed: BTreeMap<H, &(String, String)> = libraries
            .iter()
            .filter_map(|(k, (x, y))| match (x, y) {
                (Some(h), None) => Some((*h, k)),
                _ => None,
            })
            .collect();
        let mut renamed_from = BTreeSet::new();
        for ((kind, file), (x, y)) in &libraries {
            let (how, was) = match (x, y) {
                (None, Some(h)) => match removed.get(h) {
                    Some(old) if old.0 == *kind => {
                        renamed_from.insert((*old).clone());
                        ("renamed", Some(old.1.clone()))
                    }
                    _ => ("added", None),
                },
                (Some(_), None) => continue,
                _ => ("changed", None),
            };
            page.libraries.push(LibraryRow {
                kind: kind.clone(),
                name: file.clone(),
                how: how.to_owned(),
                was,
            });
        }
        for ((kind, file), (x, y)) in &libraries {
            if x.is_some() && y.is_none() && !renamed_from.contains(&(kind.clone(), file.clone())) {
                page.libraries.push(LibraryRow {
                    kind: kind.clone(),
                    name: file.clone(),
                    how: "removed".to_owned(),
                    was: None,
                });
            }
        }
        let mut used = BTreeSet::new();
        for k in keys.keys() {
            let Some(o) = objects.get(k) else { continue };
            match k.0 {
                Kind::Section => {
                    if let Some(c) = o.value.get_str("cable") {
                        used.insert(format!("wire {c}"));
                    }
                }
                Kind::Structure => {
                    if let Some(t) = o.value.get_str("structure_type") {
                        used.insert(format!("structure type {t}"));
                    }
                }
                _ => {}
            }
        }
        page.entries_used = used.into_iter().collect();
        // Shared towers changed: structures on several routes.
        for (k, s) in &keys {
            let real: Vec<String> = s.routes.iter().filter(|r| !r.is_empty()).cloned().collect();
            if k.0 != Kind::Structure || real.len() < 2 || !shown(k.0, &k.1) {
                continue;
            }
            let reached: Vec<String> = real
                .iter()
                .filter(|r| !b.covered.contains(*r))
                .cloned()
                .collect();
            page.shared.push(SharedRow {
                structure: k.1.clone(),
                review: !reached.is_empty(),
                routes: real,
                reached,
            });
        }
        // Circuits: changed, or with sections changed.
        let mut circuits: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
        for k in keys.keys().filter(|k| k.0 == Kind::Circuit) {
            let n = objects
                .get(k)
                .and_then(|o| o.value.get_str("name"))
                .unwrap_or_else(|| k.1.clone());
            circuits.entry(n).or_default();
        }
        for s in &line.sections {
            if s.circuit_name.is_empty() {
                continue;
            }
            let changed = keys.contains_key(&(Kind::Section, s.id.clone()));
            if changed || circuits.contains_key(&s.circuit_name) {
                let e = circuits.entry(s.circuit_name.clone()).or_default();
                if changed {
                    e.1.insert(s.id.clone());
                }
                if let Some(st) = keys.get(&(Kind::Section, s.id.clone())) {
                    e.0.extend(st.routes.iter().filter(|r| !r.is_empty()).cloned());
                }
            }
        }
        page.circuits = circuits
            .into_iter()
            .map(|(circuit, (routes, sections))| CircuitRow {
                circuit,
                routes: routes.into_iter().collect(),
                sections: sections
                    .into_iter()
                    .filter(|s| shown(Kind::Section, s))
                    .collect(),
            })
            .collect();
        // The overlaps, from the index.
        for o in self.indexed_overlaps(name)? {
            let objects: Vec<String> = o
                .overlaps
                .iter()
                .filter(|x| overlap_shown(x, shown))
                .map(overlap_words)
                .collect();
            page.overlaps.push(OverlapRow {
                branch: o.branch,
                objects,
            });
        }
        Ok(page)
    }

    /// The values of objects `keys` at branch `b`'s bases.
    fn values_at_bases(
        &self,
        bases: &BTreeMap<String, String>,
        b: &RouteBranch,
        keys: &[&Key],
    ) -> Result<BTreeMap<Key, Value>, SessionError> {
        let want: BTreeSet<Key> = keys.iter().map(|k| (*k).clone()).collect();
        let mut entries: BTreeMap<Key, (i64, H)> = BTreeMap::new();
        for (route, tree) in bases {
            if b.merged.contains(route) {
                continue;
            }
            let rest: BTreeSet<Key> = want
                .iter()
                .filter(|k| !entries.contains_key(*k))
                .cloned()
                .collect();
            if rest.is_empty() {
                break;
            }
            entries.extend(self.stored_entries(tree, &rest)?);
        }
        Ok(self
            .stored_values(entries.into_iter())?
            .into_iter()
            .map(|(k, (_, v))| (k, v.value()))
            .collect())
    }

    /// The states before and after branch `name`'s work: its working
    /// state with its changed objects (and library files) as at its
    /// bases, and its working state (for the engineering impact).
    pub fn branch_before_after(
        &self,
        name: &str,
    ) -> Result<(State, State, crate::versions::Diff), SessionError> {
        let b = self.route_branch(name)?;
        self.core_up_to_date(name, &b)?;
        let pages = self.pages_lock();
        let core = pages.cores.get(name).expect("made");
        let keys: Vec<Key> = core.keys.keys().cloned().collect();
        let libraries: BTreeMap<(String, String), Option<H>> = core
            .libraries
            .iter()
            .map(|(k, (x, _))| (k.clone(), *x))
            .collect();
        let bases = core.bases.clone();
        drop(pages);
        let after = State::of_objects(self.line_objects_named(name)?);
        let mut before = after.clone();
        let refs: Vec<&Key> = keys.iter().collect();
        let values = self.values_at_bases(&bases, &b, &refs)?;
        let mut entries: BTreeMap<Key, (i64, H)> = BTreeMap::new();
        for (route, tree) in &bases {
            let rest: BTreeSet<Key> = values
                .keys()
                .filter(|k| !entries.contains_key(*k))
                .cloned()
                .collect();
            if rest.is_empty() || b.merged.contains(route) {
                continue;
            }
            entries.extend(self.stored_entries(tree, &rest)?);
        }
        for k in &keys {
            match values.get(k) {
                Some(v) => {
                    let ord = entries.get(k).map_or(0, |e| e.0);
                    before.objects.insert(k.clone(), (ord, crate::Json::of(v)));
                }
                None => {
                    before.objects.remove(k);
                }
            }
        }
        for (k, h) in libraries {
            match h {
                Some(h) => {
                    before
                        .libraries
                        .insert(k, self.read_blob(&crate::trees::hex(&h))?);
                }
                None => {
                    before.libraries.remove(&k);
                }
            }
        }
        let set: BTreeSet<Key> = keys.into_iter().collect();
        let mut d = crate::versions::diff(&before.only(&set), &after.only(&set));
        if before.libraries != after.libraries {
            let mut lb = State::default();
            lb.libraries.clone_from(&before.libraries);
            let mut la = State::default();
            la.libraries.clone_from(&after.libraries);
            d.libraries = crate::versions::diff(&lb, &la).libraries;
        }
        Ok((before, after, d))
    }

    /// The engineering impact of branch `name` (on demand): its sections
    /// touched solved before and after ([`crate::impact`]), its routes with
    /// the library releases they hold.
    pub fn branch_impact(
        &self,
        name: &str,
        opts: &crate::impact::ImpactOptions<'_>,
    ) -> Result<crate::impact::Impact, SessionError> {
        let (before, after, d) = self.branch_before_after(name)?;
        let [was, is] = self.branch_releases(name)?;
        let opts = crate::impact::ImpactOptions {
            route_entries: [&was.entries, &is.entries],
            ..*opts
        };
        Ok(crate::impact::engineering_impact(
            &before, &after, &d, &opts,
        ))
    }

    /// The library releases of their own that the routes held where branch
    /// `name` was made, and hold on it.
    pub fn branch_releases(
        &self,
        name: &str,
    ) -> Result<[crate::revision_releases::Releases; 2], SessionError> {
        let from = self.route_branch(name)?.from;
        Ok([
            self.releases_held(HeldAt::Revision(&from))?,
            self.releases_held(HeldAt::Branch(name))?,
        ])
    }

    /// The performed checks of the main line against those of branch
    /// `name` (on demand).
    pub fn branch_checks(&self, name: &str) -> Result<Vec<CheckRow>, SessionError> {
        let b = self.route_branch(name)?;
        self.core_up_to_date(name, &b)?;
        let keys: BTreeSet<Key> = self
            .pages_lock()
            .cores
            .get(name)
            .map(|c| c.keys.keys().cloned().collect())
            .unwrap_or_default();
        let reports =
            |line: &str| -> Result<BTreeMap<String, crate::reports::CheckReport>, SessionError> {
                Ok(self
                    .line_objects_named(line)?
                    .iter()
                    .filter(|((k, _), _)| *k == Kind::Report)
                    .filter_map(|((_, id), o)| Some((id.clone(), o.value.parse().ok()?)))
                    .collect())
            };
        let on_main = reports(MAIN)?;
        let on_branch = reports(name)?;
        let objects = self.line_objects_named(name)?;
        let ids: BTreeSet<&String> = on_main.keys().chain(on_branch.keys()).collect();
        let mut out = Vec::new();
        for id in ids {
            let m = on_main.get(id);
            let r = on_branch.get(id);
            let main = m.map(|x| outcome(&x.results));
            let branch = r.map(|x| outcome(&x.results));
            let run_here = match (m, r) {
                (Some(a), Some(b)) => a != b,
                (None, Some(_)) => true,
                _ => false,
            };
            // Stale on the branch: an object it changed differs from what
            // the check ran on.
            let stale = r.is_some_and(|x| {
                keys.iter().filter(|k| k.0 != Kind::Report).any(|k| {
                    let tag = format!("{}:{}", k.0.as_str(), k.1);
                    let now = objects.get(k).map(|o| {
                        let text = match k.0 {
                            Kind::Library => crate::library_entry_of(&o.value)
                                .map_or_else(|| o.value.to_string(), |(_, _, t)| t),
                            _ => o.value.to_string(),
                        };
                        crate::versions::hash(&text)
                    });
                    x.state.objects.get(&tag) != now.as_ref()
                })
            });
            let state = if r.is_none() {
                "not on the branch"
            } else if stale {
                "stale"
            } else {
                match branch {
                    Some(Outcome::Failing(_)) if !matches!(main, Some(Outcome::Failing(_))) => {
                        "newly failing"
                    }
                    Some(Outcome::Failing(_)) => "failing",
                    Some(Outcome::Passing) => "passing",
                    _ => "result not read",
                }
            };
            let title = r.or(m).map(|x| x.title.clone()).unwrap_or_default();
            out.push(CheckRow {
                report: id.clone(),
                title,
                main: main.map(|o| o.words()),
                branch: branch.map(|o| o.words()),
                run_on_branch: run_here,
                state: state.to_owned(),
            });
        }
        Ok(out)
    }
}

/// A performed check, main against branch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckRow {
    /// The report's name.
    pub report: String,
    /// The check in words.
    pub title: String,
    /// Its result on the main line.
    pub main: Option<String>,
    /// Its result on the branch.
    pub branch: Option<String>,
    /// Whether it was run again on the branch.
    pub run_on_branch: bool,
    /// stale (an object the branch changed differs from what it ran on),
    /// passing, failing, newly failing, result not read, not on the branch.
    pub state: String,
}

/// A report's result, read from its usual counts.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Outcome {
    Passing,
    Failing(u64),
    NotRead,
}

impl Outcome {
    fn words(self) -> String {
        match self {
            Outcome::Passing => "passing".into(),
            Outcome::Failing(n) => format!("failing ({n})"),
            Outcome::NotRead => "result not read".into(),
        }
    }
}

/// The result of a report: failing when one of the counts of failures the
/// checks keep (`below`, `failing`, `failed`, `violations`, `not_met`) is
/// above zero, passing when one is there and all are zero, else not read
/// (on the safe side: never passing by default).
fn outcome(results: &Value) -> Outcome {
    let mut seen = false;
    let mut failing = 0;
    for f in ["below", "failing", "failed", "violations", "not_met"] {
        if let Some(n) = results.get(f).and_then(Value::as_u64) {
            seen = true;
            failing += n;
        }
    }
    match (seen, failing) {
        (false, _) => Outcome::NotRead,
        (true, 0) => Outcome::Passing,
        (true, n) => Outcome::Failing(n),
    }
}

/// Whether section JSON `v` names structure `id` among its points.
fn section_names(v: &Value, id: &str) -> bool {
    v.get("points").and_then(Value::as_array).is_some_and(|ps| {
        ps.iter()
            .any(|p| p.get("structure").and_then(Value::as_str) == Some(id))
    })
}

/// An overlap in words.
pub fn overlap_words(o: &Overlap) -> String {
    match o {
        Overlap::Same((k, id)) => format!("{} {id} changed by both", k.as_str()),
        Overlap::Uses { deleted, by } => format!(
            "{} {} deleted, named by {} {}",
            deleted.0.as_str(),
            deleted.1,
            by.0.as_str(),
            by.1
        ),
        Overlap::Near {
            ours,
            theirs,
            distance,
        } => format!("structures {ours} and {theirs} added {distance:.2} m apart"),
    }
}

/// The merge groups of the routes changed (`on`: route → its objects):
/// routes sharing an object together; the model's own history (library
/// files, objects of no route) with every route (R2's question 27: kept
/// so, on the safe side).
fn groups_of(on: &BTreeMap<String, Vec<&Key>>) -> Vec<Vec<String>> {
    let routes: Vec<&String> = on.keys().collect();
    let mut group: Vec<usize> = (0..routes.len()).collect();
    fn root(g: &mut [usize], mut i: usize) -> usize {
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    let mut first: BTreeMap<&Key, usize> = BTreeMap::new();
    for (i, r) in routes.iter().enumerate() {
        for k in &on[*r] {
            match first.get(k) {
                Some(&j) => {
                    let (a, b) = (root(&mut group, i), root(&mut group, j));
                    group[a] = b;
                }
                None => {
                    first.insert(k, i);
                }
            }
        }
    }
    if let Some(m) = routes.iter().position(|r| r.as_str() == MODEL) {
        for i in 0..routes.len() {
            let (a, b) = (root(&mut group, i), root(&mut group, m));
            group[a] = b;
        }
    }
    let mut out: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (i, r) in routes.iter().enumerate() {
        let g = root(&mut group, i);
        out.entry(g).or_default().push((*r).clone());
    }
    out.into_values().collect()
}

/// HTML-escaped text.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A route as named on the page.
pub fn route_words(r: &str) -> String {
    if r.is_empty() {
        "the model's own history".to_owned()
    } else {
        format!("route {r}")
    }
}

impl BranchPage {
    /// The page's title: "What branch X changes — open (by ben)".
    pub fn title(&self) -> String {
        let stage = self
            .parent
            .as_ref()
            .map(|p| format!(", a stage of {p}"))
            .unwrap_or_default();
        format!(
            "What branch {} changes — {} (by {}{stage})",
            self.branch, self.state, self.by
        )
    }

    /// The page in words, part by part: what OHL-Design's Routes page and
    /// OHL-Server's Branches page both draw (each with its own buttons).
    /// The counts by kind ([`BranchPage::counts`]) are a table of the
    /// Objects part.
    pub fn parts(&self) -> Vec<(Part, Vec<PageLine>)> {
        let line = |text: String| PageLine {
            text,
            ..PageLine::default()
        };
        let tip = |text: String, tip: &str| PageLine {
            text,
            tip: tip.to_owned(),
            weak: false,
        };
        let weak = |text: &str| PageLine {
            text: text.to_owned(),
            tip: String::new(),
            weak: true,
        };
        let routes = |v: &[String]| -> String {
            if v.is_empty() {
                "none".to_owned()
            } else {
                v.iter()
                    .map(|x| route_words(x))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        let some = |v: &[String]| {
            let mut t = v[..v.len().min(TIP_IDS)].join(", ");
            if v.len() > TIP_IDS {
                t.push_str(&format!(" … {} more", v.len() - TIP_IDS));
            }
            t
        };

        let mut on = vec![
            line(format!("Covers {}", routes(&self.covered))),
            tip(
                format!("Reaches {}", routes(&self.reached)),
                "Routes it changed without covering them: through shared towers",
            ),
        ];
        if !self.merged.is_empty() {
            on.push(line(format!("Merged already: {}", routes(&self.merged))));
        }
        if !self.alignments.is_empty() {
            on.push(line(format!(
                "Alignments touched: {}",
                self.alignments.join(", ")
            )));
        }
        for g in &self.groups {
            on.push(line(format!("Merge group: {}", routes(g))));
        }
        const READ: &str = "A route the branch does not cover is read as its main is now when the \
                            branch is worked on; one it changed stays at its base until brought in";
        let live = self.reads.iter().filter(|x| x.read == "live").count() + self.live_more;
        let listed = live <= LIVE_LISTED;
        for x in &self.reads {
            if listed || x.read != "live" {
                on.push(tip(
                    format!("{}: {}", route_words(&x.route), read_words(&x.read)),
                    READ,
                ));
            }
        }
        let counted = if listed { self.live_more } else { live };
        if counted > 0 {
            on.push(tip(
                format!("{counted} other route(s): {}", read_words("live")),
                READ,
            ));
        }

        let mut objects = Vec::new();
        if self.counts.is_empty() {
            objects.push(weak("Nothing changed yet."));
        }
        if self.hidden > 0 {
            objects.push(line(format!(
                "{} object(s) you have no access to",
                self.hidden
            )));
        }
        objects.extend(self.replaced.iter().map(|x| line(x.words())));

        let wires = vec![tip(
            format!(
                "{} section(s) whose wire changes; {} structure(s) whose loads change",
                self.sections.len(),
                self.structures.len()
            ),
            &format!(
                "Sections: {}\nStructures: {}",
                some(&self.sections),
                some(&self.structures)
            ),
        )];

        let mut library: Vec<PageLine> = self
            .libraries
            .iter()
            .map(|l| {
                line(format!(
                    "{}/{}: {}{}",
                    l.kind,
                    l.name,
                    l.how,
                    l.was
                        .as_ref()
                        .map(|w| format!(" (was {w})"))
                        .unwrap_or_default()
                ))
            })
            .collect();
        if library.is_empty() {
            library.push(weak("No library file changed."));
        }
        if !self.entries_used.is_empty() {
            library.push(line(format!(
                "Used by changed objects: {}",
                self.entries_used.join(", ")
            )));
        }

        let mut shared: Vec<PageLine> = self
            .shared
            .iter()
            .map(|x| {
                line(format!(
                    "Structure {} on {}{}",
                    x.structure,
                    routes(&x.routes),
                    if x.review {
                        format!(": reaches {}, their review needed", routes(&x.reached))
                    } else {
                        String::new()
                    }
                ))
            })
            .collect();
        shared.extend(self.circuits.iter().map(|c| {
            line(format!(
                "Circuit {} on {}: {} section(s) changed",
                c.circuit,
                routes(&c.routes),
                c.sections.len()
            ))
        }));
        if shared.is_empty() {
            shared.push(weak("None changed."));
        }

        let mut overlaps: Vec<PageLine> = self
            .overlaps
            .iter()
            .map(|o| {
                let more = o.objects.len().saturating_sub(OVERLAPS_NAMED);
                let named = &o.objects[..o.objects.len() - more];
                tip(
                    format!(
                        "With {}: {}{}",
                        o.branch,
                        named.join("; "),
                        if more > 0 {
                            format!(" … {more} more")
                        } else {
                            String::new()
                        }
                    ),
                    "Told, never blocking: whoever merges second brings in and settles",
                )
            })
            .collect();
        if overlaps.is_empty() {
            overlaps.push(weak("None."));
        }
        vec![
            (Part::Routes, on),
            (Part::Objects, objects),
            (Part::Wires, wires),
            (Part::Library, library),
            (Part::Shared, shared),
            (Part::Overlaps, overlaps),
        ]
    }

    /// Takes out what a reader who does not see the whole model may not
    /// know: the routes `route` does not show (`""`, the model's own
    /// history, is no name), the alignments `alignment` does not show,
    /// other branches `branch` does not show and overlaps with nothing left
    /// to name, circuits none of whose routes or sections are shown; and,
    /// where objects are hidden, the library files and entries (they may be
    /// only a hidden object's). The objects themselves are filtered as the
    /// page is made ([`Session::branch_page_for`]).
    pub fn keep_shown(
        &mut self,
        route: &dyn Fn(&str) -> bool,
        alignment: &dyn Fn(&str) -> bool,
        branch: &dyn Fn(&str) -> bool,
    ) {
        let route = |r: &String| r.is_empty() || route(r);
        for list in [&mut self.covered, &mut self.reached, &mut self.merged] {
            list.retain(route);
        }
        for g in &mut self.groups {
            g.retain(route);
        }
        self.groups.retain(|g| !g.is_empty());
        self.reads.retain(|r| route(&r.route));
        self.alignments.retain(|a| alignment(a));
        for o in &mut self.objects {
            o.routes.retain(route);
        }
        for s in &mut self.shared {
            s.routes.retain(route);
            s.reached.retain(route);
        }
        for c in &mut self.circuits {
            c.routes.retain(route);
        }
        self.circuits
            .retain(|c| !c.routes.is_empty() || !c.sections.is_empty());
        self.overlaps
            .retain(|o| !o.objects.is_empty() && branch(&o.branch));
        if self.parent.as_ref().is_some_and(|p| !branch(p)) {
            self.parent = None;
        }
        if self.hidden > 0 {
            self.libraries.clear();
            self.entries_used.clear();
        }
    }

    /// The page bounded for a message: at most `objects` objects listed
    /// and `named` overlaps named per branch, the routes read live counted
    /// in place of listed (a country has thousands).
    pub fn shorten(&mut self, objects: usize, named: usize) {
        self.objects_more += self.objects.len().saturating_sub(objects);
        self.objects.truncate(objects);
        for o in &mut self.overlaps {
            o.objects.truncate(named);
        }
        let all = self.reads.len();
        self.reads.retain(|r| r.read != "live");
        self.live_more += all - self.reads.len();
    }

    /// The page as one HTML document (no script, no outside request).
    pub fn to_html(&self, checks: Option<&[CheckRow]>, impact: Option<&str>) -> String {
        let mut h = String::new();
        let list = |v: &[String]| -> String {
            if v.is_empty() {
                "none".to_owned()
            } else {
                v.iter()
                    .map(|r| esc(&route_words(r)))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        h.push_str("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">");
        h.push_str(&format!(
            "<title>What branch {} changes</title>",
            esc(&self.branch)
        ));
        h.push_str(
            "<style>body{font-family:sans-serif;margin:1.5em;max-width:70em}\
             table{border-collapse:collapse;margin:.5em 0}td,th{border:1px solid #bbb;\
             padding:.2em .5em;text-align:left}th{background:#eee}.weak{color:#666}</style>\
             </head><body>\n",
        );
        h.push_str(&format!(
            "<h1>What branch {} changes</h1>\n<p>{} — by {}{}{}</p>\n",
            esc(&self.branch),
            esc(&self.state),
            esc(&self.by),
            self.parent
                .as_ref()
                .map(|p| format!(", a stage of {}", esc(p)))
                .unwrap_or_default(),
            if self.description.is_empty() {
                String::new()
            } else {
                format!(": {}", esc(&self.description))
            }
        ));
        h.push_str(&format!(
            "<p>Started at revision {}; head {}{}.</p>\n",
            esc(crate::versions::short(&self.from)),
            self.head
                .as_deref()
                .map_or("none (nothing committed)".to_owned(), |x| esc(
                    crate::versions::short(x)
                )),
            if self.uncommitted {
                "; work not committed counted"
            } else {
                ""
            }
        ));
        h.push_str("<h2>Routes</h2>\n<ul>");
        h.push_str(&format!("<li>Covered: {}</li>", list(&self.covered)));
        h.push_str(&format!("<li>Reached: {}</li>", list(&self.reached)));
        if !self.merged.is_empty() {
            h.push_str(&format!("<li>Merged already: {}</li>", list(&self.merged)));
        }
        if !self.alignments.is_empty() {
            h.push_str(&format!(
                "<li>Alignments touched: {}</li>",
                esc(&self.alignments.join(", "))
            ));
        }
        for g in &self.groups {
            h.push_str(&format!("<li>Merge group: {}</li>", list(g)));
        }
        h.push_str("</ul>\n");
        if !self.reads.is_empty() {
            h.push_str("<table><tr><th>route not covered</th><th>read</th></tr>");
            for r in &self.reads {
                h.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td></tr>",
                    esc(&r.route),
                    esc(read_words(&r.read))
                ));
            }
            h.push_str("</table>\n");
        }
        if self.live_more > 0 {
            h.push_str(&format!(
                "<p>{} other route(s): {}.</p>\n",
                self.live_more,
                esc(read_words("live"))
            ));
        }
        h.push_str("<h2>Objects</h2>\n");
        if self.counts.is_empty() {
            h.push_str("<p class=\"weak\">Nothing changed.</p>\n");
        } else {
            h.push_str(
                "<table><tr><th>kind</th><th>added</th><th>changed</th><th>deleted</th>\
                 <th>replaced</th></tr>",
            );
            for c in &self.counts {
                h.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(&c.kind),
                    c.added,
                    c.changed,
                    c.deleted,
                    c.replaced
                ));
            }
            h.push_str("</table>\n");
        }
        if self.hidden > 0 {
            h.push_str(&format!(
                "<p>{} object(s) you have no access to.</p>\n",
                self.hidden
            ));
        }
        for r in &self.replaced {
            h.push_str(&format!("<p>{}.</p>\n", esc(&r.words())));
        }
        let names = |title: &str, v: &[String]| -> String {
            if v.is_empty() {
                String::new()
            } else {
                format!(
                    "<p><b>{title}</b> ({}): {}</p>\n",
                    v.len(),
                    esc(&v.join(", "))
                )
            }
        };
        h.push_str("<h2>Wires and loads</h2>\n");
        h.push_str(&names("Sections whose wire changes", &self.sections));
        h.push_str(&names("Structures whose loads change", &self.structures));
        h.push_str("<h2>Library</h2>\n");
        if self.libraries.is_empty() {
            h.push_str("<p class=\"weak\">No library file changed.</p>\n");
        } else {
            h.push_str("<table><tr><th>kind</th><th>file</th><th>how</th></tr>");
            for l in &self.libraries {
                h.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}{}</td></tr>",
                    esc(&l.kind),
                    esc(&l.name),
                    esc(&l.how),
                    l.was
                        .as_ref()
                        .map(|w| format!(" (was {})", esc(w)))
                        .unwrap_or_default()
                ));
            }
            h.push_str("</table>\n");
        }
        h.push_str(&names(
            "Entries used by changed objects",
            &self.entries_used,
        ));
        h.push_str("<h2>Shared towers and circuits</h2>\n");
        for s in &self.shared {
            h.push_str(&format!(
                "<p>Structure {} on {}{}</p>\n",
                esc(&s.structure),
                list(&s.routes),
                if s.review {
                    format!(": reaches {}, their review needed", list(&s.reached))
                } else {
                    String::new()
                }
            ));
        }
        for c in &self.circuits {
            h.push_str(&format!(
                "<p>Circuit {} on {}: sections {}</p>\n",
                esc(&c.circuit),
                list(&c.routes),
                esc(&c.sections.join(", "))
            ));
        }
        if self.shared.is_empty() && self.circuits.is_empty() {
            h.push_str("<p class=\"weak\">None changed.</p>\n");
        }
        h.push_str("<h2>Overlaps with other open branches</h2>\n");
        if self.overlaps.is_empty() {
            h.push_str("<p class=\"weak\">None.</p>\n");
        }
        for o in &self.overlaps {
            h.push_str(&format!(
                "<p>With {}: {}</p>\n",
                esc(&o.branch),
                esc(&o.objects.join("; "))
            ));
        }
        if let Some(checks) = checks {
            h.push_str("<h2>Checks</h2>\n");
            h.push_str(
                "<table><tr><th>report</th><th>check</th><th>main</th><th>branch</th>\
                 <th>state</th></tr>",
            );
            for c in checks {
                h.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(&c.report),
                    esc(&c.title),
                    esc(c.main.as_deref().unwrap_or("—")),
                    esc(c.branch.as_deref().unwrap_or("—")),
                    esc(&c.state)
                ));
            }
            h.push_str("</table>\n");
        }
        if let Some(i) = impact {
            h.push_str("<h2>Engineering impact</h2>\n<pre>");
            h.push_str(&esc(i));
            h.push_str("</pre>\n");
        }
        h.push_str(&format!(
            "<h2>Every object</h2>\n<table><tr><th>kind</th><th>id</th><th>how</th>\
             <th>routes</th></tr>{}</table>\n{}</body></html>\n",
            self.objects
                .iter()
                .map(|o| format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(&o.kind),
                    esc(&o.id),
                    o.how.as_str(),
                    list(&o.routes)
                ))
                .collect::<String>(),
            if self.objects_more > 0 {
                format!(
                    "<p>{} more object(s) not listed (counted above).</p>\n",
                    self.objects_more
                )
            } else {
                String::new()
            }
        ));
        h
    }
}

/// How a route not covered is read, in words.
pub fn read_words(read: &str) -> &'static str {
    match read {
        "live" => "live: as its main is now",
        "behind" => "its main moved on: read live when the branch is next worked on",
        "changed" => "changed by the branch: at its base until brought in",
        "merged" => "merged already",
        _ => "",
    }
}
