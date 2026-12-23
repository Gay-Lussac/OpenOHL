// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The kinds of the structures of a line, as a file to look through and
//! confirm** (`ohl-structure-kinds`): the command line's way to do what the
//! ticks of OHL-Design's table do. The program writes what the plugin
//! proposes with its reason; a structure is confirmed there only when it was
//! before. The user sets `confirmed = true` and hands the file back.
//!
//! What was proposed and the wires it was proposed for stand in it, so that a
//! line changed since is seen ([`crate::made_cases::Confirmation::lapsed`]).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::line_cases::{Chosen, LineRow};
use crate::made_cases::{Confirmation, Offer};

/// `format` of the file.
pub const KINDS_FILE_FORMAT: &str = "ohl-structure-kinds";

/// Its version.
pub const KINDS_FILE_VERSION: u32 = 1;

/// The file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindsFile {
    /// [`KINDS_FILE_FORMAT`].
    pub format: String,
    /// [`KINDS_FILE_VERSION`].
    pub version: u32,
    /// The plugin that proposed them.
    pub plugin: String,
    /// The structures.
    #[serde(rename = "structure", default)]
    pub structures: Vec<KindOf>,
}

/// One structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindOf {
    /// The placed structure.
    pub id: String,
    /// Its type, for the reader.
    #[serde(default)]
    pub structure_type: String,
    /// Why the plugin proposes its kind, for the reader; or why an earlier
    /// confirmation is gone.
    #[serde(default)]
    pub why: String,
    /// The kind taken: the one proposed, or the user's.
    pub kind: String,
    /// The user's word.
    pub confirmed: bool,
    /// What was proposed, for which wires.
    pub proposed_for: Confirmation,
}

impl KindsFile {
    /// Of `rows` by `offer`: every structure whose kind can be chosen.
    pub fn of(rows: &[LineRow], offer: &Offer) -> Self {
        Self {
            format: KINDS_FILE_FORMAT.into(),
            version: KINDS_FILE_VERSION,
            plugin: offer.by.plugin.clone(),
            structures: (rows.iter().filter(|r| r.can_choose()))
                .map(|r| KindOf {
                    id: r.structure.clone(),
                    structure_type: r.structure_type.clone(),
                    why: r.why(),
                    kind: r.entries.kind.clone(),
                    confirmed: r.confirmed,
                    proposed_for: r.now.clone(),
                })
                .collect(),
        }
    }

    /// The file's text, the kinds of `offer` explained at its top.
    pub fn to_toml(&self, offer: &Offer) -> Result<String, String> {
        let mut out = format!(
            "# The kind of each structure, as {} proposes it. Look at each and set\n\
             # confirmed = true where it is right; write another kind where it is not:\n",
            offer.by.words()
        );
        for k in &offer.offered.kinds {
            let _ = writeln!(out, "#   \"{}\": {} - {}", k.id, k.name, k.what);
        }
        out.push_str("# Leave [structure.proposed_for] as it is: what the wires were.\n");
        out += &toml::to_string(self).map_err(|e| e.to_string())?;
        Ok(out)
    }

    /// Reads the file's text; a newer version is refused.
    pub fn parse(text: &str) -> Result<Self, String> {
        let f: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        if f.format != KINDS_FILE_FORMAT {
            return Err(format!("not a {KINDS_FILE_FORMAT} file"));
        }
        if f.version > KINDS_FILE_VERSION {
            return Err(format!(
                "version {} is newer than this program reads ({KINDS_FILE_VERSION})",
                f.version
            ));
        }
        Ok(f)
    }

    /// What it says of each structure. Err: it is of another plugin, or
    /// names a structure that is not among `ids`, one twice, or a kind
    /// `offer` does not have.
    pub fn chosen(&self, offer: &Offer, ids: &[&str]) -> Result<BTreeMap<String, Chosen>, String> {
        if self.plugin != offer.by.plugin {
            return Err(format!(
                "the kinds are those of {}, not of {}",
                self.plugin, offer.by.plugin
            ));
        }
        let mut out = BTreeMap::new();
        for s in &self.structures {
            if !ids.contains(&s.id.as_str()) {
                return Err(format!("{}: no structure of the table", s.id));
            }
            if !offer.offered.kinds.iter().any(|k| k.id == s.kind)
                && (s.confirmed || !s.kind.is_empty())
            {
                let known: Vec<&str> = offer.offered.kinds.iter().map(|k| k.id.as_str()).collect();
                return Err(format!(
                    "{}: no kind \"{}\" (there are: {})",
                    s.id,
                    s.kind,
                    known.join(", ")
                ));
            }
            let c = Chosen {
                kind: s.kind.clone(),
                confirmed: s.confirmed,
                now: s.proposed_for.clone(),
            };
            if out.insert(s.id.clone(), c).is_some() {
                return Err(format!("{}: twice in the file", s.id));
            }
        }
        Ok(out)
    }
}
