// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Which routes a project opens on** (Versions › Working on…; decided
//! 2026-12-16): this user's choice on this computer, every route chosen by
//! hand among them; else, in a large project ([`LARGE`]), the routes the
//! user edits (the working set, kept in the project), else the project's
//! first route — never all of them, whose solve takes long —, said in the
//! status bar with where to change it; a smaller project opens whole, as
//! before. Since 2026-12-17 a tick means calculated and edited
//! ([`crate::branch_ticks`]): a working set kept in the project is opened
//! with whatever the project's size, and goes before this computer's
//! choice when it was set elsewhere since
//! ([`crate::model::ViewPrefs::working_set_seen`]); each branch has its
//! own ticks, a branch over routes never ticked the routes it covers.
//!
//! For the window only ([`crate::model::Sources::first_routes`]): a
//! picture made from the command line and everything else that loads a
//! project without this user's view takes every route.

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::Line;

use crate::branch_ticks::{Ticks, route_ids};
use crate::model::ViewPrefs;

/// From how many sections a project is large: not opened on every route
/// unless the user chose so. Measured (docs/development/performance.md,
/// "Only the routes worked on calculated"): solving the first weather case
/// of a whole network takes about 1 ms of time (6 ms of processor time) per
/// section, so a project of this size some 2 to 3 s, longer on a slower
/// computer, and every edit a part of it again — the most to wait for what
/// may not be looked at.
pub const LARGE: usize = 2000;

/// The routes a project opens on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opening {
    /// The routes worked on (empty: every route).
    pub routes: BTreeSet<String>,
    /// Every route, chosen by hand.
    pub every: bool,
    /// Chosen by the program: said so in the status bar, with where to
    /// change it.
    pub said: Option<String>,
    /// Ticked in Versions › Working on…: the routes edited too
    /// ([`Ticks::edit`]).
    pub edit: bool,
    /// The ticks kept of every branch.
    pub branches: BTreeMap<String, Ticks>,
}

/// The branch a project opens on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnBranch {
    /// Its name.
    pub name: String,
    /// The routes each branch over routes of the project covers, by name.
    pub over_routes: BTreeMap<String, BTreeSet<String>>,
}

/// Where the routes worked on are chosen.
pub const WHERE: &str = "Versions › Working on…";

/// The status bar's words for routes the program chose: "Working on route
/// A of 12, those you edit: Versions › Working on…" (`which`: after the count).
pub fn said(routes: &BTreeSet<String>, of: usize, which: &str) -> String {
    format!(
        "Working on {} {} of {of}{which}: {WHERE}",
        if routes.len() == 1 { "route" } else { "routes" },
        named(routes)
    )
}

/// "A, B, C, D and 3 more".
pub fn named(routes: &BTreeSet<String>) -> String {
    /// The most routes named.
    const NAMED: usize = 4;
    let mut list = routes
        .iter()
        .take(NAMED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if routes.len() > NAMED {
        list.push_str(&format!(" and {} more", routes.len() - NAMED));
    }
    list
}

/// The routes `line` opens on, on branch `branch` (none: a line file), for
/// a user whose view of it was `view` the last time (none: never opened on
/// this computer) and whose editable routes kept in the project are
/// `working_set` (none: none kept); `first`: the program may choose
/// ([`crate::model::Sources::first_routes`]).
pub fn opening(
    line: &Line,
    branch: Option<&OnBranch>,
    view: Option<&ViewPrefs>,
    working_set: Option<&BTreeSet<String>>,
    first: bool,
) -> Opening {
    let all = route_ids(line);
    let n = all.len();
    let mut branches = view.map(|v| v.branch_ticks.clone()).unwrap_or_default();
    // A working set set elsewhere since goes before what this computer
    // kept for the branches it is the working set of (the branches over
    // routes have their own).
    let elsewhere = view
        .and_then(|v| v.working_set_seen.as_ref())
        .is_some_and(|seen| seen.routes.as_ref() != working_set);
    let covered = branch.and_then(|b| b.over_routes.get(&b.name));
    if elsewhere {
        branches
            .retain(|name, t| !t.edit || branch.is_some_and(|b| b.over_routes.contains_key(name)));
        if let Some(b) = branch.filter(|_| covered.is_none()) {
            branches.remove(&b.name);
            if let Some(w) = working_set {
                branches.insert(b.name.clone(), Ticks::of(w, &all, true));
            }
        }
    }
    let chosen = |ticks: Ticks, branches| {
        let t = Ticks::of(&ticks.among(&all), &all, ticks.edit);
        Opening {
            routes: t.routes,
            every: t.every,
            said: None,
            edit: t.edit,
            branches,
        }
    };
    let has = |t: &Ticks| !t.among(&all).is_empty();
    // This computer's choice for the branch…
    if let Some(t) = branch.and_then(|b| branches.get(&b.name)).cloned()
        && has(&t)
    {
        return chosen(t, branches);
    }
    // …or as an older build kept it, for the whole project: one or more
    // routes calculated, or every one.
    if let Some(v) = view.filter(|_| !elsewhere || covered.is_some()) {
        let routes: BTreeSet<String> = v
            .work_routes
            .iter()
            .chain(v.work_route.iter())
            .cloned()
            .collect();
        let t = Ticks {
            routes,
            every: false,
            edit: false,
        };
        if has(&t) {
            return chosen(t, branches);
        }
        if v.every_route {
            return Opening {
                every: true,
                branches,
                ..Opening::default()
            };
        }
    }
    let none = |branches| Opening {
        branches,
        ..Opening::default()
    };
    if !first || n < 2 {
        return none(branches);
    }
    let some = |set: &BTreeSet<String>| -> Option<BTreeSet<String>> {
        let known: BTreeSet<String> = set.intersection(&all).cloned().collect();
        // (Every route in it: no working set, as it is read elsewhere.)
        (!known.is_empty() && known.len() < n).then_some(known)
    };
    let large = line.sections.len() >= LARGE;
    if let Some(b) = branch
        && let Some(routes) = covered.filter(|_| large).and_then(some)
    {
        return Opening {
            said: Some(said(
                &routes,
                n,
                &format!(", those branch {} covers", b.name),
            )),
            routes,
            branches,
            ..Opening::default()
        };
    }
    if let Some(routes) = working_set.filter(|_| covered.is_none()).and_then(some) {
        return Opening {
            said: Some(said(&routes, n, ", those you edit")),
            routes,
            edit: true,
            branches,
            ..Opening::default()
        };
    }
    if !large {
        return none(branches);
    }
    // The first route with wires on it.
    let (sections, _) = line.wire_routes();
    let wired: BTreeSet<&String> = sections.values().flatten().collect();
    match line.routes.iter().find(|r| wired.contains(&r.id)) {
        Some(r) => {
            let routes = BTreeSet::from([r.id.clone()]);
            Opening {
                said: Some(said(&routes, n, "")),
                routes,
                branches,
                ..Opening::default()
            }
        }
        None => none(branches),
    }
}
