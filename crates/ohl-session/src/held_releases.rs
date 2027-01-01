// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The library releases of their own that routes hold
//! ([`crate::country::RouteEntry`]), when a state is brought back: a revert,
//! a branch rolled back, a merge or a bundle. They stay as the branch holds
//! them (the pins say which, not the state); what the revision held
//! otherwise ([`crate::revision_releases`]) is named, and of an older
//! revision, which does not keep them, that they stay. A route that comes
//! back and has none any more, though it held some then (of an older
//! revision: once), is NOT CHECKED: it is read with the model's own
//! libraries.
//!
//! What is said names routes, library entries and releases: whoever tells it
//! to somebody who may not see them all tells [`Told::for_who`].

use std::collections::{BTreeMap, BTreeSet};

use crate::revision_releases::ReleaseChange;
use crate::routes_moved::Unsure;
use crate::versions::{MAIN, State};
use crate::{Applied, Command, Kind, Object, Session, SessionError, country};

/// Routes named in a note; the others are counted.
const NAMED: usize = 12;

/// The revisions a state brought back is of.
#[derive(Debug, Clone, Default)]
pub(crate) struct Brought {
    /// The revision (none: not known).
    theirs: Option<String>,
    /// The one its changes count from (none: the whole state is brought).
    base: Option<String>,
}

impl Brought {
    /// The whole state of revision `theirs`.
    pub(crate) fn state(theirs: &str) -> Self {
        Self::since(theirs, None)
    }

    /// What revision `theirs` changed since `base`.
    pub(crate) fn since(theirs: &str, base: Option<&str>) -> Self {
        Self {
            theirs: Some(theirs.to_owned()),
            base: base.map(str::to_owned),
        }
    }
}

/// In place of a route not told.
const A_ROUTE: &str = "(not shown to you)";
/// In place of a library kind not told.
const A_KIND: &str = "a library not shown to you";

/// What whoever is told of it may see.
pub struct Sees<'a> {
    /// A route, by its id (also one that is not there any more).
    pub route: &'a dyn Fn(&str) -> bool,
    /// Something of a library kind.
    pub kind: &'a dyn Fn(&str) -> bool,
    /// A library entry: its kind, file and id.
    pub entry: &'a dyn Fn(&str, &str, &str) -> bool,
}

/// What the last state brought back had to say ([`Applied::notice`]), to be
/// told by what who asked may see.
#[derive(Debug, Clone)]
pub struct Told {
    said: Said,
    /// Not of the library releases.
    rest: Option<String>,
}

impl Told {
    /// What is said of the library releases, without the routes and library
    /// entries not seen: these are counted.
    pub fn for_who(&self, sees: &Sees<'_>) -> Option<String> {
        let (said, more) = self.said.seen(sees);
        let mut all: Vec<String> = said.notes().collect();
        if more > 0 {
            all.push(format!(
                "{more} more, not shown to you: of routes or library entries you may not see. \
                 What is said of them is in the log"
            ));
        }
        (!all.is_empty()).then(|| all.join("\n"))
    }

    /// What else was said, of the other routes.
    pub fn rest(&self) -> Option<&str> {
        self.rest.as_deref()
    }

    /// All of it, as [`Applied::notice`] has it.
    pub fn whole(&self) -> Option<String> {
        let all: Vec<String> = (self.said.notes()).chain(self.rest.clone()).collect();
        (!all.is_empty()).then(|| all.join("\n"))
    }
}

/// What is said of the routes' library releases when a state is brought back.
#[derive(Debug, Clone, Default)]
pub(crate) struct Said {
    /// What the state held otherwise, from it to the line's, as it keeps
    /// them; `None`: it does not.
    other: Option<Vec<ReleaseChange>>,
    /// Routes of the state that hold releases of their own: they stay.
    stay: Vec<String>,
    /// Routes that come back without those they held once, with the kinds
    /// of library.
    back: BTreeMap<String, BTreeSet<String>>,
    /// Routes that come as new ones under the id of one deleted, whose
    /// releases they do not take, with the kinds of library.
    new: BTreeMap<String, BTreeSet<String>>,
    /// Routes of which it is not certain whether they are one that went,
    /// under another id.
    unsure: BTreeMap<String, Unsure>,
}

