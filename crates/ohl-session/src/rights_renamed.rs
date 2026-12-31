// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Rights name objects by id: one object, a route, the two structures a
//! part of a route goes between, a route's own settings. **They follow what
//! they name when it is renamed** on the main branch, in the same unit of
//! work: an assignment stays on the same pylon, a protected route stays
//! protected.
//!
//! - **What a command tells**, step by step ([`Steps`]): from which object
//!   what stands under each id comes. Every right goes with the object; the
//!   undo is the same turned round.
//! - **What it does not tell** — a merge, a roll-back, an object deleted
//!   and one made under another id — is not taken for a rename, however
//!   alike the two are ([`Changed::renames`]): a role lapses with its
//!   object. A deny, and a route's protection, stay where they are **and**
//!   come on every new object that may be theirs: rather one too many. An
//!   object counts only if the main branch had none of its id before, or
//!   what stood there before is no longer it.
//! - **An id another object stands under now** ends the roles left on it,
//!   those of an object deleted long ago too. Denies stay.
//!
//! Assignments on a branch over routes stay as they are: the branch's own
//! record goes by the ids its routes had.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::join::NETWORK_KINDS;
use crate::renumbered::{found, place};
use crate::rights::{RightsData, Scope};
use crate::versions::State;
use crate::{Command, Held, Json, Kept, Kind, Session, SessionError};

type Key = (Kind, String);

/// What an edit did to the ids of a line's objects.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Renames {
    /// The objects renamed: the id each had, and has.
    pub told: BTreeMap<Key, String>,
    /// The objects one that went may be now, not told: what restricts comes
    /// on them too, nothing moves.
    pub may: BTreeMap<Key, BTreeSet<String>>,
    /// The ids another object stands under now: the roles left on them end.
    pub handed: BTreeSet<Key>,
    /// By an undo: the ids whose object went back to another one (`told`),
    /// and that another object came back to: a deny may be of either.
    pub back: BTreeSet<Key>,
}

impl Renames {
    /// Nothing for the rights to follow.
    pub fn is_empty(&self) -> bool {
        self.told.is_empty() && self.may.is_empty() && self.handed.is_empty()
    }
}

/// How the rights that name an object go on.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    /// The assignment.
    pub id: i64,
    /// Its scope now.
    pub scope: Scope,
    /// The assignment stays, and one like it with this scope comes beside
    /// it.
    pub beside: bool,
}

/// What of the rights follows a rename.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Followed {
    /// The assignments.
    pub scopes: Vec<Moved>,
    /// The routes whose own settings go with them (from, to).
    pub routes: Vec<(String, String)>,
    /// The routes whose protection comes on another one too (from, to; the
    /// same: it stays there too).
    pub guards: Vec<(String, String)>,
    /// The assignments that end: a role given on an id that is another
    /// object's now.
    pub ended: Vec<i64>,
}

impl Followed {
    /// Nothing follows.
    pub fn is_empty(&self) -> bool {
        self.scopes.is_empty()
            && self.routes.is_empty()
            && self.guards.is_empty()
            && self.ended.is_empty()
    }
}

/// The kinds whose objects are renamed (their ids unique in a network).
fn kinds() -> impl Iterator<Item = Kind> {
    NETWORK_KINDS.iter().filter_map(|k| Kind::parse(k).ok())
}

/// What becomes of the object of kind `kind` an assignment names.
struct Reading<'a> {
    renames: &'a Renames,
    deny: bool,
}

impl Reading<'_> {
    /// Its id now, none: the role on it ends.
    fn now(&self, kind: Kind, id: &str) -> Option<String> {
        let key = (kind, id.to_owned());
        match self.renames.told.get(&key) {
            Some(to) => Some(to.clone()),
            None if !self.deny && self.renames.handed.contains(&key) => None,
            None => Some(key.1),
        }
    }

    /// The others a deny comes on beside.
    fn beside(&self, kind: Kind, id: &str) -> Vec<String> {
        let key = (kind, id.to_owned());
        if !self.deny {
            return Vec::new();
        }
        let may = self.renames.may.get(&key).into_iter().flatten().cloned();
        let back = self.renames.back.contains(&key).then(|| key.1.clone());
        may.chain(back).collect()
    }
}

