// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What belongs to a route goes where its route goes.** A route's own
//! library entries ([`RouteEntry`]), a network's library pins of it, the
//! working sets and the marks *out of date* name the route by its id. In
//! the change that gives a route another id they name it by the new one.
//!
//! - **deleted**: its library entries stay with the line, for the route to
//!   find them when it comes back (an undo, a revert, a roll-back, a
//!   merge). While it is not there they are nobody's: no list, count or
//!   check has them ([`Session::route_library_entries`]);
//! - **a new route**, also one typed or renamed onto the id of one deleted
//!   before, does not take them: they go, and that is said.
//!
//! **What became of the routes** ([`RoutesMoved`]) a user's command tells
//! itself. An undo, a merge, an earlier state brought back only hold the
//! objects before and after: there a route is taken for another one's new
//! id when all its alignments went onto it and nothing else is on it, as a
//! rename leaves them; else it went, or came. Where the objects hold a
//! rename as one deleted and one made (offline work, a merge) and its data
//! changed too, that is not certain ([`RoutesMoved::unsure`]): then it is
//! a new route, and said to be. Taken back or done again, it is what it
//! was then.
//!
//! The states of revisions do not hold the routes' library entries: a merge
//! or a state brought back leaves them with the line, and they follow its
//! routes here. A route a merge brings is the one the line's entries are of
//! when the branch still holds entries for it, or the revision both come
//! from has it; else it is a new one.
//!
//! Expected cost: nothing for a change that makes, deletes and renames no
//! route; else the alignments read once, and the line made again whole when
//! there is a library entry of a route.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::country::{RouteEntry, is_route_entry_id};
use crate::rights_renamed::Steps;
use crate::shared::{STALE_KEY, WORKING_SETS_KEY};
use crate::store::Store;
use crate::versions::{MAIN, State};
use crate::{Command, Json, Kind, Session, SessionError};

type Key = (Kind, String);

/// The routes one may be under another id, and the kinds of library of the
/// entries it does not take from them.
pub(crate) type Unsure = (BTreeSet<String>, BTreeSet<String>);

/// What a change did to a line's routes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoutesMoved {
    /// The routes with another id: the id each had, and has.
    pub renamed: BTreeMap<String, String>,
    /// The ids whose route is there no more: deleted, or the id is another
    /// route's now.
    pub went: BTreeSet<String>,
    /// The ids of the routes that are new, or came back.
    pub came: BTreeSet<String>,
    /// Those of `came` that are new: what was kept for a route of the id is
    /// not theirs.
    pub new: BTreeSet<String>,
    /// New routes with an alignment (or, without one, the data) of some that
    /// went, where it is not certain that each is one of those under another
    /// id: its data changed too, it has alignments of several, or only some
    /// of one's. They are new ones. The id of each, and those of the ones
    /// that went.
    pub unsure: BTreeMap<String, BTreeSet<String>>,
    /// The log entry this one takes back (an undo, a redo).
    pub undoes: Option<i64>,
    /// Of `renamed`, those only the alignments tell: the data changed too.
    unlike: BTreeSet<String>,
    /// The routes that had what each route has now that another had.
    of: BTreeMap<String, BTreeSet<String>>,
}

/// The kind of library of an entry, in words.
fn was_words(e: Option<&RouteEntry>) -> String {
    let kind = e.map_or("", |e| e.kind.as_str());
    crate::held_releases::kind_words(kind).to_owned()
}

/// Whether a log entry's `note` says that the route `was` got the id `is`,
/// in one step or several.
fn said_renamed(note: &str, was: &str, is: &str) -> bool {
    let mut now = was;
    for step in note.split("; ") {
        let to = (step.strip_prefix("rename route "))
            .and_then(|s| s.strip_prefix(now))
            .and_then(|s| s.strip_prefix(" to "));
        now = to.unwrap_or(now);
    }
    now == is && was != is
}

impl RoutesMoved {
    /// Nothing moved.
    pub fn is_empty(&self) -> bool {
        self.renamed.is_empty() && self.went.is_empty() && self.came.is_empty()
    }