/// Route `to`, of which it is not certain whether it is one of `u`: in one
/// line.
pub(crate) fn unsure_short(to: &str, u: &Unsure) -> String {
    let ids: Vec<String> = u.0.iter().cloned().collect();
    let kinds: Vec<&str> = u.1.iter().map(|k| kind_words(k)).collect();
    let (which, whose) = match &ids[..] {
        [one] => (format!("route {one}"), "its"),
        _ => (format!("one of {}", named(&ids)), "their"),
    };
    format!(
        "NOT CHECKED: route {to} may be {which} under another id: {whose} library releases ({}) \
         are not taken over",
        kinds.join(", ")
    )
}

/// Why a route of [`Said::unsure`] is marked out of date.
pub(crate) const UNSURE: &str = "a new route, without the library releases of the one it may be";

/// `route A`, or `routes A, B and 3 more`.
fn named(routes: &[String]) -> String {
    let first = routes[..routes.len().min(NAMED)].join(", ");
    match routes.len() {
        1 => format!("route {first}"),
        n if n > NAMED => format!("routes {first} and {} more", n - NAMED),
        _ => format!("routes {first}"),
    }
}

/// A library kind in words.
pub(crate) fn kind_words(kind: &str) -> &str {
    match kind {
        "cables" => "wires",
        "structures" => "structure types",
        "insulators" => "insulators",
        other => other,
    }
}

impl Said {
    /// What is said as `sees` may know it, and how much more there is.
    fn seen(&self, sees: &Sees<'_>) -> (Self, usize) {
        let mut more = 0;
        let mut route = |r: &str| {
            let seen = (sees.route)(r);
            more += usize::from(!seen);
            seen
        };
        let kinds = |of: &BTreeSet<String>| -> BTreeSet<String> {
            (of.iter())
                .map(|k| match (sees.kind)(k) {
                    true => k.clone(),
                    false => A_KIND.to_owned(),
                })
                .collect()
        };
        let by_route = |of: &BTreeMap<String, BTreeSet<String>>,
                        route: &mut dyn FnMut(&str) -> bool|
         -> BTreeMap<String, BTreeSet<String>> {
            (of.iter())
                .filter(|(r, _)| route(r))
                .map(|(r, k)| (r.clone(), kinds(k)))
                .collect()
        };
        let stay = match &self.other {
            // (Not told then.)
            Some(_) => Vec::new(),
            None => (self.stay.iter()).filter(|r| route(r)).cloned().collect(),
        };
        let back = by_route(&self.back, &mut route);
        let new = by_route(&self.new, &mut route);
        let unsure = (self.unsure.iter())
            .filter(|(to, _)| route(to))
            .map(|(to, (ids, of))| {
                let ids = (ids.iter())
                    .map(|r| match (sees.route)(r) {
                        true => r.clone(),
                        false => A_ROUTE.to_owned(),
                    })
                    .collect();
                (to.clone(), (ids, kinds(of)))
            })
            .collect();
        let other = self.other.as_ref().map(|all| {
            let seen: Vec<ReleaseChange> = (all.iter())
                .filter(|c| {
                    (sees.route)(&c.route)
                        && (sees.kind)(&c.kind)
                        && (sees.entry)(&c.kind, &c.file, &c.entry)
                })
                .cloned()
                .collect();
            more += all.len() - seen.len();
            seen
        });
        let said = Self {
            other,
            stay,
            back,
            new,
            unsure,
        };
        (said, more)
    }

    /// For a merge that leaves the libraries alone: what is not checked, and
    /// what is known to differ.
    pub(crate) fn of_objects_only(mut self) -> Self {
        self.stay.clear();
        self
    }

    /// The releases that stay.
    fn stay_note(&self) -> Option<String> {
        let hold = |routes: &[String]| match routes.len() {
            1 => format!("{} holds", named(routes)),
            _ => format!("{} hold", named(routes)),
        };
        let Some(other) = &self.other else {
            return (!self.stay.is_empty()).then(|| {
                format!(
                    "The library releases of their own that {} stay as they are now: that \
                     revision, of an older program, does not keep them",
                    hold(&self.stay)
                )
            });
        };
        let routes: BTreeSet<&String> = other.iter().map(|c| &c.route).collect();
        let routes: Vec<String> = routes.into_iter().cloned().collect();
        if routes.is_empty() {
            return None;
        }
        let mut each: Vec<String> = (other.iter().take(NAMED))
            .map(ToString::to_string)
            .collect();
        if other.len() > NAMED {
            each.push(format!("{} more", other.len() - NAMED));
        }
        Some(format!(
            "The library releases of their own that {} stay as they are now, not as what is \
             brought in had them\nThe pins say which release a route reads, not a state brought \
             in. From what it had to what is held now: {}.",
            hold(&routes),
            each.join("; ")
        ))
    }