impl RightsData {
    /// The objects of model `line` the rights name by id (one named without
    /// its kind: of every kind it may be).
    pub fn named_on(&self, line: &str) -> BTreeSet<Key> {
        let mut out = BTreeSet::new();
        for a in &self.assignments {
            let s = &a.scope;
            if s.branch.is_some() || s.line.as_deref().is_some_and(|l| l != line) {
                continue;
            }
            out.extend(s.route.iter().map(|r| (Kind::Route, r.clone())));
            let ends = s.from_structure.iter().chain(&s.to_structure);
            out.extend(ends.map(|t| (Kind::Structure, t.clone())));
            if let Some(o) = &s.object {
                let of = kinds().filter(|k| s.kind.as_deref().is_none_or(|n| n == k.as_str()));
                out.extend(of.map(|k| (k, o.clone())));
            }
        }
        let own = self.routes.iter().filter(|(_, r)| r.line == line);
        out.extend(own.map(|(id, _)| (Kind::Route, id.clone())));
        out
    }

    /// What follows the `renames` of model `line`, all at once (two may have
    /// changed ids). `there`: whether the model has an object now.
    pub fn follow(
        &self,
        line: &str,
        renames: &Renames,
        there: &dyn Fn(Kind, &str) -> bool,
    ) -> Followed {
        let mut out = Followed::default();
        // The denies as they are after it, and those to come beside.
        let mut denies: Vec<Moved> = Vec::new();
        let mut more: Vec<Moved> = Vec::new();
        for a in &self.assignments {
            let s = &a.scope;
            let mut scopes: Vec<Scope> = Vec::new();
            let mut stays = false;
            if s.branch.is_some() || s.line.as_deref().is_some_and(|l| l != line) {
                continue;
            }
            let of = Reading {
                renames,
                deny: a.deny,
            };
            if let Some(o) = &s.object {
                let k = s.kind.as_deref().map(Kind::parse);
                match k {
                    // (Of a kind that is not renamed.)
                    Some(Err(_)) => scopes.push(s.clone()),
                    Some(Ok(k)) => {
                        scopes.extend(of.now(k, o).map(|n| Scope {
                            object: Some(n),
                            ..s.clone()
                        }));
                        more.extend(of.beside(k, o).into_iter().map(|n| Moved {
                            id: a.id,
                            scope: Scope {
                                object: Some(n),
                                ..s.clone()
                            },
                            beside: true,
                        }));
                    }
                    None => {
                        (stays, scopes) = of.of_any_kind(s, o, there);
                        for k in kinds() {
                            more.extend(of.beside(k, o).into_iter().map(|n| Moved {
                                id: a.id,
                                scope: Scope {
                                    kind: Some(k.as_str().to_owned()),
                                    object: Some(n),
                                    ..s.clone()
                                },
                                beside: true,
                            }));
                        }
                    }
                }
            } else {
                // Every reading of the route and the ends; those that have
                // no other id as they are.
                let fields = [
                    (&s.route, Kind::Route),
                    (&s.from_structure, Kind::Structure),
                    (&s.to_structure, Kind::Structure),
                ];
                let now = fields.map(|(f, k)| f.as_deref().map(|id| of.now(k, id)));
                let part = |ids: [Option<String>; 3]| {
                    let [route, from_structure, to_structure] = ids;
                    Scope {
                        route,
                        from_structure,
                        to_structure,
                        ..s.clone()
                    }
                };
                if now.iter().any(|n| matches!(n, Some(None))) {
                    // (A role on what is another's now.)
                } else {
                    let now = now.map(Option::flatten);
                    let others = fields
                        .map(|(f, k)| f.as_deref().map(|id| of.beside(k, id)).unwrap_or_default());
                    if others.iter().any(|o| !o.is_empty()) {
                        let each = |i: usize| -> Vec<Option<String>> {
                            match others[i].is_empty() {
                                true => vec![now[i].clone()],
                                false => others[i].iter().cloned().map(Some).collect(),
                            }
                        };
                        for route in each(0) {
                            for from in each(1) {
                                for to in each(2) {
                                    more.push(Moved {
                                        id: a.id,
                                        scope: part([route.clone(), from.clone(), to]),
                                        beside: true,
                                    });
                                }
                            }
                        }
                    }
                    scopes.push(part(now));
                }
            }
            if scopes.is_empty() && !stays {
                out.ended.push(a.id);
            }
            if stays && a.deny {
                denies.push(Moved {
                    id: a.id,
                    scope: s.clone(),
                    beside: true,
                });
            }
            for (i, scope) in scopes.into_iter().enumerate() {
                let m = Moved {
                    id: a.id,
                    scope,
                    beside: stays || i > 0,
                };
                if a.deny {
                    denies.push(m.clone());
                }
                if m.beside || m.scope != *s {
                    out.scopes.push(m);
                }
            }
        }
        // Each once: not where there is one like it already.
        let like = |id: i64| self.assignments.iter().find(|a| a.id == id);
        for m in more {
            let Some(a) = like(m.id) else { continue };
            let known = denies.iter().any(|d| {
                d.scope == m.scope
                    && like(d.id).is_some_and(|b| b.subject == a.subject && b.role == a.role)
            });
            if !known {
                denies.push(m.clone());
                out.scopes.push(m);
            }
        }
        // (Those added beside come before the assignment itself changes:
        // they are made from it.)
        out.scopes.sort_by_key(|m| (m.id, !m.beside));
        for (id, r) in self.routes.iter().filter(|(_, r)| r.line == line) {
            let of = Reading {
                renames,
                deny: true,
            };
            out.routes.extend(
                (of.now(Kind::Route, id))
                    .filter(|to| to != id)
                    .map(|to| (id.clone(), to)),
            );
            if r.guarded() {
                let others = of.beside(Kind::Route, id).into_iter();
                out.guards.extend(others.map(|to| (id.clone(), to)));
            }
        }
        out
    }
}

