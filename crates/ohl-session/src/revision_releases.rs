// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The library releases the routes held at each revision** ("Decision
//! (2026-12-31)"). A revision's tree holds the line and its library files;
//! what its routes read from releases of their own ([`RouteEntry`]) is a
//! list *beside* it, so that no revision's id changes:
//!
//! - the list, a text of the version store: per entry its kind, file, name
//!   and version, the routes holding it and the hash of its text, a text of
//!   its own; on a network the name of the release each route is pinned to.
//!   A text is kept once, so an entry that stays, or a whole list, costs
//!   nothing more at the next revision;
//! - which revision has which list: a value of the project beside its
//!   others, `releases_of:REVISION`: the list's hash, or `-` where no route
//!   held any. A revision without the value was made by an older program:
//!   **not kept**, read with the releases held now, which is said.
//!
//! Older programs leave both alone. A bundle carries the lists of its
//! revisions among its texts where a route held anything, with one text
//! more that says which is whose.
//!
//! Merging or bringing back a state leaves the releases to the pins as
//! before; what differs is named.
//!
//! Expected cost: a few entries' texts hashed at a commit and one value
//! written; reading a side: one text per entry.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::country::RouteEntry;
use crate::held_releases::kind_words;
use crate::routes_moved::renamed_between;
use crate::store::Store;
use crate::versions::{State, hash};
use crate::{Kind, Session, SessionError, refused};

/// The key of the value naming a revision's list, before its id.
const KEY: &str = "releases_of:";
/// Whether `key` names the list of a revision: a copy that leaves the
/// revisions behind leaves it too.
pub fn of_a_revision(key: &str) -> bool {
    key.starts_with(KEY)
}

/// That value where no route held a release of its own.
const NONE: &str = "-";
const LIST_FORMAT: &str = "ohl-route-releases";
const INDEX_FORMAT: &str = "ohl-revision-releases";
const VERSION: u32 = 1;

/// The releases by route: library kind → the release's name.
pub type Names = BTreeMap<String, BTreeMap<String, String>>;

/// The library releases of their own that the routes of a side of a
/// comparison hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Releases {
    /// What they hold.
    pub entries: Vec<RouteEntry>,
    /// The releases' names, on a network.
    pub names: Names,
    /// Of an older revision, which does not keep them: those held now.
    pub now: bool,
}

/// What of the line a side of a comparison is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldAt<'a> {
    /// The line worked on as it is.
    Working,
    /// Branch `0` as it is, what is not committed too.
    Branch(&'a str),
    /// A revision, by its id, a tag or a branch (its last one).
    Revision(&'a str),
}

#[derive(Serialize, Deserialize)]
struct List {
    format: String,
    version: u32,
    entries: Vec<Listed>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    releases: Names,
}

#[derive(Serialize, Deserialize)]
struct Listed {
    kind: String,
    file: String,
    entry: String,
    version: String,
    routes: Vec<String>,
    /// Its text's hash.
    text: String,
}

/// Which list each revision of a bundle has.
#[derive(Serialize, Deserialize)]
struct Index {
    format: String,
    version: u32,
    revisions: BTreeMap<String, String>,
}

/// What a route reads otherwise on the two sides of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseChange {
    /// The route, by its id afterwards.
    pub route: String,
    /// The library kind.
    pub kind: String,
    /// The library file.
    pub file: String,
    /// The entry.
    pub entry: String,
    /// Its version before and after (none: the line's own).
    pub versions: [Option<String>; 2],
    /// The release before and after, on a network.
    pub releases: [Option<String>; 2],
}

impl fmt::Display for ReleaseChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.kind.as_str() {
            "cables" => "wire",
            "structures" => "structure type",
            "insulators" => "insulator assembly",
            other => kind_words(other),
        };
        write!(
            f,
            "Route {}: {kind} {} of file {}, from ",
            self.route, self.entry, self.file
        )?;
        let of = |k: usize| match &self.versions[k] {
            None => "the line's own".to_owned(),
            Some(v) => {
                let v: String = v.chars().take(8).collect();
                match &self.releases[k] {
                    Some(r) => format!("version {v} (release {r})"),
                    None => format!("version {v}"),
                }
            }
        };
        write!(f, "{} to {}", of(0), of(1))
    }
}

