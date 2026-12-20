// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin set a server requires of its users (2026-12-08, ROADMAP
//! O17): each plugin a project names — a structure type's
//! `capacity = "plugin:<plugin>/<method>"`, a source label
//! `"plugin:<plugin>/…"`, a sheet template's key, a field preset's
//! `"plugin"` — with the version and content hash every user must have.
//! The server keeps it with the project (meta key [`PLUGIN_SET_KEY`]: in
//! a project file's `ols_meta`, in a network's `line_meta` per line),
//! proposes it from what the project names ([`Session::named_plugins`]),
//! and compares what each client reports ([`PluginSet::check`]). Nothing
//! here runs a plugin: names, versions and hashes are compared only.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Kind, Session, SessionError};

/// The meta key of the plugin set (JSON [`PluginSet`]).
pub const PLUGIN_SET_KEY: &str = "plugin_set";

/// The meta key of an offline working set's record of the plugins it was
/// worked on with (JSON list of [`PluginHave`], each different one once):
/// its bundle carries them back ([`crate::versions::Bundle::plugins`]).
pub const OFFLINE_PLUGINS_KEY: &str = "offline_plugins";

/// A plugin as a user has it (installed and allowed in their Plugin
/// manager): name, version (its manifest's) and content hash (SHA-256 of
/// its files as installed, hex; `ohl_plugins::content_hash`).
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PluginHave {
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// Its content hash, hex.
    pub hash: String,
}

/// A plugin the project requires.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequiredPlugin {
    /// Its name.
    pub name: String,
    /// The version required (empty: not set yet — proposed from what the
    /// project names, the server having no such plugin to take it from;
    /// nobody matches until an admin sets it).
    #[serde(default)]
    pub version: String,
    /// The content hash required, hex (empty with the version).
    #[serde(default)]
    pub hash: String,
    /// Who set it last (`proposed` when the server did).
    #[serde(default)]
    pub by: String,
}

impl RequiredPlugin {
    /// Whether its version and hash are set.
    pub fn is_set(&self) -> bool {
        !self.version.is_empty() && !self.hash.is_empty()
    }

    /// "name version" (or "name, version not set yet").
    pub fn label(&self) -> String {
        if self.is_set() {
            format!("{} {}", self.name, self.version)
        } else {
            format!("{} (version not set yet)", self.name)
        }
    }
}

/// The plugins a project requires, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSet {
    /// Each plugin, sorted by name, each name once.
    #[serde(default)]
    pub plugins: Vec<RequiredPlugin>,
}

/// A required plugin a user does not match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginMismatch {
    /// What is required.
    pub required: RequiredPlugin,
    /// What the user has (none: not installed, or not allowed).
    #[serde(default)]
    pub yours: Option<PluginHave>,
}

impl PluginMismatch {
    /// One line: "code-example 1.2.0 required; yours 1.1.0" (or "not
    /// installed", "another build (other hash)").
    pub fn describe(&self) -> String {
        let yours = match &self.yours {
            None => "yours: not installed (or not allowed)".to_owned(),
            Some(_) if !self.required.is_set() => {
                "its version is not set yet: ask an admin to set it".to_owned()
            }
            Some(y) if y.version != self.required.version => format!("yours: {}", y.version),
            Some(y) => format!(
                "yours: {} but another build (content hash {} instead of {})",
                y.version,
                short(&y.hash),
                short(&self.required.hash)
            ),
        };
        format!("{} required; {yours}", self.required.label())
    }
}

fn short(hash: &str) -> &str {
    &hash[..hash.len().min(12)]
}

impl PluginSet {
    /// The names required.
    pub fn names(&self) -> Vec<String> {
        self.plugins.iter().map(|p| p.name.clone()).collect()
    }

    /// The entry of plugin `name`.
    pub fn get(&self, name: &str) -> Option<&RequiredPlugin> {
        self.plugins.iter().find(|p| p.name == name)
    }

    /// Whether it requires nothing.
    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    /// Puts `plugin` in place of the entry of its name (kept sorted).
    pub fn put(&mut self, plugin: RequiredPlugin) {
        self.plugins.retain(|p| p.name != plugin.name);
        self.plugins.push(plugin);
        self.plugins.sort_by(|a, b| a.name.cmp(&b.name));
    }