impl Reading<'_> {
    /// Where scope `s` on every object of id `o` goes: whether it stays as
    /// it is, and the scopes instead of it (else: beside it). None of
    /// either: it ends.
    fn of_any_kind(
        &self,
        s: &Scope,
        o: &str,
        there: &dyn Fn(Kind, &str) -> bool,
    ) -> (bool, Vec<Scope>) {
        let one = |k: Kind, n: String| Scope {
            kind: Some(k.as_str().to_owned()),
            object: Some(n),
            ..s.clone()
        };
        let told = |k: &Kind| self.renames.told.contains_key(&(*k, o.to_owned()));
        let to: Vec<(Kind, String)> = (kinds().filter(told))
            .filter_map(|k| Some((k, self.now(k, o)?)))
            .collect();
        let rest = || kinds().filter(|k| !told(k) && there(*k, o));
        if kinds().any(|k| self.now(k, o).is_none()) {
            // One of the objects of this id is another one now: those that
            // are not, each by its kind.
            let kept = rest().filter_map(|k| Some((k, self.now(k, o)?)));
            let all = to.iter().cloned().chain(kept);
            return (false, all.map(|(k, n)| one(k, n)).collect());
        }
        let Some((_, n)) = to.first() else {
            return (true, Vec::new());
        };
        let same = to.windows(2).all(|w| w[0].1 == w[1].1);
        let stays = rest().next().is_some();
        let met = kinds().any(|k| !told(&k) && there(k, n));
        if same && !stays && !met {
            let all = Scope {
                object: Some(n.clone()),
                ..s.clone()
            };
            return (false, vec![all]);
        }
        (stays, to.into_iter().map(|(k, n)| one(k, n)).collect())
    }
}

/// What stands under an id after the steps so far.
#[derive(Debug, Clone, PartialEq)]
enum Stands {
    /// The object that had this id before the command.
    Was(String),
    /// One the command made.
    New,
    /// None.
    Gone,
}

/// What a command tells of the ids, its steps in their order (those of a
/// command of several, of any depth): what stands under each id it renames,
/// deletes or makes anew.
#[derive(Debug, Clone, Default)]
pub struct Steps {
    at: BTreeMap<Key, Stands>,
    /// The line replaced whole: nothing is told.
    whole: bool,
}

impl Steps {
    /// Those of `command`.
    pub fn of(command: &Command) -> Self {
        let mut out = Self::default();
        out.follow(command);
        out
    }

