// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A route pinned to a library release whose entries its line lacks**
//! (2026-12-31): the line then reads its own entries for the route, and
//! nothing the route shows is of the release. The server finds it
//! (`ohl_store_pg::Network::pins_lost`) and says it in what there is: the
//! admin messages ([`crate::admin::PinRow::missing`]), and to who works on
//! the route a notice among its marks out of date
//! ([`crate::ServerMsg::OutOfDate`]) — no message of its own, an older app
//! shows the words as they are. The words are here, once for the server,
//! the apps and the command line.

use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "network")]
use ohl_session::shared::Notice;
use ohl_session::shared::Stale;

/// What the notice's words begin with.
const LOST: &str = "NOT CHECKED: library entries missing: ";

/// Who the notice is by: no user (a user's name is never empty).
const NOBODY: &str = "";

/// A library kind a route may pin, in words.
pub fn kind_words(kind: &str) -> &str {
    match kind {
        "cables" => "wires",
        "structures" => "structure types",
        "insulators" => "insulator assemblies",
        k => k,
    }
}

/// `lost` (kind → release) in words: "wires P1, structure types P3".
pub fn in_words(lost: &BTreeMap<String, String>) -> String {
    let each: Vec<String> = (lost.iter())
        .map(|(k, r)| format!("{} {r}", kind_words(k)))
        .collect();
    each.join(", ")
}

/// Route `route` in one line: "route R is pinned to P1, but its entries are
/// missing (wires)".
pub fn short(route: &str, lost: &BTreeMap<String, String>) -> String {
    let releases: BTreeSet<&str> = lost.values().map(String::as_str).collect();
    let kinds: Vec<&str> = lost.keys().map(|k| kind_words(k)).collect();
    format!(
        "route {route} is pinned to {}, but its entries are missing ({})",
        releases.into_iter().collect::<Vec<_>>().join(" and "),
        kinds.join(", ")
    )
}

/// The red note on route `route`: its short line, and under it `WHY`.
pub fn note(route: &str, lost: &BTreeMap<String, String>) -> String {
    format!("NOT CHECKED: {}\n{WHY}", short(route, lost))
}

/// The same from what [`taken_from`] gives ("wires P1").
pub fn note_told(route: &str, what: &str) -> String {
    format!(
        "NOT CHECKED: route {route} is pinned to a library release whose entries are missing \
         ({what})\n{WHY}"
    )
}

/// What is left out, why it can be unsafe and what makes it safe.
const WHY: &str = "Its sections and structures are read with the line's own library entries \
                       instead of those of the release: another wire or structure type can hang \
                       lower or carry less than what is shown, so no result of the route is \
                       checked. Put the entries back (OHL-Server › Libraries › Library pins… of \
                       the route, or ohl network library update-pins), then run its checks again.";

/// The notice among a route's marks.
#[cfg(feature = "network")]
pub(crate) fn notice(lost: &BTreeMap<String, String>) -> Notice {
    Notice {
        seq: 0,
        user: NOBODY.into(),
        what: format!("{LOST}{}", in_words(lost)),
    }
}

/// Of the marks `told` by a server, the routes whose entries are missing,
/// each with what is ("wires P1"): taken out of `told`, a route with no
/// other mark whole.
pub fn taken_from(told: &mut BTreeMap<String, Stale>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    told.retain(|route, s| {
        s.notices.retain(|n| {
            let lost = (n.what.strip_prefix(LOST)).filter(|_| n.user == NOBODY);
            if let Some(what) = lost {
                out.insert(route.clone(), what.to_owned());
            }
            lost.is_none()
        });
        s.count > 0
    });
    out
}