type EntryKey<'a> = (&'a str, &'a str, &'a str, &'a str);

/// Per route the entries it reads: kind, file, name and version.
type ByRoute = BTreeMap<String, BTreeSet<[String; 4]>>;

/// Whether the routes hold others in `a` than in `b`: a route renamed holds
/// the same.
fn otherwise(a: &ByRoute, b: &ByRoute) -> bool {
    let only = |x: &ByRoute, y: &ByRoute| {
        let mut of: Vec<_> = (x.iter())
            .filter(|(r, _)| !y.contains_key(*r))
            .map(|(_, e)| e.clone())
            .collect();
        of.sort();
        of
    };
    a.iter().any(|(r, e)| b.get(r).is_some_and(|f| f != e)) || only(a, b) != only(b, a)
}

fn per_route<'a>(entries: impl Iterator<Item = (&'a Vec<String>, [&'a String; 4])>) -> ByRoute {
    let mut out = ByRoute::new();
    for (routes, e) in entries {
        for r in routes {
            (out.entry(r.clone()).or_default()).insert(e.map(String::clone));
        }
    }
    out
}

impl Releases {
    /// By route, kind, file and entry: the version.
    fn by_route(&self) -> BTreeMap<EntryKey<'_>, &str> {
        (self.entries.iter())
            .flat_map(|e| {
                (e.routes.iter()).map(move |r| {
                    let key = (
                        r.as_str(),
                        e.kind.as_str(),
                        e.file.as_str(),
                        e.entry.as_str(),
                    );
                    (key, e.version.as_str())
                })
            })
            .collect()
    }

    fn name(&self, route: &str, kind: &str) -> Option<String> {
        self.names.get(route)?.get(kind).cloned()
    }
}

/// What the routes read otherwise in `b` than in `a`: of the routes there
/// on both sides (`now`: the id afterwards of the route `a` has by an id;
/// none: it is not there).
pub(crate) fn changes_between(
    a: &Releases,
    b: &Releases,
    now: &dyn Fn(&str) -> Option<String>,
    there: &dyn Fn(&str) -> bool,
) -> Vec<ReleaseChange> {
    let (was, is) = (a.by_route(), b.by_route());
    // By the ids afterwards; the route's id before.
    let mut before: BTreeMap<(String, &str, &str, &str), (&str, &str)> = BTreeMap::new();
    for (&(r, kind, file, entry), &v) in &was {
        if let Some(to) = now(r) {
            before.insert((to, kind, file, entry), (r, v));
        }
    }
    let mut keys: BTreeSet<(String, &str, &str, &str)> = before.keys().cloned().collect();
    keys.extend(
        (is.keys())
            .filter(|k| there(k.0))
            .map(|&(r, kind, file, entry)| (r.to_owned(), kind, file, entry)),
    );
    keys.into_iter()
        .filter_map(|key| {
            let had = before.get(&key);
            let (route, kind, file, entry) = key;
            let has = is.get(&(route.as_str(), kind, file, entry)).copied();
            (had.map(|(_, v)| *v) != has).then(|| ReleaseChange {
                kind: kind.to_owned(),
                file: file.to_owned(),
                entry: entry.to_owned(),
                versions: [had.map(|(_, v)| (*v).to_owned()), has.map(str::to_owned)],
                releases: [
                    had.and_then(|(r, _)| a.name(r, kind)),
                    has.and_then(|_| b.name(&route, kind)),
                ],
                route,
            })
        })
        .collect()
}

/// The routes of `s`.
fn routes_of(s: &State) -> BTreeSet<&str> {
    (s.objects.range((Kind::Route, String::new())..))
        .take_while(|((k, _), _)| *k == Kind::Route)
        .map(|((_, id), _)| id.as_str())
        .collect()
}