    fn follow(&mut self, command: &Command) {
        match command {
            Command::Batch { commands } => commands.iter().for_each(|c| self.follow(c)),
            Command::Rename { kind, id, new_id } => {
                let from = (*kind, id.clone());
                // (What is renamed is the object there before the command,
                // where the command deleted or made none it could mean.)
                let what = match self.at.insert(from, Stands::Gone) {
                    None | Some(Stands::Gone) => Stands::Was(id.clone()),
                    Some(known) => known,
                };
                self.at.insert((*kind, new_id.trim().to_owned()), what);
            }
            Command::Delete { kind, id, .. } => {
                self.at.insert((*kind, id.clone()), Stands::Gone);
            }
            Command::DeleteStructure { id, .. } => {
                self.at.insert((Kind::Structure, id.clone()), Stands::Gone);
            }
            Command::Put { kind, id, .. } => {
                if let Some(s) = self.at.get_mut(&(*kind, id.clone()))
                    && *s == Stands::Gone
                {
                    *s = Stands::New;
                }
            }
            Command::ReplaceLine { .. } => self.whole = true,
            _ => {}
        }
    }

    /// Whether it tells that an object has another id.
    pub fn renames(&self) -> bool {
        self.whole || self.told().next().is_some()
    }

    /// The line replaced whole: nothing is told.
    pub(crate) fn whole(&self) -> bool {
        self.whole
    }

    /// The ids of kind `kind` whose object was deleted or renamed and
    /// another one made.
    pub(crate) fn made_anew(&self, kind: Kind) -> BTreeSet<String> {
        (self.at.iter())
            .filter(|((k, _), s)| *k == kind && **s == Stands::New)
            .map(|((_, id), _)| id.clone())
            .collect()
    }

    /// The objects that have another id (the one they had, and have).
    pub fn told(&self) -> impl Iterator<Item = (Key, String)> {
        self.at.iter().filter_map(|((k, to), s)| match s {
            Stands::Was(from) if from != to => Some(((*k, from.clone()), to.clone())),
            _ => None,
        })
    }
}

/// What an edit is, for the ids.
pub enum Edit<'a> {
    /// A command carried out, or done again (`again`).
    Done {
        /// What it tells.
        steps: &'a Steps,
        /// Done again.
        again: bool,
    },
    /// A command taken back.
    TakenBack(&'a Steps),
    /// A merge: nothing is told.
    Merged,
    /// An earlier state brought back: nothing is told.
    BroughtBack,
}

/// Whether `b` is `a` at another place, all else as it was (a structure
/// takes its points along).
fn only_moved(kind: Kind, a: &Json, b: &Json) -> bool {
    let (mut a, mut b) = (a.value(), b.value());
    if kind == Kind::Structure
        && let Ok(s) = serde_json::from_value::<ohl_line::Structure>(a.clone())
        && let Ok(to) = serde_json::from_value(b["position"].clone())
        && let Ok(moved) = serde_json::to_value(s.moved_to(to))
    {
        a = moved;
    }
    for v in [&mut a, &mut b] {
        if let Some(o) = v.as_object_mut() {
            o.remove("position");
        }
    }
    nearly(&a, &b)
}

/// The same but for the rounding of coordinates (a tenth of a millimetre).
fn nearly(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            a == b || matches!((a.as_f64(), b.as_f64()), (Some(a), Some(b)) if (a - b).abs() < 1e-4)
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| nearly(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && (a.iter()).all(|(k, a)| b.get(k).is_some_and(|b| nearly(a, b)))
        }
        _ => a == b,
    }
}

/// An object without its id.
fn bare(v: &Json) -> Value {
    let mut v = v.value();
    if let Some(o) = v.as_object_mut() {
        o.remove("id");
    }
    v
}

fn at(v: &Json) -> Option<[u64; 2]> {
    place(&v.value())
}

fn same_place(a: &Json, b: &Json) -> bool {
    at(a).is_some() && at(a) == at(b)
}

/// The network's objects an edit changed: as they were and as they are
/// (none: not there).
#[derive(Default)]
pub struct Changed(BTreeMap<Key, (Option<Json>, Option<Json>)>);

impl Session {
    /// Whether the unit of work `held` made or deleted one of the network's
    /// objects of project line `line` (a line made again whole: taken as
    /// so).
    pub fn came_or_went(&self, held: &Held, line: &str) -> bool {
        let Ok(now) = self.line_objects_named(line) else {
            return true;
        };
        (held.0.replaced.iter())
            .filter(|(name, _)| name == line)
            .any(|(_, kept)| match kept {
                Kept::State(_) => true,
                Kept::Journal(j) => j.objects().any(|(k, was)| {
                    (was.is_none() || !now.contains_key(k)) && NETWORK_KINDS.contains(&k.0.as_str())
                }),
            })
    }