    /// The routes back without theirs: a short line, the rest under it.
    fn back_note(&self) -> Option<String> {
        let kinds: BTreeSet<&str> = self
            .back
            .values()
            .flatten()
            .map(|k| kind_words(k))
            .collect();
        let kinds: Vec<&str> = kinds.into_iter().collect();
        let kinds = kinds.join(", ");
        let routes: Vec<String> = self.back.keys().cloned().collect();
        let long = |which: &str| {
            format!(
                "The releases of {which} were taken off it, or dropped while it was not there, \
                 and a state brought back does not bring them. It is read with the model's own \
                 libraries now: with a lighter wire or a weaker type than its own, its sags, \
                 tensions and loads can come out too low. Choose its releases again (OHL-Server, \
                 Library pins of a route), then check it again."
            )
        };
        Some(match &routes[..] {
            [] => return None,
            [one] => format!(
                "NOT CHECKED: route {one} is back without the library releases it once held \
                 ({kinds})\n{}",
                long(&format!("route {one}"))
            ),
            many => format!(
                "NOT CHECKED: {} routes are back without the library releases they once held \
                 ({kinds})\n{}: {}",
                many.len(),
                named(many),
                long("each")
            ),
        })
    }

    /// The new routes under an id that had some: a short line, the rest
    /// under it.
    fn new_note(&self) -> Option<String> {
        if self.new.is_empty() {
            return None;
        }
        let ids: Vec<String> = self.new.keys().cloned().collect();
        let kinds: BTreeSet<&str> = self.new.values().flatten().map(|k| kind_words(k)).collect();
        let kinds: Vec<&str> = kinds.into_iter().collect();
        let (short, comes) = match &ids[..] {
            [one] => (format!("route {one}"), "comes as a new route"),
            many => (format!("{} routes", many.len()), "come as new routes"),
        };
        Some(format!(
            "NOT CHECKED: {short} {comes}, without the library releases of a deleted one ({})\n\
             {}: this line kept releases for a deleted route of the same id. What is brought in \
             holds none for it, so it is taken for another route, and those releases go. It is \
             read with the model's own libraries: if it is the same route after all, with a \
             lighter wire or a weaker type than its own its sags, tensions and loads can come out \
             too low. Then choose its releases again (OHL-Server, Library pins of a route); check \
             it either way.",
            kinds.join(", "),
            named(&ids)
        ))
    }

    /// The routes that may be one that went: a short line each, the rest
    /// under it.
    fn unsure_notes(&self) -> impl Iterator<Item = String> {
        self.unsure.iter().map(|(to, u)| {
            format!(
                "{}\n{to} has alignments of what went, but its data changed too, or it has only \
                 some of them, or those of several routes: whether it is the same route is not \
                 certain, so it is taken for a new one. It is read with the model's own \
                 libraries: if it is the same route after all, with a lighter wire or a weaker \
                 type than its own its sags, tensions and loads can come out too low. Then choose \
                 its releases again (OHL-Server, Library pins of a route); check it either way.",
                unsure_short(to, u)
            )
        })
    }

    /// The notes of a merge's plan.
    pub(crate) fn notes(&self) -> impl Iterator<Item = String> {
        (self.back_note().into_iter())
            .chain(self.new_note())
            .chain(self.unsure_notes())
            .chain(self.stay_note())
    }

    /// The log entry's note: `note` and what is said, a line each in short.
    fn log_note(&self, note: &str) -> String {
        let mut out = note.to_owned();
        for n in self.notes() {
            out.push_str("; ");
            out.push_str(n.lines().next().unwrap_or_default());
        }
        out
    }
}