/// What the routes read otherwise in state `b` than in state `a`, with the
/// releases held on each side.
pub fn release_changes(states: [&State; 2], held: [&Releases; 2]) -> Vec<ReleaseChange> {
    let [a, b] = states;
    let (was, is) = (routes_of(a), routes_of(b));
    let moved = renamed_between(a, b);
    let landed: BTreeSet<&str> = moved.values().map(String::as_str).collect();
    let now = |r: &str| match moved.get(r) {
        Some(to) => Some(to.clone()),
        // (An id another route has now is no more this one's.)
        None => (is.contains(r) && !landed.contains(r)).then(|| r.to_owned()),
    };
    let there = |r: &str| match landed.contains(r) {
        true => true,
        false => is.contains(r) && was.contains(r) && !moved.contains_key(r),
    };
    changes_between(held[0], held[1], &now, &there)
}

/// The lists of `texts` (a bundle's), by revision; `None`: it carries none.
/// Refused: a list or a text of it that is not there or does not read.
pub(crate) fn carried(
    texts: &BTreeMap<String, String>,
) -> Result<Option<BTreeMap<String, String>>, SessionError> {
    let start = format!("{{\"format\":\"{INDEX_FORMAT}\"");
    let mut found = texts.values().filter(|t| t.starts_with(&start));
    let Some(text) = found.next() else {
        return Ok(None);
    };
    let bad = |why: &str| refused(format!("bundle: the routes' library releases: {why}"));
    if found.next().is_some() {
        return Err(bad("two lists of its revisions"));
    }
    let index: Index = serde_json::from_str(text).map_err(|e| bad(&e.to_string()))?;
    if index.version > VERSION {
        // (A newer program's: as if it carried none.)
        return Ok(None);
    }
    for h in index.revisions.values().filter(|h| *h != NONE) {
        let list = texts.get(h).ok_or_else(|| bad("a list is missing"))?;
        let list = parse(list).map_err(|e| bad(&e))?;
        if list.entries.iter().any(|e| !texts.contains_key(&e.text)) {
            return Err(bad("an entry's text is missing"));
        }
    }
    Ok(Some(index.revisions))
}

fn parse(text: &str) -> Result<List, String> {
    let list: List = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if list.format != LIST_FORMAT || list.version > VERSION {
        return Err(format!("not a list this program reads ({})", list.format));
    }
    Ok(list)
}

impl Session {
    /// The names of the releases the routes are pinned to, as a network's
    /// server knows them: kept with the revisions made from now on.
    pub fn set_release_names(&mut self, names: Names) {
        self.release_names = names;
    }

    /// `entries` with the names of the releases of their routes.
    fn releases_now(&self, entries: Vec<RouteEntry>, now: bool) -> Releases {
        let mut names = Names::new();
        for e in &entries {
            for r in &e.routes {
                if let Some(n) = self.release_names.get(r).and_then(|k| k.get(&e.kind)) {
                    (names.entry(r.clone()).or_default()).insert(e.kind.clone(), n.clone());
                }
            }
        }
        Releases {
            entries,
            names,
            now,
        }
    }

    /// Writes the list of revision `id`, made of the line worked on, in its
    /// step.
    pub(crate) fn write_releases(&self, tx: &dyn Store, id: &str) -> Result<(), SessionError> {
        let held = self.releases_now(self.route_library_entries(), false);
        let value = if held.entries.is_empty() {
            NONE.to_owned()
        } else {
            let mut texts = Vec::new();
            let entries = (held.entries.into_iter())
                .map(|e| {
                    let text = hash(&e.text);
                    texts.push((text.clone(), e.text));
                    Listed {
                        kind: e.kind,
                        file: e.file,
                        entry: e.entry,
                        version: e.version,
                        routes: e.routes,
                        text,
                    }
                })
                .collect();
            let list = List {
                format: LIST_FORMAT.into(),
                version: VERSION,
                entries,
                releases: held.names,
            };
            let list = serde_json::to_string(&list).expect("serialises");
            let h = hash(&list);
            texts.push((h.clone(), list));
            // (Each text once: two entries may share a file's text.)
            texts.sort();
            texts.dedup();
            Self::write_blobs(tx, &texts)?;
            h
        };
        tx.set_meta(&format!("{KEY}{id}"), &value)
    }