    /// What the unit of work `held` changed of project line `line`.
    ///
    /// Expected cost: that of the change; a line made again whole, every
    /// object of it compared once.
    pub fn changed_by(&self, held: &Held, line: &str) -> Result<Changed, SessionError> {
        let ours = |k: &Key| NETWORK_KINDS.contains(&k.0.as_str());
        let now = self.line_objects_named(line)?;
        let mut was: BTreeMap<Key, Option<Json>> = BTreeMap::new();
        // Oldest first: the first that says how an object was is it.
        for (name, kept) in &held.0.replaced {
            if name != line {
                continue;
            }
            match kept {
                Kept::Journal(j) => {
                    for (k, o) in j.objects().filter(|(k, _)| ours(k)) {
                        let o = o.as_ref().map(|o| o.value.clone());
                        was.entry(k.clone()).or_insert(o);
                    }
                }
                Kept::State(s) => {
                    let differs = |k: &Key| {
                        ours(k)
                            && match (s.objects.get(k), now.get(k)) {
                                (Some(a), Some(b)) => a.value != b.value,
                                (a, b) => a.is_some() != b.is_some(),
                            }
                    };
                    for k in s.objects.keys().chain(now.keys()).filter(|k| differs(k)) {
                        let o = s.objects.get(k).map(|o| o.value.clone());
                        was.entry(k.clone()).or_insert(o);
                    }
                }
            }
        }
        Ok(Changed(
            (was.into_iter())
                .map(|(k, o)| {
                    let n = now.get(&k).map(|o| o.value.clone());
                    (k, (o, n))
                })
                .filter(|(_, (o, n))| o != n)
                .collect(),
        ))
    }
}

impl Changed {
    /// Of these objects: kind, id, as it was, as it is.
    #[cfg(test)]
    pub(crate) fn of(all: &[(Kind, &str, Option<Value>, Option<Value>)]) -> Self {
        let of = |v: &Option<Value>| v.as_ref().map(Json::of);
        Self(
            (all.iter())
                .map(|(k, id, a, b)| ((*k, (*id).to_owned()), (of(a), of(b))))
                .collect(),
        )
    }

    /// What `edit` did to the ids, for the objects `named` by the rights: by
    /// what it tells, as far as it took place (the object was there under
    /// the one id, and is one under the other), and by what changed.
    pub fn renames(&self, edit: &Edit, named: &BTreeSet<Key>) -> Renames {
        let none = Steps::default();
        let (steps, whole) = match edit {
            Edit::Done { steps, .. } | Edit::TakenBack(steps) => (*steps, steps.whole),
            Edit::Merged | Edit::BroughtBack => (&none, true),
        };
        let taken_back = matches!(edit, Edit::TakenBack(_));
        let was = |k: &Key| self.0.get(k).is_some_and(|(w, _)| w.is_some());
        let is = |k: &Key| self.0.get(k).is_some_and(|(_, n)| n.is_some());
        // (One not changed at all is an object like the one it follows.)
        let same = |k: &Key| !self.0.contains_key(k);
        let mut out = Renames::default();
        if !steps.whole {
            for ((k, from), to) in steps.told() {
                let (from, to) = if taken_back { (to, from) } else { (from, to) };
                let (a, b) = ((k, from.clone()), (k, to.clone()));
                if (was(&a) || same(&a)) && (is(&b) || same(&b)) {
                    out.told.insert((k, from), to);
                }
            }
        }
        let landed: BTreeSet<Key> = (out.told.iter())
            .map(|((k, _), to)| (*k, to.clone()))
            .collect();
        if taken_back {
            let came = |k: &&Key| (is(k) || same(k)) && !landed.contains(*k);
            out.back = out.told.keys().filter(came).cloned().collect();
        }
        // What is not told: of every object where nothing is, else of those
        // that went or were made anew.
        let anew = |k: &Key| steps.at.get(k) == Some(&Stands::New);
        let watched: BTreeSet<Key> = (named.iter())
            .filter(|k| !out.told.contains_key(k) && !landed.contains(*k))
            .filter(|k| was(k) && (whole || !is(k) || !taken_back && anew(k)))
            .cloned()
            .collect();
        self.not_told(&watched, &landed, &mut out);
        out.handed.extend(landed);
        // An object that came is another one than the one that had its id
        // long ago, unless it is that one brought back.
        if matches!(edit, Edit::Done { again: false, .. } | Edit::Merged) {
            let came = |k: &&Key| !was(k) && is(k);
            out.handed.extend(named.iter().filter(came).cloned());
        }
        out.handed.retain(|k| !out.told.contains_key(k));
        out
    }

