// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Routes pinned to a library release whose entries are missing**
//! (2026-12-31): on a network a route can be read with the line's own
//! library although it is pinned to another release. The server tells it
//! among the routes' marks ([`ohl_server::lost_entries`]); here it is NOT
//! CHECKED — on the Routes table, in Versions › Working on… and first in
//! the result of every check that covers such a route.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ohl_server::lost_entries::{note_told, taken_from};

use crate::model::Model;

/// Route → what is missing ("wires P1").
pub type LostEntries = Arc<BTreeMap<String, String>>;

impl Model {
    /// Reads which routes lack entries, as the server told it last (a
    /// project of one's own: none). Returns the notes on those that did
    /// not before.
    pub(crate) fn read_lost_entries(&mut self) -> Vec<String> {
        let lost = self.session().map_or_else(BTreeMap::new, |s| {
            taken_from(&mut ohl_server::client::out_of_date(s))
        });
        let new = (lost.iter())
            .filter(|(r, what)| self.lost_entries.get(*r) != Some(what))
            .map(|(r, what)| note_told(r, what))
            .collect();
        self.lost_entries = lost.into();
        new
    }

    /// The red notes on the routes whose entries are missing, of those with
    /// a section of `checked` (none: every route).
    pub(crate) fn lost_entries_notes(&self, checked: Option<&BTreeSet<String>>) -> Vec<String> {
        if self.lost_entries.is_empty() {
            return Vec::new();
        }
        let of = self.routes_of();
        let on: Option<BTreeSet<&String>> = checked.map(|c| {
            (c.iter())
                .flat_map(|s| of.sections.get(s).into_iter().flatten())
                .collect()
        });
        (self.lost_entries.iter())
            .filter(|(r, _)| on.as_ref().is_none_or(|on| on.contains(r)))
            .map(|(r, what)| note_told(r, what))
            .collect()
    }

    /// The same for a check's list of what it did not check
    /// ([`ohl_clearance::NotChecked`], which puts NOT CHECKED before each).
    pub(crate) fn lost_entries_in(&self, gone: &mut ohl_clearance::NotChecked) {
        for n in self.lost_entries_notes(None) {
            gone.other(n.trim_start_matches("NOT CHECKED: "));
        }
    }
}