    /// The hash of revision `id`'s list ([`NONE`]); `None`: not kept.
    pub(crate) fn releases_hash(&self, id: &str) -> Result<Option<String>, SessionError> {
        let value = self.conn.meta(&format!("{KEY}{id}"))?;
        Ok(value.filter(|v| v == NONE || (v.len() == 64 && v.is_ascii())))
    }

    fn releases_list(&self, h: &str) -> Result<List, SessionError> {
        parse(&self.read_blob(h)?)
            .map_err(|e| SessionError::Store(format!("the library releases of a revision: {e}")))
    }

    /// Whether the routes of the line worked on hold other library releases
    /// than at revision `id`: a commit then has something to record, though
    /// no object changed. False when the revision does not keep them. (The
    /// entries' texts are not read.)
    pub(crate) fn releases_changed(&self, id: &str) -> Result<bool, SessionError> {
        let Some(h) = self.releases_hash(id)? else {
            return Ok(false);
        };
        let now = self.route_library_entries();
        if h == NONE {
            return Ok(!now.is_empty());
        }
        let then = self.releases_list(&h)?.entries;
        let then =
            per_route((then.iter()).map(|e| (&e.routes, [&e.kind, &e.file, &e.entry, &e.version])));
        let now =
            per_route((now.iter()).map(|e| (&e.routes, [&e.kind, &e.file, &e.entry, &e.version])));
        Ok(otherwise(&then, &now))
    }

    /// The library releases of their own that the routes held at revision
    /// `id` (its whole id); `None`: an older revision, which does not keep
    /// them.
    pub fn releases_of(&self, id: &str) -> Result<Option<Releases>, SessionError> {
        let Some(h) = self.releases_hash(id)? else {
            return Ok(None);
        };
        if h == NONE {
            return Ok(Some(Releases::default()));
        }
        let list = self.releases_list(&h)?;
        let entries = (list.entries.into_iter())
            .map(|e| {
                Ok(RouteEntry {
                    text: self.read_blob(&e.text)?,
                    kind: e.kind,
                    file: e.file,
                    entry: e.entry,
                    version: e.version,
                    routes: e.routes,
                })
            })
            .collect::<Result<_, SessionError>>()?;
        Ok(Some(Releases {
            entries,
            names: list.releases,
            now: false,
        }))
    }

    /// The library releases of their own that the routes of `side` hold; of
    /// a revision that does not keep them, those of the line worked on, now
    /// ([`Releases::now`]).
    pub fn releases_held(&self, side: HeldAt<'_>) -> Result<Releases, SessionError> {
        Ok(match side {
            HeldAt::Working => self.releases_now(self.route_library_entries(), false),
            HeldAt::Branch(name) => {
                let entries = crate::route_entries_of(self.line_objects_named(name)?);
                self.releases_now(entries, false)
            }
            HeldAt::Revision(name) => {
                let id = self.resolve_revision(name)?;
                match self.releases_of(&id)? {
                    Some(held) => held,
                    None => self.releases_now(self.route_library_entries(), true),
                }
            }
        })
    }

    /// What bringing in `theirs` (a revision; `base`: the one its changes
    /// count from) would change of the releases the line worked on holds,
    /// were they brought in: from the state's to the line's. `None`: not
    /// kept by one of the two.
    pub(crate) fn releases_not_brought(
        &self,
        after: &State,
        theirs: &str,
        base: Option<&str>,
    ) -> Result<Option<Vec<ReleaseChange>>, SessionError> {
        let Some(of_theirs) = self.releases_hash(theirs)? else {
            return Ok(None);
        };
        let base = match base {
            None => None,
            Some(b) => match self.releases_hash(b)? {
                Some(h) if h == of_theirs => return Ok(Some(Vec::new())),
                Some(_) => self.releases_of(b)?,
                None => return Ok(None),
            },
        };
        let Some(theirs) = self.releases_of(theirs)? else {
            return Ok(None);
        };
        let moved = self.routes_moved_to(after);
        let mut ours = self.releases_now(self.route_library_entries(), false);
        for e in &mut ours.entries {
            e.routes = (e.routes.iter())
                .filter_map(|r| moved.now(r).map(str::to_owned))
                .collect();
        }
        ours.names = (std::mem::take(&mut ours.names).into_iter())
            .filter_map(|(r, n)| Some((moved.now(&r)?.to_owned(), n)))
            .collect();
        let routes = routes_of(after);
        let there = |r: &str| routes.contains(r);
        let same = |r: &str| there(r).then(|| r.to_owned());
        let mut out = changes_between(&theirs, &ours, &same, &there);
        if let Some(base) = &base {
            // What the state itself did not change is not its to bring.
            let had = base.by_route();
            out.retain(|c| {
                let key = (&c.route[..], &c.kind[..], &c.file[..], &c.entry[..]);
                had.get(&key).copied() != c.versions[0].as_deref()
            });
        }
        Ok(Some(out))
    }

