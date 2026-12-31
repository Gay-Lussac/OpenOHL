// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The library releases of their own that routes hold
//! ([`crate::country::RouteEntry`]), when a state is brought back: a revert,
//! a branch rolled back, a merge or a bundle. No revision keeps them, so they
//! stay as the branch holds them, and that is said. A route that comes back
//! and has none any more, though it held some once, is NOT CHECKED: it is
//! read with the model's own libraries.

use std::collections::{BTreeMap, BTreeSet};

use crate::versions::{MAIN, State};
use crate::{Applied, Command, Kind, Object, Session, SessionError, country};

/// Routes named in a note; the others are counted.
const NAMED: usize = 12;

/// What is said of the routes' library releases when a state is brought back.
#[derive(Debug, Default)]
pub(crate) struct Said {
    /// Routes of the state that hold releases of their own: they stay.
    stay: Vec<String>,
    /// Routes that come back without those they held once.
    back: Vec<String>,
    /// The kinds of library they held.
    kinds: BTreeSet<String>,
}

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
fn kind_words(kind: &str) -> &str {
    match kind {
        "cables" => "wires",
        "structures" => "structure types",
        "insulators" => "insulators",
        other => other,
    }
}

impl Said {
    /// Only what is not checked: for a merge that leaves the libraries alone.
    pub(crate) fn not_checked(mut self) -> Self {
        self.stay.clear();
        self
    }

    /// The releases that stay.
    fn stay_note(&self) -> Option<String> {
        let holds = match self.stay.len() {
            0 => return None,
            1 => "holds",
            _ => "hold",
        };
        Some(format!(
            "The library releases of their own that {} {holds} stay as they are now: a revision \
             does not keep them",
            named(&self.stay)
        ))
    }

    /// The routes back without theirs: a short line, the rest under it.
    fn back_note(&self) -> Option<String> {
        let kinds: Vec<&str> = self.kinds.iter().map(|k| kind_words(k)).collect();
        let kinds = kinds.join(", ");
        let long = |which: &str| {
            format!(
                "The releases of {which} were taken off it, or dropped while it was not there, \
                 and no revision keeps them. It is read with the model's own libraries now: with a \
                 lighter wire or a weaker type than its own, its sags, tensions and loads can \
                 come out too low. Choose its releases again (OHL-Server, Library pins of a \
                 route), then check it again."
            )
        };
        Some(match &self.back[..] {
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

    /// The notes of a merge's plan.
    pub(crate) fn notes(&self) -> impl Iterator<Item = String> {
        self.back_note().into_iter().chain(self.stay_note())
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
    /// worked on becomes `after`.
    pub(crate) fn releases_said(&self, after: &State) -> Result<Said, SessionError> {
        let entries = self.route_library_entries();
        let holds: BTreeSet<&str> = (entries.iter())
            .flat_map(|e| e.routes.iter().map(String::as_str))
            .collect();
        let from = (Kind::Route, String::new());
        let mut said = Said::default();
        let mut back = BTreeSet::new();
        for (key, _) in after.objects.range(from..) {
            if key.0 != Kind::Route {
                break;
            }
            if holds.contains(key.1.as_str()) {
                said.stay.push(key.1.clone());
            } else if !self.objects.contains_key(key) {
                back.insert(key.1.clone());
            }
        }
        if !back.is_empty() {
            let once = self.releases_once_held(&back)?;
            said.kinds = once.values().flatten().cloned().collect();
            said.back = once.into_keys().collect();
        }
        Ok(said)
    }

    /// The notes on the routes' library releases when the line worked on
    /// becomes `after` (a revert's plan; [`crate::versions::MergePlan::notes`]
    /// has a merge's).
    pub fn releases_notes(&self, after: &State) -> Result<Vec<String>, SessionError> {
        Ok(self.releases_said(after)?.notes().collect())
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
        &self,
        user: &str,
        applied: &mut Applied,
        note: &str,
        said: &Said,
    ) -> Result<(), SessionError> {
        self.conn
            .set_entry_note(applied.seq, &said.log_note(note))?;
        if !said.back.is_empty() && self.current == MAIN {
            let why = "back without the library releases it once held";
            let marks = (said.back.iter())
                .map(|r| (r.clone(), why.to_owned()))
                .collect();
            Self::write_stale(&*self.conn, applied.seq, user, &marks)?;
        }
        let all: Vec<String> = (said.notes()).chain(applied.notice.take()).collect();
        applied.notice = (!all.is_empty()).then(|| all.join("\n"));
        Ok(())
    }

    /// What the last [`Session::roll_back_line`] had to say, of whichever
    /// branch ([`Applied::notice`] of the branch rolled back).
    pub fn said_of_roll_back(&self) -> Option<&str> {
        self.roll_back_said.as_deref()
    }
}
