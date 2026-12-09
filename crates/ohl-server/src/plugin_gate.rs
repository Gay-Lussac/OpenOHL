// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin set a server enforces (2026-12-08, protocol 4; ROADMAP O17).
//!
//! Decision (2026-12-08): "Okay start with version check first before we
//! can install anything on the server. The server should not allow
//! someone with the wrong plugin or plugin versions".
//!
//! The server keeps, per project (a hosted project file) and per line (a
//! network), the plugins the project requires
//! ([`ohl_session::plugin_set::PluginSet`]: name, version, content hash),
//! proposed from what the project names when hosting starts or a line is
//! read ([`ohl_session::Session::named_plugins`]: a version the server
//! cannot take from a plugin it has stays "not set" until an admin sets
//! it), changed by admins only. A client reports the required plugins it
//! has (installed and allowed) at its join and again when asked; the
//! server compares:
//!
//! - **at a join**: a user who does not match is **refused**, the refusal
//!   listing each plugin (required version; theirs or "not installed")
//!   and what to do; the [`crate::ServerMsg::Plugins`] before it names
//!   the plugins, so a client joins again reporting them. A project's
//!   admin (a line's admin on a network) and a web client join
//!   **read-only** instead (an admin must be able to change the set; a
//!   browser computes nothing). A network connection following no line
//!   (OHL-Server, the admin app) is not checked at its join.
//! - **while connected**: when the set changes, everyone is checked again;
//!   whoever stops matching is made **read-only** (their edits refused,
//!   their copy kept, a banner saying why), never disconnected; they write
//!   again once they report a match.
//! - **an edit naming a plugin outside the set** (a structure type's
//!   `plugin:` capacity, a sheet template, a field preset) is refused for
//!   everyone: an admin adds the plugin (its one version) first — two
//!   versions of a plugin are never in use at once.
//!
//! Nothing here runs a plugin, and a client could report what it does not
//! have: the check keeps honest users computing with the same plugins; it
//! is not a defence against a modified program.

use serde::{Deserialize, Serialize};

use ohl_session::plugin_set::{
    PluginHave, PluginMismatch, PluginSet, RequiredPlugin, names_in_value,
};

use crate::Op;

/// The plugins one report may hold at most (a join's, a
/// [`crate::ClientMsg::Plugins`]).
pub const MAX_REPORTED: usize = 64;

/// The refused joins a server keeps for its admins (the newest).
pub const REFUSED_KEPT: usize = 100;

/// How a user matches the plugin set ([`crate::ServerMsg::Plugins`]).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginStatus {
    /// The line (a network's; none: the project hosted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The plugins required.
    pub required: Vec<RequiredPlugin>,
    /// What this user does not match (empty: they match).
    #[serde(default)]
    pub mismatches: Vec<PluginMismatch>,
    /// Read-only, with why (joined as an admin or a web client without
    /// matching, or the set changed under them); none: they may write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<String>,
}

impl PluginStatus {
    /// Whether the user matches.
    pub fn matches(&self) -> bool {
        self.mismatches.is_empty()
    }
}

/// A refused join kept for the admins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefusedRow {
    /// Who.
    pub user: String,
    /// When (UTC, `YYYY-MM-DD HH:MM:SS`).
    pub time: String,
    /// What did not match.
    pub mismatches: Vec<PluginMismatch>,
}

/// A required plugin as the admins see it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginRow {
    /// The entry.
    pub plugin: RequiredPlugin,
    /// What in the project names it (library files `kind/name`, settings
    /// `setting key`); empty: nothing names it now (an admin added it, or
    /// what named it was removed).
    pub named_by: Vec<String>,
}

/// The plugin set and who matches it, for admins (OHL-Design's People
/// page when hosting, OHL-Server's Plugins page, `ohl network plugins`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginSetView {
    /// The line (a network's; none: the project hosted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Each required plugin.
    pub plugins: Vec<PluginRow>,
    /// Plugins the project names that are not in the set (an edit
    /// naming them is refused until an admin adds them).
    #[serde(default)]
    pub named_outside: Vec<String>,
    /// Users connected now: (user, matching).
    #[serde(default)]
    pub connected: Vec<(String, bool)>,
    /// The joins refused for plugins, newest first.
    #[serde(default)]
    pub refused: Vec<RefusedRow>,
    /// What the change did (empty for a view).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub done: String,
}