impl Session {
    /// What is to be said of the routes' library releases when the line
    /// worked on becomes `after`; `same`: of a merge, the routes it may
    /// bring that are those the line keeps releases for
    /// ([`Session::same_routes_of`]); `of`: the revisions it is of.
    pub(crate) fn releases_said(
        &self,
        after: &State,
        same: Option<&BTreeSet<String>>,
        of: &Brought,
    ) -> Result<Said, SessionError> {
        let entries = self.route_entries_kept();
        let mut holds: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for e in &entries {
            for r in &e.routes {
                holds.entry(r).or_default().insert(&e.kind);
            }
        }
        let mut moved = self.routes_moved_to(after);
        if let Some(same) = same {
            moved.only_certain(same);
        }
        let from = (Kind::Route, String::new());
        let mut said = Said {
            unsure: self.unsure_kinds(&moved),
            ..Said::default()
        };
        let mut back = BTreeSet::new();
        for (key, _) in after.objects.range(from..) {
            if key.0 != Kind::Route {
                break;
            }
            let id = key.1.as_str();
            let was = moved.before(id);
            let new = was.is_none() && same.is_some_and(|s| !s.contains(id));
            match (holds.get(was.unwrap_or(id)), was) {
                (Some(kinds), None) if new => {
                    let kinds = kinds.iter().map(|k| (*k).to_owned()).collect();
                    said.new.insert(key.1.clone(), kinds);
                }
                (Some(_), _) => said.stay.push(key.1.clone()),
                (None, None) if said.unsure.contains_key(id) => {}
                (None, None) => _ = back.insert(key.1.clone()),
                (None, Some(_)) => {}
            }
        }
        if let Some(theirs) = &of.theirs {
            said.other = self.releases_not_brought(after, theirs, of.base.as_deref())?;
        }
        if !back.is_empty() {
            // As the state held them; of an older one, as the log has them.
            let then = match &of.theirs {
                Some(theirs) => self.releases_of(theirs)?,
                None => None,
            };
            said.back = match then {
                None => self.releases_once_held(&back)?,
                Some(held) => {
                    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
                    for e in held.entries {
                        for r in e.routes.into_iter().filter(|r| back.contains(r)) {
                            out.entry(r).or_default().insert(e.kind.clone());
                        }
                    }
                    // (Said in red: not named once more.)
                    if let Some(other) = &mut said.other {
                        other.retain(|c| !out.contains_key(&c.route));
                    }
                    out
                }
            };
        }
        Ok(said)
    }

    /// The notes on the routes' library releases when the line worked on
    /// becomes `after` (a revert's plan; [`crate::versions::MergePlan::notes`]
    /// has a merge's): what revision `theirs` changed since `base`.
    pub fn releases_notes(
        &self,
        after: &State,
        theirs: &str,
        base: &str,
    ) -> Result<Vec<String>, SessionError> {
        let of = Brought::since(theirs, Some(base));
        Ok(self.releases_said(after, None, &of)?.notes().collect())
    }

    /// The entries of the routes' library releases the line worked on holds,
    /// as objects of a branch made now.
    pub(crate) fn held_releases(&self) -> Vec<((Kind, String), Object)> {
        let from = (Kind::Library, country::ROUTE_ENTRY_PREFIX.to_owned());
        (self.objects.range(from..))
            .take_while(|((k, id), _)| *k == Kind::Library && country::is_route_entry_id(id))
            .map(|(key, o)| {
                let mut o = o.clone();
                o.version = 1;
                (key.clone(), o)
            })
            .collect()
    }

