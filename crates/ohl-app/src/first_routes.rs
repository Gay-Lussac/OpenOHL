// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Which routes a project opens on** (View › Working on; decided
//! 2026-12-16): this user's choice on this computer, every route chosen by
//! hand among them; else, in a large project ([`LARGE`]), the routes the
//! user edits (Editable routes, kept in the project), else the project's
//! first route — never all of them, whose solve takes long —, said in the
//! status bar with where to change it; a smaller project opens whole, as
//! before.
//!
//! For the window only ([`crate::model::Sources::first_routes`]): a
//! picture made from the command line and everything else that loads a
//! project without this user's view takes every route.

use std::collections::BTreeSet;

use ohl_line::Line;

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
}

/// Where the routes worked on are chosen.
pub const WHERE: &str = "View › Working on";

/// The routes `line` opens on, for a user whose view of it was `view` the
/// last time (none: never opened on this computer) and whose editable
/// routes kept in the project are `working_set` (none: none kept);
/// `first`: the program may choose ([`crate::model::Sources::first_routes`]).
pub fn opening(
    line: &Line,
    view: Option<&ViewPrefs>,
    working_set: Option<&BTreeSet<String>>,
    first: bool,
) -> Opening {
    let known = |ids: &mut dyn Iterator<Item = &String>| -> BTreeSet<String> {
        ids.filter(|r| line.routes.iter().any(|x| &x.id == *r))
            .cloned()
            .collect()
    };
    let chosen = |routes: BTreeSet<String>| {
        let every = routes.len() >= line.routes.len();
        Opening {
            routes: if every { BTreeSet::new() } else { routes },
            every,
            said: None,
        }
    };
    if let Some(v) = view {
        // (An older build's one route read too.)
        let routes = known(&mut v.work_routes.iter().chain(v.work_route.iter()));
        if !routes.is_empty() {
            return chosen(routes);
        }
        if v.every_route {
            return Opening {
                every: true,
                ..Opening::default()
            };
        }
    }
    let n = line.routes.len();
    if !first || line.sections.len() < LARGE || n < 2 {
        return Opening::default();
    }
    if let Some(set) = working_set {
        let routes = known(&mut set.iter());
        // (Every route in it: no working set, as it is read elsewhere.)
        if !routes.is_empty() && routes.len() < n {
            let list = routes.iter().cloned().collect::<Vec<_>>().join(", ");
            return Opening {
                said: Some(format!(
                    "Working on {} {list} of {n}, those you edit: {WHERE}",
                    if routes.len() == 1 { "route" } else { "routes" }
                )),
                routes,
                every: false,
            };
        }
    }
    // The first route with wires on it.
    let (sections, _) = line.wire_routes();
    let wired: BTreeSet<&String> = sections.values().flatten().collect();
    match line.routes.iter().find(|r| wired.contains(&r.id)) {
        Some(r) => Opening {
            routes: BTreeSet::from([r.id.clone()]),
            every: false,
            said: Some(format!("Working on route {} of {n}: {WHERE}", r.id)),
        },
        None => Opening::default(),
    }
}
