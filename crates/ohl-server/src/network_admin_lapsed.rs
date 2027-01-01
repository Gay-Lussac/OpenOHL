// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Rights that name something main does not have
//! ([`crate::admin::LapsedRight`]): an assignment on a deleted pylon, a
//! part of a route whose end is gone, a branch closed, the protection of a
//! route deleted. Listed with the rights the asker manages, so that they
//! are looked through and set anew; nothing is changed here.
//!
//! Expected cost: a look-up in memory for each assignment, when the rights
//! are asked for.

use std::collections::BTreeSet;

use ohl_session::rights::{Assignment, Scope, UserRights};
use ohl_session::versions::MAIN;
use ohl_session::{Kind, Session};

use super::{NetHost, nr};
use crate::admin::LapsedRight;

/// Every kind an assignment on one object may mean.
const KINDS: [Kind; 16] = [
    Kind::Route,
    Kind::Alignment,
    Kind::AlignmentPoint,
    Kind::Structure,
    Kind::Section,
    Kind::Jumper,
    Kind::Spacer,
    Kind::Meta,
    Kind::Report,
    Kind::Annotation,
    Kind::PointCloud,
    Kind::Surface,
    Kind::System,
    Kind::Circuit,
    Kind::StructureGroup,
    Kind::CircuitStart,
];

impl NetHost {
    /// Those of `assignments` and of the routes' settings, all of them
    /// `me`'s to manage, that name something main does not have. Who may
    /// not see all of a line is told the same of what is not there and of
    /// what they may not see.
    pub(super) fn lapsed(
        &mut self,
        me: &UserRights,
        assignments: &[Assignment],
        network_admin: bool,
    ) -> Vec<LapsedRight> {
        // The parts of a route that cannot be followed: both ends there, not
        // both on the route.
        let loose: BTreeSet<i64> = (assignments.iter())
            .filter(|a| {
                a.scope.is_part()
                    && nr::part_key(&a.scope).is_some_and(|k| self.part_members(&k).is_none())
            })
            .map(|a| a.id)
            .collect();
        let mut out: Vec<LapsedRight> = (assignments.iter())
            .filter_map(|a| {
                let ends = || {
                    loose.contains(&a.id).then(|| {
                        let s = &a.scope;
                        let end = |e: &Option<String>| e.clone().unwrap_or_default();
                        let what = format!(
                            "structures {} and {} are not both on route {}",
                            end(&s.from_structure),
                            end(&s.to_structure),
                            end(&s.route)
                        );
                        (what, true)
                    })
                };
                let (what, whole) = self.gone(me, network_admin, &a.scope).or_else(ends)?;
                // (A deny whose part cannot be followed hides the route.)
                let covers = match (a.deny, whole) {
                    (true, true) => "this deny covers the whole route",
                    (true, false) => "this deny covers nothing",
                    (false, _) => "this role covers nothing",
                };
                Some(LapsedRight {
                    assignment: Some(a.id),
                    line: a.scope.line.clone().unwrap_or_default(),
                    route: None,
                    words: format!("{what}: {covers}"),
                    open: a.deny && !whole,
                })
            })
            .collect();
        for (route, s) in &self.rights.routes {
            let on_route = Scope {
                route: Some(route.clone()),
                ..Scope::line(&s.line)
            };
            if !network_admin && !me.manages(&on_route) {
                continue;
            }
            if let Some((what, _)) = self.gone(me, network_admin, &on_route) {
                let mut set: Vec<String> = Vec::new();
                if s.guarded() {
                    set.push(format!("set as {}", s.guard_word()));
                }
                if let Some(g) = &s.owner_group {
                    set.push(format!("owner group {g}"));
                }
                if set.is_empty() {
                    continue;
                }
                out.push(LapsedRight {
                    assignment: None,
                    line: s.line.clone(),
                    route: Some(route.clone()),
                    words: format!("{what}: {} guards nothing", set.join(", ")),
                    open: s.guarded(),
                });
            }
        }
        out
    }

    /// What `scope` names that main does not have, in words, and whether a
    /// deny on it covers its whole route instead of nothing. A scope naming
    /// no single thing: none.
    fn gone(&self, me: &UserRights, network_admin: bool, scope: &Scope) -> Option<(String, bool)> {
        let Some(line) = &scope.line else {
            // On whichever line has it.
            let any = |kinds: &[Kind], id: &str| {
                (self.models.values()).any(|m| kinds.iter().any(|k| has(&m.session, *k, id)))
            };
            let none = |what: &str, id: &str| Some((format!("no line has {what} {id}"), false));
            return match (&scope.route, &scope.object) {
                _ if !network_admin || scope.branch.is_some() => None,
                (Some(r), _) if !any(&[Kind::Route], r) => none("a route", r),
                (_, Some(o)) if !any(&KINDS, o) => none("an object", o),
                _ => None,
            };
        };
        let Some(m) = self.models.get(line) else {
            return Some((format!("there is no line {line}"), false));
        };
        let s = &m.session;
        if let Some(b) = &scope.branch {
            // (What a branch adds is not on main: only the branch is looked
            // for.)
            return (!s.is_line(b)).then(|| (format!("line {line} has no branch {b}"), false));
        }
        if let (Some(kind), Some(file)) = (&scope.library_kind, &scope.library_file) {
            let id = format!("{kind}/{file}");
            return (!has(s, Kind::Library, &id)).then(|| {
                (
                    format!("line {line} has no library file {kind}/{file}"),
                    false,
                )
            });
        }
        let all = network_admin || me.sees_whole_line(line);
        let seen = |k: Kind, id: &str| {
            has(s, k, id) && (all || nr::sees(me, line, k, id, m.places.get(k, id)))
        };
        let words = |what: String| match all {
            true => format!("line {line} has no {what}"),
            false => format!("line {line} has no {what}, or you may not see it"),
        };
        if let Some(r) = scope.route.as_deref().filter(|r| !seen(Kind::Route, r)) {
            return Some((words(format!("route {r}")), false));
        }
        if let Some(o) = &scope.object {
            let of = scope.kind.as_deref().and_then(|k| Kind::parse(k).ok());
            let there = match of {
                Some(k) => seen(k, o),
                None => KINDS.iter().any(|k| seen(*k, o)),
            };
            let what = of.map_or("object", |k| k.as_str());
            return (!there).then(|| (words(format!("{} {o}", what.replace('_', " "))), false));
        }
        for end in [&scope.from_structure, &scope.to_structure]
            .into_iter()
            .flatten()
        {
            if !seen(Kind::Structure, end) {
                return Some((words(format!("structure {end}, an end of the part")), true));
            }
        }
        None
    }
}

/// Whether main of `s` has object `kind`/`id`.
fn has(s: &Session, kind: Kind, id: &str) -> bool {
    s.line_object_value(MAIN, kind, id).is_some()
}