/// An admin's change of a plugin set (or only a look at it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum PluginChange {
    /// Nothing changed: the set as it is.
    View,
    /// Requires `name` at `version` with content hash `hash` (in place of
    /// what was required of it).
    Require {
        /// The plugin.
        name: String,
        /// Its version.
        version: String,
        /// Its content hash, hex (64 characters).
        hash: String,
    },
    /// Requires plugin `name` as user `user` reported it when refused
    /// (OHL-Server's "Require theirs").
    RequireTheirs {
        /// The plugin.
        name: String,
        /// The user refused.
        user: String,
    },
    /// No longer requires `name`.
    Remove {
        /// The plugin.
        name: String,
    },
    /// Adds what the project names and the set lacks (version not set
    /// yet), then sets those not set from `have` (the host's plugins).
    Propose {
        /// The plugins of whoever proposes (the host; empty: none set).
        #[serde(default)]
        have: Vec<PluginHave>,
    },
}

impl PluginChange {
    /// Whether it changes nothing.
    pub fn is_view(&self) -> bool {
        matches!(self, PluginChange::View)
    }
}

/// Applies `change` by `by` to `set` (`refused`: the joins refused, for
/// "require theirs"; `named`: what the project names); returns what was
/// done.
pub(crate) fn apply_change(
    set: &mut PluginSet,
    change: &PluginChange,
    by: &str,
    refused: &[RefusedRow],
    named: &std::collections::BTreeMap<String, Vec<String>>,
) -> Result<String, String> {
    let check_name = |name: &str| {
        if name.is_empty()
            || name.len() > 64
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            Err(format!(
                "plugin name \"{name}\": use letters, digits, - _ ."
            ))
        } else {
            Ok(())
        }
    };
    match change {
        PluginChange::View => Ok(String::new()),
        PluginChange::Require {
            name,
            version,
            hash,
        } => {
            check_name(name)?;
            let version = version.trim();
            let hash = hash.trim().to_ascii_lowercase();
            if version.is_empty() || version.len() > 64 {
                return Err("give the plugin's version".into());
            }
            if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(
                    "give the plugin's content hash: 64 hex digits (as the Plugin manager or \
                     `ohl plugin hash` shows it)"
                        .into(),
                );
            }
            set.put(RequiredPlugin {
                name: name.clone(),
                version: version.to_owned(),
                hash: hash.clone(),
                by: by.to_owned(),
            });
            Ok(format!("{name} {version} required"))
        }
        PluginChange::RequireTheirs { name, user } => {
            let theirs = refused
                .iter()
                .filter(|r| r.user == *user)
                .flat_map(|r| &r.mismatches)
                .find(|m| m.required.name == *name)
                .and_then(|m| m.yours.clone())
                .ok_or_else(|| format!("{user} reported no {name} when refused"))?;
            set.put(RequiredPlugin {
                name: name.clone(),
                version: theirs.version.clone(),
                hash: theirs.hash,
                by: by.to_owned(),
            });
            Ok(format!(
                "{name} {} required (as {user} has it)",
                theirs.version
            ))
        }
        PluginChange::Remove { name } => {
            if set.remove(name) {
                Ok(format!("{name} no longer required"))
            } else {
                Err(format!("{name} is not in the plugin set"))
            }
        }
        PluginChange::Propose { have } => {
            let added = set.propose(named);
            let set_now = set.set_from(have, by);
            Ok(format!(
                "{} added from what the project names, {} set from the plugins given",
                added.len(),
                set_now.len()
            ))
        }
    }
}