    /// The id now of the route that had id `id`: none, it went.
    pub fn now<'a>(&'a self, id: &'a str) -> Option<&'a str> {
        match self.renamed.get(id) {
            Some(to) => Some(to),
            None if self.went.contains(id) || self.landed(id) => None,
            None => Some(id),
        }
    }

    /// The id before of the route that has id `id`: none, it came.
    pub fn before<'a>(&'a self, id: &'a str) -> Option<&'a str> {
        match self.renamed.iter().find(|(_, to)| *to == id) {
            Some((from, _)) => Some(from),
            None => (!self.came.contains(id)).then_some(id),
        }
    }

    /// The ids what was kept for a route deleted before is not theirs now:
    /// another route has them.
    pub fn taken(&self) -> impl Iterator<Item = &String> {
        self.renamed.values().chain(&self.new)
    }

    /// Leaves of the renames only those that are certain, or whose new id is
    /// one of `known`, the others being new routes ([`Self::unsure`]).
    pub(crate) fn only_certain(&mut self, known: &BTreeSet<String>) {
        for from in std::mem::take(&mut self.unlike) {
            if self
                .renamed
                .get(&from)
                .is_some_and(|to| !known.contains(to))
            {
                self.two(from);
            }
        }
        for (to, of) in std::mem::take(&mut self.of) {
            let gone: BTreeSet<String> = of.intersection(&self.went).cloned().collect();
            if !gone.is_empty() && self.came.contains(&to) && !known.contains(&to) {
                self.unsure.insert(to, gone);
            }
        }
    }

    /// The route `from` and the one taken for it: two, one went and one came.
    fn two(&mut self, from: String) {
        if let Some(to) = self.renamed.remove(&from) {
            self.came.insert(to);
            self.went.insert(from);
        }
    }

    /// Whether a route that had another id has `id` now.
    fn landed(&self, id: &str) -> bool {
        self.renamed.values().any(|to| to == id)
    }

    /// The ids `routes` of a list a person made, following the renames: an
    /// id another route has now goes, one of a deleted route stays (it is
    /// theirs to take out, and the deletion may be undone).
    pub fn followed(&self, routes: &BTreeSet<String>) -> BTreeSet<String> {
        (routes.iter())
            .filter_map(|id| match self.renamed.get(id) {
                Some(to) => Some(to.clone()),
                None if self.landed(id) => None,
                None => Some(id.clone()),
            })
            .collect()
    }

    /// Whether a list of route ids changes at all.
    pub fn renames(&self) -> bool {
        !self.renamed.is_empty()
    }
}

/// The routes and alignments before and after the puts and deletes of a
/// change.
struct Sides<'a> {
    /// The routes there before.
    was: BTreeMap<&'a str, Value>,
    /// Those there afterwards.
    is: BTreeMap<&'a str, Value>,
    /// Each alignment there before and afterwards: on which routes.
    on: BTreeMap<String, (String, String)>,
    /// How many alignments a route had, and has.
    had: BTreeMap<String, usize>,
    has: BTreeMap<String, usize>,
}

/// A route's data without its id.
fn bare(v: &Value) -> Value {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        o.remove("id");
    }
    v
}