    /// Takes plugin `name` out; whether it was there.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.plugins.len();
        self.plugins.retain(|p| p.name != name);
        before != self.plugins.len()
    }

    /// What `have` (a user's report) does not match: every required
    /// plugin missing, of another version or another hash (a plugin not
    /// set yet matches nobody). Empty: the user matches.
    pub fn check(&self, have: &[PluginHave]) -> Vec<PluginMismatch> {
        self.plugins
            .iter()
            .filter_map(|r| {
                let yours = have.iter().find(|h| h.name == r.name);
                let ok =
                    r.is_set() && yours.is_some_and(|y| y.version == r.version && y.hash == r.hash);
                (!ok).then(|| PluginMismatch {
                    required: r.clone(),
                    yours: yours.cloned(),
                })
            })
            .collect()
    }

    /// Adds the plugins of `named` not in the set yet, version not set
    /// (by `proposed`); returns their names.
    pub fn propose(&mut self, named: &BTreeMap<String, Vec<String>>) -> Vec<String> {
        let new: Vec<String> = named
            .keys()
            .filter(|n| self.get(n).is_none())
            .cloned()
            .collect();
        for n in &new {
            self.put(RequiredPlugin {
                name: n.clone(),
                by: PROPOSED.into(),
                ..RequiredPlugin::default()
            });
        }
        new
    }

    /// Sets the version and hash of each entry not set yet from `have`
    /// (the plugins of whoever hosts the project); returns their names.
    pub fn set_from(&mut self, have: &[PluginHave], by: &str) -> Vec<String> {
        let mut done = Vec::new();
        for r in &mut self.plugins {
            if r.is_set() {
                continue;
            }
            if let Some(h) = have.iter().find(|h| h.name == r.name) {
                r.version = h.version.clone();
                r.hash = h.hash.clone();
                r.by = by.to_owned();
                done.push(r.name.clone());
            }
        }
        done
    }
}

/// Who set an entry the server proposed.
pub const PROPOSED: &str = "proposed";

/// The refusal of a user whose plugins do not match: each mismatch on its
/// own line and what to do.
pub fn refusal(user: &str, mismatches: &[PluginMismatch]) -> String {
    let mut text = format!(
        "{user}: your plugins do not match the plugin set this project requires (every user \
         computes with the same plugins):"
    );
    for m in mismatches {
        text.push_str("\n- ");
        text.push_str(&m.describe());
    }
    text.push_str(
        "\nInstall that version in File › Plugins › Plugin manager (and allow it there), or ask \
         an admin to change the plugin set.",
    );
    text
}

/// The plugin names in `text`: each `plugin:<name>` (a name of letters,
/// digits, `-`, `_`, `.`, ending at `/` or any other character), lines
/// starting with `#` (comments) left out.
pub fn names_in_text(text: &str, out: &mut Vec<String>) {
    for line in text.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find("plugin:") {
            let after = &rest[at + "plugin:".len()..];
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
                .unwrap_or(after.len());
            let name = after[..end].trim_end_matches('.');
            if !name.is_empty() {
                out.push(name.to_owned());
            }
            rest = &after[end..];
        }
    }
}