/// The plugin names an edit carries (in any of its texts, as
/// [`ohl_session::Session::named_plugins`] finds them in a project).
pub(crate) fn names_in_op(op: &Op) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(v) = serde_json::to_value(op) {
        names_in_value(&v, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

/// The refusal of an edit naming a plugin outside `set`, if it does.
pub(crate) fn outside_set(op: &Op, set: &PluginSet) -> Option<String> {
    let outside: Vec<String> = names_in_op(op)
        .into_iter()
        .filter(|n| set.get(n).is_none())
        .collect();
    (!outside.is_empty()).then(|| {
        format!(
            "this edit names plugin {} that the project's plugin set does not require: ask an \
             admin to add {} (the one version everyone is to use) to the plugin set first",
            outside.join(", "),
            if outside.len() == 1 { "it" } else { "them" }
        )
    })
}

/// The refusal of an offline working set's bundle worked on with other
/// plugins than line `model`'s set (each required plugin must be among
/// those it records, and nothing else of that name), if it was. Only a
/// server on a network takes bundles back (feature `network`).
#[cfg(feature = "network")]
pub(crate) fn bundle_refusal(
    model: &str,
    set: &PluginSet,
    worked: &[PluginHave],
) -> Option<String> {
    let mut mismatches = Vec::new();
    for r in &set.plugins {
        let of: Vec<&PluginHave> = worked.iter().filter(|h| h.name == r.name).collect();
        let other = of
            .iter()
            .find(|h| !r.is_set() || h.version != r.version || h.hash != r.hash);
        match (of.is_empty(), other) {
            (true, _) => mismatches.push(PluginMismatch {
                required: r.clone(),
                yours: None,
            }),
            (false, Some(h)) => mismatches.push(PluginMismatch {
                required: r.clone(),
                yours: Some((*h).clone()),
            }),
            (false, None) => {}
        }
    }
    (!mismatches.is_empty()).then(|| {
        let list: Vec<String> = mismatches.iter().map(PluginMismatch::describe).collect();
        format!(
            "the offline working set was worked on with other plugins than line {model}'s plugin \
             set requires ({}): nothing applied — redo the work with the plugins required (File \
             › Plugins › Plugin manager) in a new offline working set, or ask an admin",
            list.join("; ")
        )
    })
}

/// Why a user is read-only for plugins.
pub(crate) fn read_only_text(mismatches: &[PluginMismatch]) -> String {
    let list: Vec<String> = mismatches.iter().map(PluginMismatch::describe).collect();
    format!(
        "read-only: your plugins do not match the plugin set ({}). Install that version in File \
         › Plugins › Plugin manager (and allow it there), or ask an admin; you write again once \
         they match.",
        list.join("; ")
    )
}

/// The status of `have` against `set`; `read_only` when it does not match
/// and the user stays connected.
pub(crate) fn status(model: Option<&str>, set: &PluginSet, have: &[PluginHave]) -> PluginStatus {
    let mismatches = set.check(have);
    PluginStatus {
        model: model.map(str::to_owned),
        required: set.plugins.clone(),
        read_only: (!mismatches.is_empty()).then(|| read_only_text(&mismatches)),
        mismatches,
    }
}

/// A refused join, timed now.
pub(crate) fn refused_row(user: &str, mismatches: Vec<PluginMismatch>) -> RefusedRow {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    let ymd = crate::ymd(days);
    RefusedRow {
        user: user.to_owned(),
        time: format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            ymd / 10_000,
            ymd / 100 % 100,
            ymd % 100,
            rest / 3600,
            rest / 60 % 60,
            rest % 60
        ),
        mismatches,
    }
}

/// Keeps `row` first, at most [`REFUSED_KEPT`].
pub(crate) fn keep_refused(list: &mut Vec<RefusedRow>, row: RefusedRow) {
    list.insert(0, row);
    list.truncate(REFUSED_KEPT);
}

/// The view of `set` for admins.
pub(crate) fn view(
    model: Option<&str>,
    set: &PluginSet,
    named: &std::collections::BTreeMap<String, Vec<String>>,
    connected: Vec<(String, bool)>,
    refused: &[RefusedRow],
    done: String,
) -> PluginSetView {
    PluginSetView {
        model: model.map(str::to_owned),
        plugins: set
            .plugins
            .iter()
            .map(|p| PluginRow {
                plugin: p.clone(),
                named_by: named.get(&p.name).cloned().unwrap_or_default(),
            })
            .collect(),
        named_outside: named
            .keys()
            .filter(|n| set.get(n).is_none())
            .cloned()
            .collect(),
        connected,
        refused: refused.to_vec(),
        done,
    }
}