/// The routes of state `a` that have another id in state `b`, as far as the
/// two tell.
pub(crate) fn renamed_between(a: &State, b: &State) -> BTreeMap<String, String> {
    fn of(s: &State, kind: Kind) -> impl Iterator<Item = (&str, Value)> {
        (s.objects.range((kind, String::new())..))
            .take_while(move |((k, _), _)| *k == kind)
            .map(|((_, id), (_, v))| (id.as_str(), v.value()))
    }
    let routes = |s| of(s, Kind::Route).map(|(id, v)| (id, bare(&v))).collect();
    let (was, is): (BTreeMap<_, _>, BTreeMap<_, _>) = (routes(a), routes(b));
    if was.keys().eq(is.keys()) && was == is {
        return BTreeMap::new();
    }
    let on = |s| -> Vec<(&str, String)> {
        of(s, Kind::Alignment)
            .filter_map(|(id, v)| Some((id, v.get("route")?.as_str()?.to_owned())))
            .collect()
    };
    let (before, after) = (on(a), on(b));
    fn by_id<'s>(on: &'s [(&'s str, String)]) -> BTreeMap<&'s str, &'s str> {
        on.iter().map(|(a, r)| (*a, r.as_str())).collect()
    }
    Sides::new(was, is, &by_id(&before), &by_id(&after)).renamed()
}

impl<'a> Sides<'a> {
    fn of(session: &'a Session, prims: &'a [Command]) -> Self {
        let was: BTreeMap<&str, Value> = (session.objects)
            .range((Kind::Route, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Route)
            .map(|((_, id), o)| (id.as_str(), bare(&o.value.value())))
            .collect();
        let mut is = was.clone();
        let before: BTreeMap<&str, &str> = (session.line.alignments.iter())
            .map(|a| (a.id.as_str(), a.route.as_str()))
            .collect();
        let mut after = before.clone();
        for p in prims {
            match p {
                Command::Put {
                    kind: Kind::Route,
                    id,
                    value,
                    ..
                } => _ = is.insert(id, bare(value)),
                Command::Delete {
                    kind: Kind::Route,
                    id,
                    ..
                } => _ = is.remove(id.as_str()),
                Command::Put {
                    kind: Kind::Alignment,
                    id,
                    value,
                    ..
                } => {
                    let route = value.get("route").and_then(Value::as_str);
                    _ = after.insert(id, route.unwrap_or_default());
                }
                Command::Delete {
                    kind: Kind::Alignment,
                    id,
                    ..
                } => _ = after.remove(id.as_str()),
                _ => {}
            }
        }
        Self::new(was, is, &before, &after)
    }

    /// Of the routes and of the route of each alignment, before and after.
    fn new(
        was: BTreeMap<&'a str, Value>,
        is: BTreeMap<&'a str, Value>,
        before: &BTreeMap<&str, &str>,
        after: &BTreeMap<&str, &str>,
    ) -> Self {
        let count = |on: &BTreeMap<&str, &str>| {
            let mut out: BTreeMap<String, usize> = BTreeMap::new();
            for r in on.values() {
                *out.entry((*r).to_owned()).or_default() += 1;
            }
            out
        };
        Self {
            on: (before.iter())
                .filter_map(|(a, r)| {
                    let now = after.get(a)?;
                    Some(((*a).to_owned(), ((*r).to_owned(), (*now).to_owned())))
                })
                .collect(),
            had: count(before),
            has: count(after),
            was,
            is,
        }
    }

    /// The routes that had an alignment each route has now; of those
    /// without one, that had its data.
    fn had_by_others(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (a, b) in self.on.values().filter(|(a, b)| a != b) {
            out.entry(b.clone()).or_default().insert(a.clone());
        }
        let bare = |id: &str, n: &BTreeMap<String, usize>| !n.contains_key(id);
        for (y, v) in (self.is.iter()).filter(|(y, _)| bare(y, &self.has)) {
            for (x, _) in
                (self.was.iter()).filter(|(x, w)| *x != y && *w == v && bare(x, &self.had))
            {
                (out.entry((*y).to_owned()).or_default()).insert((*x).to_owned());
            }
        }
        out
    }

    /// The routes that have another id, as far as the objects tell.
    fn renamed(&self) -> BTreeMap<String, String> {
        // From a route to another one: all its alignments that are still
        // there, and none that was on a third.
        let mut to: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        let mut from: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (a, b) in self.on.values() {
            to.entry(a).or_default().insert(b);
            from.entry(b).or_default().insert(a);
        }
        let mut out = BTreeMap::new();
        for (x, ys) in &to {
            let Some(y) = ys.first().filter(|y| ys.len() == 1 && *y != x) else {
                continue;
            };
            if from[y].len() != 1 || !self.was.contains_key(x) || !self.is.contains_key(y) {
                continue;
            }
            // Its old id is no route's, or another one's that has
            // alignments of its own; its new one was no route's, or one's
            // whose alignments all went.
            let left = !self.is.contains_key(x) || self.has.contains_key(*x);
            let free = !self.was.contains_key(y) || self.had.contains_key(*y);
            if left && free {
                out.insert((*x).to_owned(), (*y).to_owned());
            }
        }
        // Routes without an alignment: the one that went for the one that
        // came with its data.
        let bare = |of: &BTreeMap<&str, Value>,
                    not: &BTreeMap<&str, Value>,
                    n: &BTreeMap<String, usize>| {
            (of.iter())
                .filter(|(id, _)| !not.contains_key(*id) && !n.contains_key(**id))
                .map(|(id, v)| ((*id).to_owned(), v.clone()))
                .collect::<Vec<_>>()
        };
        let gone = bare(&self.was, &self.is, &self.had);
        let come = bare(&self.is, &self.was, &self.has);
        for (x, v) in &gone {
            let alike = |l: &[(String, Value)]| l.iter().filter(|(_, w)| w == v).count();
            if alike(&gone) == 1
                && alike(&come) == 1
                && let Some((y, _)) = come.iter().find(|(_, w)| w == v)
            {
                out.insert(x.clone(), y.clone());
            }
        }
        out
    }
}

impl Session {
    /// What the puts and deletes `prims` do to the routes; `steps`: what a
    /// user's command tells of the ids (none: an undo, a merge, a state
    /// brought back).
    pub(crate) fn routes_moved(&self, steps: Option<&Steps>, prims: &[Command]) -> RoutesMoved {
        let of_route = |p: &Command| match p {
            Command::Put {
                kind: Kind::Route,
                id,
                ..
            } => !(self.objects).contains_key(&(Kind::Route, id.clone())),
            Command::Delete {
                kind: Kind::Route, ..
            } => true,
            _ => false,
        };
        if !prims.iter().any(of_route) {
            return RoutesMoved::default();
        }
        let sides = Sides::of(self, prims);
        let (was, is) = (&sides.was, &sides.is);
        let mut unlike = BTreeSet::new();
        let mut alike = |renamed: BTreeMap<String, String>| {
            unlike.extend(
                (renamed.iter())
                    .filter(|(from, to)| was[from.as_str()] != is[to.as_str()])
                    .map(|(from, _)| from.clone()),
            );
            renamed
        };
        let (renamed, anew) = match steps.filter(|s| !s.whole()) {
            Some(s) => {
                let mut told: BTreeMap<String, String> = (s.told())
                    .filter(|((k, from), to)| {
                        *k == Kind::Route
                            && was.contains_key(from.as_str())
                            && is.contains_key(to.as_str())
                    })
                    .map(|((_, from), to)| (from, to))
                    .collect();
                // One deleted, whose alignments all go onto one made with
                // it (offline work brought back holds a rename so).
                let named: BTreeSet<String> = told
                    .iter()
                    .flat_map(|(a, b)| [a.clone(), b.clone()])
                    .collect();
                let mut held = sides.renamed();
                held.retain(|from, to| {
                    !is.contains_key(from.as_str())
                        && !was.contains_key(to.as_str())
                        && !named.contains(from)
                        && !named.contains(to)
                });
                told.extend(alike(held));
                (told, s.made_anew(Kind::Route))
            }
            None => (alike(sides.renamed()), BTreeSet::new()),
        };
        let landed: BTreeSet<&str> = renamed.values().map(String::as_str).collect();
        let went = (was.keys())
            .filter(|id| {
                !renamed.contains_key(**id)
                    && (!is.contains_key(*id) || landed.contains(*id) || anew.contains(**id))
            })
            .map(|id| (*id).to_owned())
            .collect();
        let came: BTreeSet<String> = (is.keys())
            .filter(|id| {
                !landed.contains(*id)
                    && (!was.contains_key(*id) || renamed.contains_key(**id) || anew.contains(**id))
            })
            .map(|id| (*id).to_owned())
            .collect();
        let mut moved = RoutesMoved {
            went,
            came,
            renamed,
            unlike,
            of: sides.had_by_others(),
            ..RoutesMoved::default()
        };
        if steps.is_some() {
            moved.only_certain(&BTreeSet::new());
            moved.new = moved.came.clone();
        }
        moved
    }

    /// Of a change (`prims`) that takes log entry `seq` back or does it
    /// again: leaves of the renames that only the alignments tell those that
    /// were one then: the library entries it moves tell it, else the log's
    /// words of the change.
    pub(crate) fn only_as_then(
        &self,
        moved: &mut RoutesMoved,
        seq: i64,
        prims: &[Command],
    ) -> Result<(), SessionError> {
        if moved.unlike.is_empty() {
            return Ok(());
        }
        // The change itself, through the undos and redos of one another.
        let (mut at, mut back) = (seq, true);
        let mut entry = self.conn.entry(at)?;
        while let Some(u) = entry.as_ref().and_then(|e| e.8).filter(|u| *u < at) {
            (at, back) = (u, !back);
            entry = self.conn.entry(at)?;
        }
        // (Only what was typed says it: a merge is certain by the entries.)
        let said = (entry.filter(|e| e.3 == "do"))
            .and_then(|e| e.10)
            .unwrap_or_default();
        let given: BTreeSet<String> = (prims.iter())
            .filter_map(|p| match p {
                Command::Put {
                    kind: Kind::Library,
                    id,
                    value,
                    ..
                } if is_route_entry_id(id) => RouteEntry::of_value(value),
                _ => None,
            })
            .flat_map(|e| e.routes)
            .collect();
        for from in std::mem::take(&mut moved.unlike) {
            let Some(to) = moved.renamed.get(&from).filter(|to| !given.contains(*to)) else {
                continue;
            };
            let (was, is) = if back { (to, &from) } else { (&from, to) };
            if !said_renamed(&said, was, is) {
                moved.two(from);
            }
        }
        Ok(())
    }

    /// What becomes of the routes when the line worked on becomes `after`
    /// ([`Session::routes_moved`]).
    pub(crate) fn routes_moved_to(&self, after: &State) -> RoutesMoved {
        let mut prims = Vec::new();
        for kind in [Kind::Route, Kind::Alignment] {
            let of = |k: &Key| k.0 == kind;
            let from = (kind, String::new());
            for (key, (_, v)) in after
                .objects
                .range(from.clone()..)
                .take_while(|(k, _)| of(k))
            {
                if (self.objects.get(key)).is_none_or(|o| !Json::same(&o.value, v)) {
                    prims.push(Command::Put {
                        kind,
                        id: key.1.clone(),
                        value: v.value(),
                        ord: None,
                    });
                }
            }
            for (key, _) in self.objects.range(from..).take_while(|(k, _)| of(k)) {
                if !after.objects.contains_key(key) {
                    prims.push(Command::Delete {
                        kind,
                        id: key.1.clone(),
                        confirm: false,
                    });
                }
            }
        }
        self.routes_moved(None, &prims)
    }

    /// The routes a merge of `other` may bring that are those the line's
    /// library entries are kept for: `other` a branch, those it holds
    /// entries for; else those of the revision `base` both come from.
    /// `None`: the line keeps none.
    pub(crate) fn same_routes_of(
        &self,
        other: &str,
        base: Option<&str>,
    ) -> Result<Option<BTreeSet<String>>, SessionError> {
        if !crate::has_route_entries(&self.objects) {
            return Ok(None);
        }
        // (Said already by who merges: the branch of a review's revision.)
        if self.same_routes.is_some() {
            return Ok(self.same_routes.clone());
        }
        if self.is_line(other) {
            let entries = crate::route_entries_kept_of(self.line_objects_named(other)?);
            return Ok(Some(entries.into_iter().flat_map(|e| e.routes).collect()));
        }
        let Some(base) = base else {
            return Ok(Some(BTreeSet::new()));
        };
        let state = self.revision_state(base)?;
        Ok(Some(
            (state.objects.keys())
                .filter(|(k, _)| *k == Kind::Route)
                .map(|(_, id)| id.clone())
                .collect(),
        ))
    }

    /// The routes' library entries made to follow `moved`, in `prims`;
    /// which, and what of it is said. The entries `prims` holds itself (it
    /// takes a change back) say only which are kept for the routes that
    /// come, go or leave their id: the others' may have moved since.
    pub(crate) fn route_entries_follow(
        &self,
        moved: &RoutesMoved,
        prims: &mut Vec<Command>,
    ) -> (BTreeSet<Key>, Option<String>) {
        let mut keys = BTreeSet::new();
        if moved.is_empty() {
            return (keys, None);
        }
        // By entry's id: as the change taken back leaves it (none: gone).
        let mut given: BTreeMap<String, Option<(RouteEntry, Option<i64>)>> = BTreeMap::new();
        prims.retain(|p| match p {
            Command::Put {
                kind: Kind::Library,
                id,
                value,
                ord,
            } if is_route_entry_id(id) => {
                given.insert(id.clone(), RouteEntry::of_value(value).map(|e| (e, *ord)));
                false
            }
            Command::Delete {
                kind: Kind::Library,
                id,
                ..
            } if is_route_entry_id(id) => {
                given.insert(id.clone(), None);
                false
            }
            _ => true,
        });
        // The routes the change taken back decides on: those that are not
        // there on one of its two sides.
        let decided = |r: &str| {
            moved.came.contains(r)
                || moved.went.contains(r)
                || moved.renamed.contains_key(r) && !moved.landed(r)
        };
        let mut dropped: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let have: BTreeMap<String, RouteEntry> =
            (self.route_entries_kept().into_iter().map(|e| (e.id(), e))).collect();
        let ids: BTreeSet<&String> = have.keys().chain(given.keys()).collect();
        for id in ids {
            let (was, back) = (have.get(id), given.get(id));
            let mut routes: BTreeSet<String> = BTreeSet::new();
            for r in was.iter().flat_map(|e| &e.routes) {
                // (A route's of this id that is not there now: kept.)
                let there = (self.objects).contains_key(&(Kind::Route, r.clone()));
                if there && let Some(to) = moved.renamed.get(r) {
                    routes.insert(to.clone());
                } else if back.is_some() && decided(r) {
                    // (Below.)
                } else if moved.landed(r) || moved.new.contains(r) {
                    if !there {
                        (dropped.entry(r.clone()).or_default()).insert(was_words(was));
                    }
                } else {
                    routes.insert(r.clone());
                }
            }
            let given = back.and_then(Option::as_ref);
            routes.extend(
                (given.iter())
                    .flat_map(|(e, _)| &e.routes)
                    .filter(|r| decided(r))
                    .cloned(),
            );
            let routes: Vec<String> = routes.into_iter().collect();
            if was.map_or(&[][..], |e| &e.routes[..]) == routes {
                continue;
            }
            keys.insert((Kind::Library, id.clone()));
            let Some(e) = was.or(given.map(|(e, _)| e)).filter(|_| !routes.is_empty()) else {
                prims.push(Command::Delete {
                    kind: Kind::Library,
                    id: id.clone(),
                    confirm: false,
                });
                continue;
            };
            prims.push(Command::Put {
                kind: Kind::Library,
                id: id.clone(),
                value: RouteEntry {
                    routes,
                    ..e.clone()
                }
                .value(),
                ord: match was {
                    Some(_) => None,
                    None => given.and_then(|(_, ord)| *ord),
                },
            });
        }
        let said = dropped.iter().map(|(r, kinds)| {
            let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
            format!(
                "route {r} is a new route: the library entries of its own that a deleted route \
                 {r} had ({}) are not taken over",
                kinds.join(", ")
            )
        });
        let said: Vec<String> = said.chain(self.unsure_said(moved)).collect();
        (keys, (!said.is_empty()).then(|| said.join("; ")))
    }

    /// The kinds of library of the entries each route of
    /// [`RoutesMoved::unsure`] does not take from those that went: which of
    /// them have some, and the kinds.
    pub(crate) fn unsure_kinds(&self, moved: &RoutesMoved) -> BTreeMap<String, Unsure> {
        let mut out: BTreeMap<String, Unsure> = BTreeMap::new();
        if moved.unsure.is_empty() {
            return out;
        }
        for e in self.route_entries_kept() {
            for (to, of) in &moved.unsure {
                for from in of.iter().filter(|r| e.routes.contains(r)) {
                    let u = out.entry(to.clone()).or_default();
                    u.0.insert(from.clone());
                    u.1.insert(e.kind.clone());
                }
            }
        }
        out
    }

    fn unsure_said(&self, moved: &RoutesMoved) -> Vec<String> {
        (self.unsure_kinds(moved).iter())
            .map(|(to, u)| crate::held_releases::unsure_short(to, u))
            .collect()
    }

    /// The working sets and the branches' routes as they are once they
    /// followed `moved`: on the main branch the users' working sets; on a
    /// branch over a working set its own.
    fn lists_after(&self, moved: &RoutesMoved) -> crate::Lists {
        let (mut sets, mut scopes) = (self.working_sets.clone(), self.branch_scopes.clone());
        if let Some(scope) = scopes.get_mut(&self.current) {
            scope.routes = moved.followed(&scope.routes);
        }
        if self.current == MAIN {
            for routes in sets.values_mut() {
                *routes = moved.followed(routes);
            }
        }
        (sets, scopes)
    }

    /// The lists of routes in memory made to follow `moved`, once written
    /// ([`Session::route_lists_follow`]); a unit keeps those before.
    pub(crate) fn route_lists_followed(&mut self, moved: &RoutesMoved) {
        if !moved.renames() || self.working_sets.is_empty() && self.branch_scopes.is_empty() {
            return;
        }
        let after = self.lists_after(moved);
        let sets = std::mem::replace(&mut self.working_sets, after.0);
        let scopes = std::mem::replace(&mut self.branch_scopes, after.1);
        if let Some(kept) = &mut self.unit {
            kept.lists.get_or_insert_with(|| Box::new((sets, scopes)));
        }
    }

    /// The lists of routes kept beside the line worked on made to follow
    /// `moved`, in `store`: on the main branch the working sets of the
    /// users and the marks *out of date*; on a branch over a working set
    /// its routes.
    pub(crate) fn route_lists_follow(
        &self,
        store: &dyn Store,
        moved: &RoutesMoved,
    ) -> Result<(), SessionError> {
        let (sets, scopes) = self.lists_after(moved);
        if scopes != self.branch_scopes {
            self.write_branch_scopes_in(store, &scopes)?;
        }
        if self.current != MAIN {
            return Ok(());
        }
        if sets != self.working_sets {
            let text = serde_json::to_string(&sets).expect("serialises");
            store.set_meta(WORKING_SETS_KEY, &text)?;
        }
        let bad = |e: serde_json::Error| SessionError::Store(format!("{STALE_KEY}: {e}"));
        if let Some(text) = store.meta(STALE_KEY)? {
            let stale: BTreeMap<String, Value> = serde_json::from_str(&text).map_err(bad)?;
            let ids: BTreeSet<String> = stale.keys().cloned().collect();
            if moved.followed(&ids) != ids {
                let now: BTreeMap<String, Value> = (stale.into_iter())
                    .filter_map(|(id, mark)| match moved.renamed.get(&id) {
                        Some(to) => Some((to.clone(), mark)),
                        None if moved.landed(&id) => None,
                        None => Some((id, mark)),
                    })
                    .collect();
                store.set_meta(STALE_KEY, &serde_json::to_string(&now).expect("serialises"))?;
            }
        }
        Ok(())
    }
}