/// The plugin names in a JSON value: [`names_in_text`] of every string,
/// every `"plugin"` key's string value, and the same in a string that is
/// itself JSON (a setting's value).
pub fn names_in_value(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => {
            // JSON in a string: read as such (its strings once each).
            let t = s.trim_start();
            if (t.starts_with('{') || t.starts_with('['))
                && let Ok(inner) = serde_json::from_str::<Value>(s)
            {
                names_in_value(&inner, out);
            } else {
                names_in_text(s, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| names_in_value(x, out)),
        Value::Object(m) => {
            for (k, x) in m {
                if k == "plugin"
                    && let Some(name) = x.as_str()
                {
                    let name = name.trim();
                    if !name.is_empty()
                        && name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                    {
                        out.push(name.to_owned());
                    }
                }
                names_in_value(x, out);
            }
        }
        _ => {}
    }
}

impl Session {
    /// The plugin set kept with the project (empty when none).
    pub fn plugin_set(&self) -> Result<PluginSet, SessionError> {
        match self.conn.meta(PLUGIN_SET_KEY)? {
            Some(t) => serde_json::from_str(&t)
                .map_err(|e| SessionError::Store(format!("{PLUGIN_SET_KEY}: {e}"))),
            None => Ok(PluginSet::default()),
        }
    }

    /// Keeps `set` with the project (not logged, not in revisions: the
    /// server's own record, as the settings are; removed when empty).
    pub fn set_plugin_set(&self, set: &PluginSet) -> Result<(), SessionError> {
        if set.is_empty() {
            return self.conn.delete_meta(PLUGIN_SET_KEY);
        }
        self.conn.set_meta(
            PLUGIN_SET_KEY,
            &serde_json::to_string(set).expect("serialises"),
        )
    }

    /// The plugins this project names, each with what names it (a
    /// library file `kind/name`, a setting `setting key`): the library
    /// files of every project line's current state held here and the
    /// applications' settings ([`names_in_text`], [`names_in_value`]).
    pub fn named_plugins(&self) -> Result<BTreeMap<String, Vec<String>>, SessionError> {
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut add = |names: Vec<String>, what: String| {
            for n in names {
                let by = out.entry(n).or_default();
                if !by.contains(&what) {
                    by.push(what.clone());
                }
            }
        };
        for ((_, _), o) in self
            .objects
            .range((Kind::Library, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Library)
        {
            if let Some((kind, name, text)) = crate::library_entry_of(&o.value) {
                let mut names = Vec::new();
                names_in_text(&text, &mut names);
                add(names, format!("{kind}/{name}"));
            }
        }
        for (key, value) in self.conn.meta_rows()? {
            let Some(setting) = key.strip_prefix("setting.") else {
                continue;
            };
            let mut names = Vec::new();
            names_in_value(&Value::String(value), &mut names);
            add(names, format!("setting {setting}"));
        }
        Ok(out)
    }

    /// The plugins an offline working set was worked on with (each
    /// different one once).
    pub fn offline_plugins(&self) -> Result<Vec<PluginHave>, SessionError> {
        match self.conn.meta(OFFLINE_PLUGINS_KEY)? {
            Some(t) => serde_json::from_str(&t)
                .map_err(|e| SessionError::Store(format!("{OFFLINE_PLUGINS_KEY}: {e}"))),
            None => Ok(Vec::new()),
        }
    }

    /// Records that this offline working set is worked on with `have`
    /// (each different one kept once; nothing written when all are known).
    pub fn record_offline_plugins(&self, have: &[PluginHave]) -> Result<(), SessionError> {
        let mut all = self.offline_plugins()?;
        let before = all.len();
        for h in have {
            if !all.contains(h) {
                all.push(h.clone());
            }
        }
        if all.len() == before {
            return Ok(());
        }
        all.sort();
        self.conn.set_meta(
            OFFLINE_PLUGINS_KEY,
            &serde_json::to_string(&all).expect("serialises"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn have(name: &str, version: &str, hash: &str) -> PluginHave {
        PluginHave {
            name: name.into(),
            version: version.into(),
            hash: hash.into(),
        }
    }

    #[test]
    fn names_are_found_in_texts_and_settings() {
        let mut n = Vec::new();
        names_in_text(
            "capacity = \"plugin:check-example/yield\"\n# capacity = \"plugin:old\"\n\
             source = \"project over plugin:code-example/m\" plugin: building B002",
            &mut n,
        );
        assert_eq!(n, ["check-example", "code-example"]);
        let mut n = Vec::new();
        let setting = r#"{"sheet":{"template":"plugin:sheet-example/A3"},"buildings":{"plugin":"field-example","name":"x"}}"#;
        names_in_value(&Value::String(setting.into()), &mut n);
        n.sort();
        assert_eq!(n, ["field-example", "sheet-example"]);
    }

    #[test]
    fn a_set_is_checked_by_version_and_hash() {
        let mut set = PluginSet::default();
        set.put(RequiredPlugin {
            name: "code-example".into(),
            version: "1.2.0".into(),
            hash: "aa".into(),
            by: "admin".into(),
        });
        assert!(set.check(&[have("code-example", "1.2.0", "aa")]).is_empty());
        let other_version = set.check(&[have("code-example", "1.1.0", "aa")]);
        assert_eq!(other_version.len(), 1);
        assert!(other_version[0].describe().contains("yours: 1.1.0"));
        let other_hash = set.check(&[have("code-example", "1.2.0", "bb")]);
        assert!(other_hash[0].describe().contains("another build"));
        let missing = set.check(&[have("check-example", "1.0.0", "cc")]);
        assert!(missing[0].describe().contains("not installed"));
        // Proposed, not set: nobody matches until it is.
        let named = BTreeMap::from([("check-example".to_owned(), vec!["x".to_owned()])]);
        assert_eq!(set.propose(&named), ["check-example"]);
        assert_eq!(
            set.check(&[
                have("code-example", "1.2.0", "aa"),
                have("check-example", "1.0.0", "cc")
            ])
            .len(),
            1
        );
        assert_eq!(
            set.set_from(&[have("check-example", "1.0.0", "cc")], "host"),
            ["check-example"]
        );
        assert!(
            set.check(&[
                have("code-example", "1.2.0", "aa"),
                have("check-example", "1.0.0", "cc")
            ])
            .is_empty()
        );
        let text = refusal("ida", &set.check(&[]));
        assert!(text.contains("Plugin manager") && text.contains("code-example 1.2.0"));
    }
}