    /// Those of `routes` that ever held library releases of their own, with
    /// the kinds of library, as the log has them.
    fn releases_once_held(
        &self,
        routes: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, BTreeSet<String>>, SessionError> {
        fn look(
            c: &Command,
            routes: &BTreeSet<String>,
            out: &mut BTreeMap<String, BTreeSet<String>>,
        ) {
            match c {
                Command::Batch { commands } => commands.iter().for_each(|c| look(c, routes, out)),
                Command::Put {
                    kind: Kind::Library,
                    id,
                    value,
                    ..
                } if country::is_route_entry_id(id) => {
                    let Some(e) = country::RouteEntry::of_value(value) else {
                        return;
                    };
                    for r in e.routes.into_iter().filter(|r| routes.contains(r)) {
                        out.entry(r).or_default().insert(e.kind.clone());
                    }
                }
                _ => {}
            }
        }
        let mut out = BTreeMap::new();
        for text in self.conn.commands_of("library_pins")? {
            let command: Command =
                serde_json::from_str(&text).map_err(|e| SessionError::Store(e.to_string()))?;
            look(&command, routes, &mut out);
        }
        Ok(out)
    }

    /// `said` with the command `applied` that brought a state back (in its
    /// unit): in its note after `note`, in its notice, and the routes not
    /// checked out of date (on the main branch).
    pub(crate) fn say_releases(
        &mut self,
        user: &str,
        applied: &mut Applied,
        note: &str,
        said: Said,
    ) -> Result<(), SessionError> {
        self.conn
            .set_entry_note(applied.seq, &said.log_note(note))?;
        let any = !(said.back.is_empty() && said.new.is_empty() && said.unsure.is_empty());
        if any && self.current == MAIN {
            let back = "back without the library releases it once held";
            let new = "a new route, without the library releases of a deleted one";
            let marks = (said.back.keys().map(|r| (r, back)))
                .chain(said.new.keys().map(|r| (r, new)))
                .chain(said.unsure.keys().map(|r| (r, UNSURE)))
                .map(|(r, why)| (r.clone(), why.to_owned()))
                .collect();
            Self::write_stale(&*self.conn, applied.seq, user, &marks)?;
        }
        let rest = applied.notice.take();
        let told = Told { said, rest };
        applied.notice = told.whole();
        self.told = Some(told);
        Ok(())
    }

    /// What the state brought back since [`Session::nothing_told`] had to
    /// say, of whichever branch.
    pub fn told(&self) -> Option<&Told> {
        self.told.as_ref()
    }

    /// Before a command of which [`Session::told`] is asked.
    pub fn nothing_told(&mut self) {
        self.told = None;
    }

    /// What the last [`Session::roll_back_line`] had to say, of whichever
    /// branch ([`Applied::notice`] of the branch rolled back).
    pub fn said_of_roll_back(&self) -> Option<&str> {
        self.roll_back_said.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Who may not see a route, a library kind or an entry is told of it as
    /// a number; what is not checked on a route seen stays said.
    #[test]
    fn what_is_said_names_only_what_is_seen() {
        let set = |of: &[&str]| of.iter().map(|x| (*x).to_owned()).collect::<BTreeSet<_>>();
        let change = |route: &str, kind: &str, entry: &str| ReleaseChange {
            route: route.into(),
            kind: kind.into(),
            file: "wires.ohlw".into(),
            entry: entry.into(),
            versions: [Some("aaaaaaaa1".into()), Some("bbbbbbbb2".into())],
            releases: [Some("P1".into()), Some("P2".into())],
        };
        let mut said = Said {
            other: Some(vec![
                change("A", "cables", "drake"),
                change("A", "cables", "secret"),
                change("A", "insulators", "string"),
                change("HID", "cables", "drake"),
            ]),
            stay: vec!["A".into(), "HID".into()],
            back: [("B".into(), set(&["cables", "insulators"]))].into(),
            new: [("HID".into(), set(&["cables"]))].into(),
            unsure: [("C".into(), (set(&["A", "HID"]), set(&["cables"])))].into(),
        };
        let sees = Sees {
            route: &|r| r != "HID",
            kind: &|k| k != "insulators",
            entry: &|_, _, e| e != "secret",
        };
        let told = |said: &Said| {
            let said = said.clone();
            Told { said, rest: None }.for_who(&sees).unwrap()
        };
        let text = told(&said);
        for hidden in ["HID", "secret", "string", "insulators"] {
            assert!(!text.contains(hidden), "{hidden}: {text}");
        }
        for seen in [
            "NOT CHECKED: route B is back without the library releases it once held (a library \
             not shown to you, wires)",
            "NOT CHECKED: route C may be one of routes (not shown to you), A under another id",
            "Route A: wire drake of file wires.ohlw, from version aaaaaaaa (release P1)",
            // Three changes and the new route.
            "4 more, not shown to you",
        ] {
            assert!(text.contains(seen), "{seen}: {text}");
        }
        // Of an older revision: the routes that keep theirs.
        said.other = None;
        let text = told(&said);
        assert!(
            text.contains("that route A holds stay as they are now"),
            "{text}"
        );
        assert!(
            text.contains("2 more, not shown to you") && !text.contains("HID"),
            "{text}"
        );
        // Nothing hidden: as the notice has it.
        let all = Sees {
            route: &|_| true,
            kind: &|_| true,
            entry: &|_, _, _| true,
        };
        let told = Told { said, rest: None };
        assert_eq!(told.for_who(&all), told.whole());
    }
}