    /// The objects each of `watched` may have become under another id: those
    /// with its data or at its place, a route those its alignments are on,
    /// never one `landed`. None for an object that is what it was, or was
    /// there without its id changing hands. And which of their ids are
    /// another object's.
    fn not_told(&self, watched: &BTreeSet<Key>, landed: &BTreeSet<Key>, out: &mut Renames) {
        if watched.is_empty() {
            return;
        }
        // Where the objects changed stood before, and which.
        let mut stood: BTreeMap<(Kind, [u64; 2]), Vec<&str>> = BTreeMap::new();
        for ((k, id), (was, _)) in &self.0 {
            if let Some(p) = was.as_ref().and_then(at) {
                stood.entry((*k, p)).or_default().push(id);
            }
        }
        let anothers = |k: &Key, v: &Json| {
            let on = at(v).and_then(|p| stood.get(&(k.0, p)));
            on.is_some_and(|ids| ids.iter().any(|id| **id != k.1))
        };
        // What is under an id now is not what was there: it stands where
        // another one stood, or differs in more than its place. (A route has
        // hardly more than its id: another one there stays another one.)
        let new = |k: &Key| match self.0.get(k) {
            Some((None, Some(_))) => true,
            Some((Some(a), Some(b))) if k.0 != Kind::Route => {
                !same_place(a, b) && (anothers(k, b) || !only_moved(k.0, a, b))
            }
            _ => false,
        };
        // As a merge tells them apart: what refers to them read as it was.
        let side = |now: bool| {
            let mut s = State::default();
            for (k, (was, is)) in &self.0 {
                if let Some(v) = if now { is } else { was } {
                    s.objects.insert(k.clone(), (0, v.clone()));
                }
            }
            s
        };
        let known = found(&side(false), &side(true));
        let taken: BTreeSet<Key> = (known.iter())
            .filter(|((_, from), to)| from != *to)
            .map(|((k, _), to)| (*k, to.clone()))
            .collect();
        let route_of = |v: &Json| v.get_str("route");
        for key in watched {
            let Some((Some(was), now)) = self.0.get(key) else {
                continue;
            };
            let stays = now.as_ref().is_some_and(|n| same_place(was, n));
            let mut to: BTreeSet<&str> = known.get(key).map(String::as_str).into_iter().collect();
            let of_kind =
                (self.0.range((key.0, String::new())..)).take_while(|(k, _)| k.0 == key.0);
            for (k, (_, is)) in of_kind {
                let Some(is) = is else { continue };
                if bare(is) == bare(was) || !stays && same_place(is, was) {
                    to.insert(&k.1);
                }
            }
            let mut on: Vec<String> = Vec::new();
            if key.0 == Kind::Route {
                // (A route still there is itself, whatever left it.)
                if now.is_some() {
                    continue;
                }
                for ((k, _), (a, b)) in &self.0 {
                    if let (Kind::Alignment, Some(a), Some(b)) = (k, a, b)
                        && route_of(a).as_ref() == Some(&key.1)
                    {
                        on.extend(route_of(b));
                    }
                }
            }
            to.extend(on.iter().map(String::as_str));
            let to: BTreeSet<String> = (to.into_iter())
                .filter(|t| *t != key.1)
                .map(|t| (key.0, t.to_owned()))
                .filter(|k| new(k) && !landed.contains(k))
                .map(|k| k.1)
                .collect();
            let handed = now.as_ref().is_some_and(|n| {
                key.0 != Kind::Route
                    && !stays
                    && (anothers(key, n) || taken.contains(key) || !to.is_empty() && new(key))
            });
            if handed {
                out.handed.insert(key.clone());
            }
            if !to.is_empty() {
                out.may.insert(key.clone(), to);
            }
        }
    }
}