    /// The texts a bundle of `revisions` carries of the routes' library
    /// releases, into `texts`: none where no route held any.
    pub(crate) fn carry_releases<'a>(
        &self,
        revisions: impl Iterator<Item = &'a str>,
        texts: &mut BTreeMap<String, String>,
    ) -> Result<(), SessionError> {
        let mut of = BTreeMap::new();
        for id in revisions {
            if let Some(h) = self.releases_hash(id)? {
                of.insert(id.to_owned(), h);
            }
        }
        let lists: BTreeSet<&String> = of.values().filter(|h| *h != NONE).collect();
        if lists.is_empty() {
            return Ok(());
        }
        for h in lists {
            let text = self.read_blob(h)?;
            let list = parse(&text).map_err(SessionError::Store)?;
            for e in list.entries {
                if let std::collections::btree_map::Entry::Vacant(v) = texts.entry(e.text) {
                    let entry = self.read_blob(v.key())?;
                    v.insert(entry);
                }
            }
            texts.insert(h.clone(), text);
        }
        let index = Index {
            format: INDEX_FORMAT.into(),
            version: VERSION,
            revisions: of,
        };
        let index = serde_json::to_string(&index).expect("serialises");
        texts.insert(hash(&index), index);
        Ok(())
    }

    /// The lists `carried` of the revisions `new`, with them; one a
    /// revision has already stays.
    pub(crate) fn take_releases<'a>(
        tx: &dyn Store,
        carried: Option<&BTreeMap<String, String>>,
        new: impl Iterator<Item = &'a str>,
    ) -> Result<(), SessionError> {
        let Some(carried) = carried else {
            return Ok(());
        };
        for id in new {
            let key = format!("{KEY}{id}");
            if let Some(h) = carried.get(id)
                && tx.meta(&key)?.is_none()
            {
                tx.set_meta(&key, h)?;
            }
        }
        Ok(())
    }

    /// Reads the list of every revision of `ids`: how many keep one, and
    /// what does not read or is not what its hash says.
    pub(crate) fn check_releases<'a>(
        &self,
        ids: impl Iterator<Item = &'a str>,
    ) -> Result<(usize, Vec<String>), SessionError> {
        let (mut kept, mut problems) = (0, Vec::new());
        let mut seen: BTreeMap<String, Option<String>> = BTreeMap::new();
        for id in ids {
            let Some(h) = self.releases_hash(id)? else {
                continue;
            };
            kept += 1;
            if h == NONE {
                continue;
            }
            let bad = seen.entry(h.clone()).or_insert_with(|| {
                let whole = |h: &str| -> Result<String, String> {
                    let text = self.read_blob(h).map_err(|e| e.to_string())?;
                    match hash(&text) == h {
                        true => Ok(text),
                        false => Err(format!("text {} is damaged", crate::versions::short(h))),
                    }
                };
                let read = || -> Result<(), String> {
                    for e in parse(&whole(&h)?)?.entries {
                        whole(&e.text)?;
                    }
                    Ok(())
                };
                read().err()
            });
            if let Some(why) = bad {
                problems.push(format!(
                    "{}: the library releases its routes held: {why}",
                    crate::versions::short(id)
                ));
            }
        }
        Ok((kept, problems))
    }
}
