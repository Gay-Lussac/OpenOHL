// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Country libraries (ADR-0013, phase 9): what the session knows of a
//! library file's **entries** and of the entries an object **uses** — no
//! store, no network. The country server keeps each library kind once for
//! the whole network (`ohl_store_pg::library`); a line keeps the files of
//! the release it is pinned to as its own library files, so the engine
//! reads them as it reads a project's today.
//!
//! **An entry** of a library file (TOML):
//!
//! - a file with a top-level text `id` is one entry (a structure type, an
//!   insulator assembly): that id;
//! - else every table of a list of tables whose tables all carry a text
//!   `id`, `name` or `label`, unique in the list (`[[cable]]`, `[[case]]`,
//!   `[[type]]`), is an entry: that text;
//! - else the file is one entry named by its file name without its
//!   extension.
//!
//! Its **version** is the SHA-256 of the entry's values written in one
//! canonical way (keys sorted, numbers as read): a comment or the order of
//! keys does not make a new version, a changed value does.
//!
//! **The entries an object uses** ([`uses_of`]): a section's and a
//! jumper's wire (`cables`), a structure's type (`structures`), a string's
//! and a spacer's insulator assembly (`insulators`), a span point's body
//! and a spread object's type (`objects`), a structure's foundation type
//! and ground (`foundations`, `grounds`). A foundation names entries too
//! ([`named_in`]): its concrete, steel and micropiles (`foundation-parts`).
//! The other kinds (weather and
//! load cases, rules, costs, …) are picked by the line as a whole: a line
//! holding such a file is counted as using every entry of it (the safe
//! side).
//!
//! **A pending draft** (a request for an addition, used in its requester's
//! own branch) is a library file of its own, named [`draft_name`]
//! (`request-12.ohlw`), holding the entry requested: the engine reads it as
//! any file of its kind.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sha2::{Digest, Sha256};
use toml_edit::{DocumentMut, Item};

use crate::Kind;

/// The library kinds whose entries an object names by id: an entry's id
/// is unique across the kind's files (the engine reads them as one
/// library).
pub const REFERENCED_KINDS: [&str; 7] = [
    "cables",
    "structures",
    "insulators",
    "objects",
    "foundations",
    "grounds",
    "foundation-parts",
];

/// The kinds of what the structures stand on
/// ([`ohl_line::Structure::foundation`]; decided 2026-12-23) and of the
/// library their foundations name entries of (2026-12-24): no wire,
/// structure or clearance calculation reads their files, so a change of one
/// makes nothing of the line out of date.
pub const FOUNDATION_KINDS: [&str; 3] = ["foundations", "grounds", "foundation-parts"];

/// The library kinds a computation reads, enforced for a network by
/// default (O17, C3's question 6; question 12, decided 2026-12-10): locked
/// on a new network (`ohl network init`; additions by request), listed
/// where an existing network leaves one unlocked (never locked silently).
/// Not by default: costs, field plans, sheet templates.
pub const ENFORCED_KINDS: [&str; 15] = [
    "cables",
    "structures",
    "insulators",
    "objects",
    "weather",
    "loadcases",
    "rules",
    "galloping",
    "ambient",
    "poles",
    "femodels",
    "sections",
    "bolts",
    "loads",
    "plugin-parameters",
];

/// An entry of a library file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its id (as objects name it).
    pub id: String,
    /// Its version: SHA-256 (hex) of its values, written canonically.
    pub version: String,
    /// The list of tables it is in (`cable`); `None`: the file is the
    /// entry.
    pub list: Option<String>,
}

/// The entries of library file `file` (its name, with its extension)
/// holding `text`, in their order (see the module).
pub fn entries(file: &str, text: &str) -> Result<Vec<Entry>, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| format!("{file}: not TOML: {e}"))?;
    if let Some(toml::Value::String(id)) = table.get("id") {
        return Ok(vec![Entry {
            id: id.clone(),
            version: version_of(&toml::Value::Table(table.clone())),
            list: None,
        }]);
    }
    let mut out = Vec::new();
    for (key, v) in &table {
        let Some(list) = named_list(v) else {
            continue;
        };
        for (id, t) in list {
            out.push(Entry {
                id,
                version: version_of(t),
                list: Some(key.clone()),
            });
        }
    }
    if out.is_empty() {
        out.push(Entry {
            id: stem(file).to_owned(),
            version: version_of(&toml::Value::Table(table)),
            list: None,
        });
    }
    Ok(out)
}

/// The version of what library file `file` holding `text` says outside
/// its entries ([`entries`]): its format, its version, any setting of the
/// file as a whole — SHA-256 of the file's values written canonically with
/// its lists of entries left out. A file that is one entry has nothing
/// outside it (the version of nothing). The engine reads a file's entries
/// with what it says outside them, so a change there may change every
/// entry of the file (O17, C3's question 20: Update library pins in place).
pub fn outside_entries(file: &str, text: &str) -> Result<String, String> {
    let mut table: toml::Table =
        toml::from_str(text).map_err(|e| format!("{file}: not TOML: {e}"))?;
    let nothing = || version_of(&toml::Value::Table(toml::Table::new()));
    if let Some(toml::Value::String(_)) = table.get("id") {
        return Ok(nothing());
    }
    let lists: Vec<String> = table
        .iter()
        .filter(|(_, v)| named_list(v).is_some())
        .map(|(k, _)| k.clone())
        .collect();
    if lists.is_empty() {
        return Ok(nothing());
    }
    for k in &lists {
        table.remove(k);
    }
    Ok(version_of(&toml::Value::Table(table)))
}

/// A file name without its extension.
pub fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(s, _)| s)
}

/// The tables of a list whose tables all carry a text `id`, `name` or
/// `label`, unique in it: (that text, the table).
fn named_list(v: &toml::Value) -> Option<Vec<(String, &toml::Value)>> {
    let toml::Value::Array(items) = v else {
        return None;
    };
    if items.is_empty() {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for it in items {
        let t = it.as_table()?;
        let id = ["id", "name", "label"]
            .iter()
            .find_map(|k| t.get(*k).and_then(toml::Value::as_str))?;
        if !seen.insert(id.to_owned()) {
            return None;
        }
        out.push((id.to_owned(), it));
    }
    Some(out)
}

/// An entry's version: SHA-256 of its values written canonically.
pub fn version_of(v: &toml::Value) -> String {
    let mut s = String::new();
    canonical(v, &mut s);
    ohl_core::text::hex(&Sha256::digest(s.as_bytes()))
}

/// The text of a file's hash (SHA-256, hex): what a release keeps a file
/// by.
pub fn text_hash(text: &str) -> String {
    ohl_core::text::hex(&Sha256::digest(text.as_bytes()))
}

/// A text as the version store keeps a blob (compressed as the session's
/// revisions keep theirs, under [`text_hash`]): a file of a release shares
/// the blob of the same text a revision holds.
pub fn blob_data(text: &str) -> Result<Vec<u8>, String> {
    zstd::encode_all(text.as_bytes(), 3).map_err(|e| e.to_string())
}

/// The text of a blob ([`blob_data`]).
pub fn blob_text(data: &[u8]) -> Result<String, String> {
    ohl_project_file::unpack_text(data)
}

fn canonical(v: &toml::Value, out: &mut String) {
    match v {
        toml::Value::String(s) => {
            out.push_str(&serde_json::to_string(s).expect("serialises"));
        }
        toml::Value::Integer(i) => out.push_str(&format!("i{i}")),
        toml::Value::Float(f) => out.push_str(&format!("f{f:?}")),
        toml::Value::Boolean(b) => out.push_str(if *b { "true" } else { "false" }),
        toml::Value::Datetime(d) => out.push_str(&format!("d{d}")),
        toml::Value::Array(a) => {
            out.push('[');
            for (k, x) in a.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                canonical(x, out);
            }
            out.push(']');
        }
        toml::Value::Table(t) => {
            let sorted: BTreeMap<&String, &toml::Value> = t.iter().collect();
            out.push('{');
            for (k, (key, x)) in sorted.into_iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).expect("serialises"));
                out.push(':');
                canonical(x, out);
            }
            out.push('}');
        }
    }
}

/// The library entries object `kind` with JSON `v` uses: (library kind,
/// entry id), each once, in order.
pub fn uses_of(kind: Kind, v: &Value) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    let mut add = |k: &'static str, id: Option<&str>| {
        if let Some(id) = id.filter(|s| !s.is_empty())
            && !out.iter().any(|(a, b)| *a == k && b == id)
        {
            out.push((k, id.to_owned()));
        }
    };
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
    match kind {
        Kind::Section => {
            add("cables", text(v, "cable").as_deref());
            for p in v
                .get("span_points")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(o) = p.get("object") {
                    add("objects", text(o, "type").as_deref());
                }
            }
            for s in v
                .get("spreads")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                add("objects", text(s, "type").as_deref());
            }
        }
        Kind::Jumper => add("cables", text(v, "cable").as_deref()),
        Kind::Structure => {
            add("structures", text(v, "type").as_deref());
            for s in v
                .get("strings")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                add("insulators", text(s, "insulator").as_deref());
            }
            if let Some(f) = v.get("foundation") {
                add("foundations", text(f, "type").as_deref());
                add("grounds", text(f, "ground").as_deref());
            }
        }
        Kind::Spacer => add("insulators", text(v, "insulator").as_deref()),
        _ => {}
    }
    out
}

/// The library entries the library file `text` of `kind` names: (library kind,
/// entry id), each once, in order. A foundation names entries of the library
/// of foundation parts, under the key `entry` in any of its tables.
pub fn named_in(kind: &str, text: &str) -> Vec<(&'static str, String)> {
    fn walk(v: &toml::Value, out: &mut Vec<(&'static str, String)>) {
        match v {
            toml::Value::Table(t) => {
                for (key, v) in t {
                    match v.as_str().map(str::trim) {
                        Some(id) if key == "entry" && !id.is_empty() => {
                            out.push((FOUNDATION_KINDS[2], id.to_owned()));
                        }
                        _ => walk(v, out),
                    }
                }
            }
            toml::Value::Array(all) => all.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if kind == FOUNDATION_KINDS[0]
        && let Ok(t) = toml::from_str::<toml::Table>(text)
    {
        walk(&toml::Value::Table(t), &mut out);
        let mut seen = BTreeSet::new();
        out.retain(|x| seen.insert(x.clone()));
    }
    out
}

/// The file name of request `id`'s pending draft of a file named `file`
/// (its extension kept): `request-12.ohlw`.
pub fn draft_name(id: i64, file: &str) -> String {
    match file.rsplit_once('.') {
        Some((_, ext)) if !ext.is_empty() => format!("request-{id}.{ext}"),
        _ => format!("request-{id}"),
    }
}

/// The request a draft file is named for (`request-12.ohlw` → 12).
pub fn draft_of(file: &str) -> Option<i64> {
    let rest = file.strip_prefix("request-")?;
    let digits = rest.split('.').next()?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// `head` (a library file's text; `None`: no such file yet) with the
/// entry `entry` of `draft` (a file holding it) laid in: a file that is
/// one entry is the draft itself; an entry of a list is appended to the
/// same list (or replaces the entry of the same id, a change). Comments
/// and layout of `head` stay.
pub fn with_entry(head: Option<&str>, draft: &str, entry: &str) -> Result<String, String> {
    let found = entries("draft", draft)?;
    let e = found
        .iter()
        .find(|e| e.id == entry)
        .ok_or_else(|| format!("the draft holds no entry {entry}"))?;
    let Some(list) = &e.list else {
        return Ok(draft.to_owned());
    };
    let Some(head) = head else {
        return Ok(draft.to_owned());
    };
    let from: DocumentMut = draft.parse().map_err(|e| format!("draft: {e}"))?;
    let mut out: DocumentMut = head.parse().map_err(|e| format!("library file: {e}"))?;
    let mut table = from
        .get(list)
        .and_then(Item::as_array_of_tables)
        .and_then(|a| {
            a.iter().find(|t| {
                ["id", "name", "label"]
                    .iter()
                    .find_map(|k| t.get(k).and_then(Item::as_str))
                    == Some(entry)
            })
        })
        .ok_or_else(|| format!("the draft holds no entry {entry}"))?
        .clone();
    // The entry and its own tables written after everything of the file
    // (a table keeps its place of the text it came from).
    let mut next = last_position(out.as_table()) + 1;
    renumber(&mut table, &mut next);
    let target = out
        .entry(list)
        .or_insert_with(|| Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    let arr = target
        .as_array_of_tables_mut()
        .ok_or_else(|| format!("library file: {list} is not a list of tables"))?;
    // A change: the entry of the same id goes, the new one comes last.
    arr.retain(|t| {
        ["id", "name", "label"]
            .iter()
            .find_map(|k| t.get(k).and_then(Item::as_str))
            != Some(entry)
    });
    arr.push(table);
    Ok(out.to_string())
}

/// `text` (a library file) with only its entry `entry` (a file that is
/// one entry: the file itself): the other entries of its list and the
/// other lists of entries left out, the rest (its header) kept — a draft
/// holding that entry alone.
pub fn only_entry(file: &str, text: &str, entry: &str) -> Result<String, String> {
    let found = entries(file, text)?;
    let e = found
        .iter()
        .find(|e| e.id == entry)
        .ok_or_else(|| format!("{file} holds no entry {entry}"))?;
    if e.list.is_none() {
        return Ok(text.to_owned());
    }
    let lists: BTreeSet<String> = found.iter().filter_map(|e| e.list.clone()).collect();
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{file}: {e}"))?;
    for list in lists {
        let keep = e.list.as_deref() == Some(list.as_str());
        if !keep {
            doc.remove(&list);
            continue;
        }
        if let Some(arr) = doc.get_mut(&list).and_then(Item::as_array_of_tables_mut) {
            arr.retain(|t| {
                ["id", "name", "label"]
                    .iter()
                    .find_map(|k| t.get(k).and_then(Item::as_str))
                    == Some(entry)
            });
        }
    }
    Ok(doc.to_string())
}

/// The library kinds a **route** may be pinned to a release of its own
/// (O17, C3's question 16, decided 2026-12-11): the kinds whose entries
/// the elements name by id and the solvers read per route — a section's
/// and a jumper's wire, a structure's type and its strings' insulator
/// assemblies. The other kinds (weather and load cases, rules, …) stay
/// the model's: every route alike.
pub const ROUTE_KINDS: [&str; 3] = ["cables", "structures", "insulators"];

/// The start of a route library entry's object id ([`RouteEntry`]).
pub const ROUTE_ENTRY_PREFIX: &str = "route:";

/// An entry of a route's library set that differs from the model's own
/// library files (C3's question 16): stored **once** as a `library`
/// object naming every route whose set holds it (routes pinned alike
/// share it) — an entry the routes' sets share with the model is not
/// stored again. The engine reads it under its qualified id
/// ([`qualified_id`]) from a file of its own ([`RouteEntry::engine_file`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RouteEntry {
    /// The library kind ([`ROUTE_KINDS`]).
    pub kind: String,
    /// The release's file it is in.
    pub file: String,
    /// Its id.
    pub entry: String,
    /// Its version ([`version_of`]).
    pub version: String,
    /// A file holding it alone ([`only_entry`] of the release's file).
    pub text: String,
    /// The routes whose library set holds it, sorted.
    pub routes: Vec<String>,
}

impl RouteEntry {
    /// Its object id: `route:KIND/FILE#ENTRY@VERSION16`.
    pub fn id(&self) -> String {
        route_entry_id(&self.kind, &self.file, &self.entry, &self.version)
    }

    /// Its object (`library` kind; no `name`: never read as a file).
    pub fn value(&self) -> Value {
        serde_json::json!({
            "id": self.id(),
            "kind": self.kind,
            "file": self.file,
            "entry": self.entry,
            "version": self.version,
            "text": self.text,
            "routes": self.routes,
        })
    }

    /// The route entry an object holds (`None`: a library file).
    pub fn of_value(v: &Value) -> Option<Self> {
        let routes = v.get("routes")?.as_array()?;
        Some(Self {
            kind: v.get("kind")?.as_str()?.to_owned(),
            file: v.get("file")?.as_str()?.to_owned(),
            entry: v.get("entry")?.as_str()?.to_owned(),
            version: v.get("version")?.as_str()?.to_owned(),
            text: v.get("text")?.as_str()?.to_owned(),
            routes: routes
                .iter()
                .filter_map(|r| r.as_str().map(str::to_owned))
                .collect(),
        })
    }

    /// The id the engine reads it under ([`qualified_id`]).
    pub fn qualified(&self) -> String {
        qualified_id(&self.entry, &self.version)
    }

    /// The file the engine reads it from: its name (the release file's
    /// stem with the version's first 12 characters, its extension kept)
    /// and its text with the entry under its qualified id.
    pub fn engine_file(&self) -> Result<(String, String), String> {
        let name = engine_name(&self.file, &self.version);
        let text = renamed_entry(&self.file, &self.text, &self.entry, &self.qualified())?;
        Ok((name, text))
    }
}

/// The name of [`RouteEntry::engine_file`] of a release's file `file`.
fn engine_name(file: &str, version: &str) -> String {
    let short = version.get(..12).unwrap_or(version);
    match file.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}__{short}.{ext}"),
        None => format!("{file}__{short}"),
    }
}

/// The kind and name of the file the engine reads the `library` object `id`
/// from (`KIND/NAME`, or a route entry's [`RouteEntry::id`]).
pub(crate) fn engine_file_of(id: &str) -> Option<(String, String)> {
    let route = id.strip_prefix(ROUTE_ENTRY_PREFIX);
    let (kind, rest) = route.unwrap_or(id).split_once('/')?;
    let name = if route.is_some() {
        // (The version's first 16 characters: enough for the name.)
        let (entry, version) = rest.rsplit_once('@')?;
        engine_name(entry.split_once('#')?.0, version)
    } else {
        rest.to_owned()
    };
    Some((kind.to_owned(), name))
}

/// The object id of a route entry ([`RouteEntry::id`]).
pub fn route_entry_id(kind: &str, file: &str, entry: &str, version: &str) -> String {
    format!(
        "{ROUTE_ENTRY_PREFIX}{kind}/{file}#{entry}@{}",
        &version[..version.len().min(16)]
    )
}

/// Whether a `library` object id is a route entry's ([`RouteEntry`]).
pub fn is_route_entry_id(id: &str) -> bool {
    id.starts_with(ROUTE_ENTRY_PREFIX)
}

/// The library kind, file and entry of a route entry's object id
/// ([`route_entry_id`]); `None`: another object's.
pub fn route_entry_parts(id: &str) -> Option<(&str, &str, &str)> {
    let (kind, rest) = id.strip_prefix(ROUTE_ENTRY_PREFIX)?.split_once('/')?;
    let (file, entry) = rest.rsplit_once('@')?.0.split_once('#')?;
    Some((kind, file, entry))
}

/// The id the engine reads version `version` of entry `entry` of a
/// route's library set under: `ENTRY__VERSION12` (letters, digits, `-`,
/// `_`, as every library's ids).
pub fn qualified_id(entry: &str, version: &str) -> String {
    format!("{entry}__{}", &version[..version.len().min(12)])
}

/// `text` (library file `file`) holding entry `entry` with its id written
/// as `id`: the file's own `id` for a file that is one entry, else the
/// `id`, `name` or `label` of the entry's table.
pub fn renamed_entry(file: &str, text: &str, entry: &str, id: &str) -> Result<String, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{file}: {e}"))?;
    if doc.get("id").and_then(Item::as_str) == Some(entry) {
        doc["id"] = toml_edit::value(id);
        return Ok(doc.to_string());
    }
    let lists: Vec<String> = doc.iter().map(|(k, _)| k.to_owned()).collect();
    let mut found = false;
    'lists: for list in lists {
        let Some(arr) = doc.get_mut(&list).and_then(Item::as_array_of_tables_mut) else {
            continue;
        };
        for t in arr.iter_mut() {
            for key in ["id", "name", "label"] {
                if t.get(key).and_then(Item::as_str) == Some(entry) {
                    t[key] = toml_edit::value(id);
                    found = true;
                    break 'lists;
                }
            }
        }
    }
    if found {
        return Ok(doc.to_string());
    }
    Err(format!("{file} holds no entry {entry}"))
}

/// Library files by kind: kind → (file name, text).
pub type FilesByKind = BTreeMap<String, Vec<(String, String)>>;

/// The entries of the routes' library sets that differ from the model's
/// (C3's question 16): for each route and each kind it is pinned to a
/// release of its own (`routes`: route → kind → the release's files),
/// every entry of the release whose version is not the model's (`model`:
/// kind → the model's files) — stored once for all the routes holding the
/// same entry at the same version, each naming its routes; an entry the
/// model's files hold at the same version is the model's (not stored
/// again). In the order of their ids.
pub fn route_entries(
    model: &FilesByKind,
    routes: &BTreeMap<String, FilesByKind>,
) -> Result<Vec<RouteEntry>, String> {
    let mut out: BTreeMap<String, RouteEntry> = BTreeMap::new();
    for (route, kinds) in routes {
        for (kind, files) in kinds {
            let base = model.get(kind).map_or(&[][..], Vec::as_slice);
            for (f, e) in own_entries(base, files)? {
                let id = route_entry_id(kind, f, &e.id, &e.version);
                if !out.contains_key(&id) {
                    let (_, t) = (files.iter().find(|(name, _)| name == f)).expect("its file");
                    let text = only_entry(f, t, &e.id)?;
                    out.insert(
                        id.clone(),
                        RouteEntry {
                            kind: kind.clone(),
                            file: f.to_owned(),
                            entry: e.id.clone(),
                            version: e.version.clone(),
                            text,
                            routes: Vec::new(),
                        },
                    );
                }
                let slot = out.get_mut(&id).expect("just put");
                if !slot.routes.contains(route) {
                    slot.routes.push(route.clone());
                    slot.routes.sort();
                }
            }
        }
    }
    Ok(out.into_values().collect())
}

/// The entries of a release's `files` whose version is not that of the
/// `model`'s files (or which they have not), each with its file: what a
/// route pinned to it keeps of its own.
pub fn own_entries<'a>(
    model: &[(String, String)],
    files: &'a [(String, String)],
) -> Result<Vec<(&'a str, Entry)>, String> {
    let mut base: BTreeMap<String, String> = BTreeMap::new();
    for (f, t) in model {
        for e in entries(f, t)? {
            base.insert(e.id, e.version);
        }
    }
    let mut out = Vec::new();
    for (f, t) in files {
        for e in entries(f, t)? {
            if base.get(&e.id) != Some(&e.version) {
                out.push((f.as_str(), e));
            }
        }
    }
    Ok(out)
}

/// The last place of a table of `t` (and its tables) in its text.
fn last_position(t: &toml_edit::Table) -> isize {
    let mut last = t.position().unwrap_or(0);
    for (_, item) in t.iter() {
        match item {
            Item::Table(sub) => last = last.max(last_position(sub)),
            Item::ArrayOfTables(a) => {
                for sub in a.iter() {
                    last = last.max(last_position(sub));
                }
            }
            _ => {}
        }
    }
    last
}

/// Places `t` and its tables at `next`, `next + 1`, … in order.
fn renumber(t: &mut toml_edit::Table, next: &mut isize) {
    t.set_position(Some(*next));
    *next += 1;
    let mut subs: Vec<(isize, String)> = t
        .iter()
        .filter_map(|(k, item)| match item {
            Item::Table(sub) => Some((sub.position().unwrap_or(0), k.to_owned())),
            Item::ArrayOfTables(a) => a
                .iter()
                .next()
                .map(|sub| (sub.position().unwrap_or(0), k.to_owned())),
            _ => None,
        })
        .collect();
    subs.sort();
    for (_, k) in subs {
        match t.get_mut(&k) {
            Some(Item::Table(sub)) => renumber(sub, next),
            Some(Item::ArrayOfTables(a)) => {
                for sub in a.iter_mut() {
                    renumber(sub, next);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CABLES: &str = r#"
format = "ohl-wire"
version = 1

# a comment
[[cable]]
id = "a"
diameter = "10 mm"
[cable.electrical]
r = 1.5

[[cable]]
id = "b"
diameter = "12 mm"
"#;

    #[test]
    fn entries_of_a_list_a_single_item_and_a_bare_file() {
        let e = entries("x.ohlw", CABLES).unwrap();
        assert_eq!(
            e.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert_eq!(e[0].list.as_deref(), Some("cable"));
        let one = entries(
            "t.ohls",
            "id = \"T1\"\nname = \"T\"\n[[point]]\nid = \"p\"\n",
        )
        .unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].id, "T1");
        assert_eq!(one[0].list, None);
        let bare = entries("costs.ohlcost", "[unit]\nsteel = 1.0\n").unwrap();
        assert_eq!(bare[0].id, "costs");
        assert!(entries("x", "not = = toml").is_err());
    }

    #[test]
    fn a_version_is_the_values_not_the_layout() {
        let a = entries("x.ohlw", CABLES).unwrap();
        let reordered = CABLES.replace("# a comment\n", "").replace(
            "id = \"a\"\ndiameter = \"10 mm\"",
            "diameter = \"10 mm\"\nid = \"a\"",
        );
        let b = entries("x.ohlw", &reordered).unwrap();
        assert_eq!(a, b);
        let changed = CABLES.replace("r = 1.5", "r = 1.6");
        let c = entries("x.ohlw", &changed).unwrap();
        assert_ne!(a[0].version, c[0].version);
        assert_eq!(a[1].version, c[1].version);
    }

    /// What a file says outside its entries: its format and version, not
    /// its entries nor its layout; nothing for a file that is one entry.
    #[test]
    fn what_a_file_says_outside_its_entries() {
        let a = outside_entries("x.ohlw", CABLES).unwrap();
        let entry_changed = CABLES.replace("r = 1.5", "r = 1.6");
        assert_eq!(a, outside_entries("x.ohlw", &entry_changed).unwrap());
        let added = format!("{CABLES}\n[[cable]]\nid = \"c\"\ndiameter = \"9 mm\"\n");
        assert_eq!(a, outside_entries("x.ohlw", &added).unwrap());
        let format = CABLES.replace("version = 1", "version = 2");
        assert_ne!(a, outside_entries("x.ohlw", &format).unwrap());
        let one = "id = \"T1\"\nname = \"T\"\n";
        let other = "id = \"T1\"\nname = \"U\"\n";
        assert_eq!(
            outside_entries("t.ohls", one).unwrap(),
            outside_entries("t.ohls", other).unwrap()
        );
        assert!(outside_entries("x", "not = = toml").is_err());
    }

    #[test]
    fn uses_of_objects() {
        let s = serde_json::json!({"id": "S1", "cable": "a",
            "span_points": [{"object": {"type": "ball"}}, {"object": {"kind": "body"}}],
            "spreads": [{"type": "ball"}, {"type": "mat"}]});
        assert_eq!(
            uses_of(Kind::Section, &s),
            [
                ("cables", "a".to_owned()),
                ("objects", "ball".to_owned()),
                ("objects", "mat".to_owned())
            ]
        );
        let t = serde_json::json!({"id": "T1", "type": "type-01",
            "strings": [{"insulator": "i1"}, {"insulator": "i1"}, {}],
            "foundation": {"type": "pad-2.8", "ground": "BH-3"}});
        assert_eq!(
            uses_of(Kind::Structure, &t),
            [
                ("structures", "type-01".to_owned()),
                ("insulators", "i1".to_owned()),
                ("foundations", "pad-2.8".to_owned()),
                ("grounds", "BH-3".to_owned())
            ]
        );
        assert!(uses_of(Kind::Route, &t).is_empty());
    }

    #[test]
    fn a_foundation_names_entries() {
        let text = "id = \"pad\"\n[concrete]\nentry = \"c-25\"\n[footing.pad_bars]\nentry = \
                    \"steel\"\n[[footing.pile]]\nentry = \"p\"\n[[footing.pile]]\nentry = \"p\"\n";
        let mut all = named_in("foundations", text);
        all.sort();
        let of = |id: &str| ("foundation-parts", id.to_owned());
        assert_eq!(all, [of("c-25"), of("p"), of("steel")]);
        assert!(named_in("grounds", text).is_empty());
        assert!(named_in("foundations", "not toml [").is_empty());
        // Its library: four lists in one file, an entry each.
        let parts = "[[concrete]]\nid = \"c-25\"\n[[micropile]]\nid = \"p\"\n";
        let ids: Vec<String> = (entries("a.ohlfparts", parts).unwrap().into_iter())
            .map(|e| format!("{}:{}", e.list.unwrap(), e.id))
            .collect();
        assert_eq!(ids, ["concrete:c-25", "micropile:p"]);
    }

    #[test]
    fn drafts_are_named_by_their_request() {
        assert_eq!(draft_name(12, "acsr.ohlw"), "request-12.ohlw");
        assert_eq!(draft_of("request-12.ohlw"), Some(12));
        assert_eq!(draft_of("request-.ohlw"), None);
        assert_eq!(draft_of("requests.ohlw"), None);
        assert_eq!(draft_of("request-1x.ohlw"), None);
    }

    #[test]
    fn an_entry_laid_into_a_file() {
        let draft = "format = \"ohl-wire\"\n[[cable]]\nid = \"c\"\ndiameter = \"9 mm\"\n";
        let out = with_entry(Some(CABLES), draft, "c").unwrap();
        let e = entries("x.ohlw", &out).unwrap();
        assert_eq!(
            e.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert!(out.contains("# a comment"), "{out}");
        // A change replaces the entry of the same id.
        let change = "[[cable]]\nid = \"b\"\ndiameter = \"13 mm\"\n";
        let out = with_entry(Some(CABLES), change, "b").unwrap();
        let e = entries("x.ohlw", &out).unwrap();
        assert_eq!(e.len(), 2);
        assert!(out.contains("13 mm") && !out.contains("12 mm"), "{out}");
        // A new file: the draft itself; a single item: the draft.
        assert_eq!(with_entry(None, draft, "c").unwrap(), draft);
        let ohls = "id = \"T9\"\nname = \"T\"\n";
        assert_eq!(with_entry(Some("id = \"T8\""), ohls, "T9").unwrap(), ohls);
        assert!(with_entry(Some(CABLES), draft, "zz").is_err());
        // One entry alone, the header kept.
        let b = only_entry("x.ohlw", CABLES, "b").unwrap();
        let e = entries("x.ohlw", &b).unwrap();
        assert_eq!(e.len(), 1);
        assert_eq!(e[0], entries("x.ohlw", CABLES).unwrap()[1]);
        assert!(b.contains("format = \"ohl-wire\""), "{b}");
        assert_eq!(only_entry("t.ohls", ohls, "T9").unwrap(), ohls);
    }

    /// O17, C3's question 16: the entries of the routes' library sets that
    /// differ from the model's, each once naming its routes; routes pinned
    /// alike share one set; a qualified file reads as the entry under its
    /// qualified id.
    #[test]
    fn route_entries_once_and_routes_pinned_alike_share_a_set() {
        let file = "x.ohlw".to_owned();
        let model: BTreeMap<String, Vec<(String, String)>> =
            [("cables".to_owned(), vec![(file.clone(), CABLES.to_owned())])].into();
        // Release 2: a heavier, b the same, c new. Release 3: a as in 2, b
        // changed.
        let r2 =
            CABLES.replace("10 mm", "11 mm") + "\n[[cable]]\nid = \"c\"\ndiameter = \"9 mm\"\n";
        let r3 = CABLES.replace("10 mm", "11 mm").replace("12 mm", "14 mm");
        let pinned = |text: &str| -> BTreeMap<String, Vec<(String, String)>> {
            [("cables".to_owned(), vec![(file.clone(), text.to_owned())])].into()
        };
        let routes: BTreeMap<String, BTreeMap<String, Vec<(String, String)>>> = [
            ("A".to_owned(), pinned(&r2)),
            ("B".to_owned(), pinned(&r2)),
            ("C".to_owned(), pinned(&r3)),
            ("D".to_owned(), pinned(CABLES)),
        ]
        .into();
        let out = route_entries(&model, &routes).unwrap();
        let named: Vec<(String, Vec<String>)> = out
            .iter()
            .map(|e| (e.entry.clone(), e.routes.clone()))
            .collect();
        let v = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<String>>();
        assert_eq!(
            named,
            vec![
                ("a".to_owned(), v(&["A", "B", "C"])),
                ("b".to_owned(), v(&["C"])),
                ("c".to_owned(), v(&["A", "B"])),
            ],
            "the same entry and version once, naming its routes; the model's not again"
        );
        let sets = crate::route_libraries_from(&out);
        let held: Vec<Vec<String>> = sets.sets.iter().map(|s| s.routes.clone()).collect();
        assert_eq!(
            held,
            vec![v(&["A", "B"]), v(&["C"])],
            "routes pinned alike: one set"
        );
        assert_eq!(sets.of_route("D"), 0, "a route on the model's release");
        assert_eq!(sets.sets[0].entries["cables"]["a"], out[0].qualified());
        // The engine's file: the entry under its qualified id, alone.
        let (name, text) = out[0].engine_file().unwrap();
        // Its name told by the object's id alone.
        let of_id = engine_file_of(&out[0].id());
        assert_eq!(of_id, Some((out[0].kind.clone(), name.clone())));
        assert!(name.starts_with("x__") && name.ends_with(".ohlw"), "{name}");
        let e = entries(&name, &text).unwrap();
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].id, out[0].qualified());
        // Its object reads back; never a library file.
        let v = out[0].value();
        assert_eq!(RouteEntry::of_value(&v).as_ref(), Some(&out[0]));
        assert!(crate::library_entry(&v).is_none());
        assert!(is_route_entry_id(&out[0].id()));
        let e = &out[0];
        assert_eq!(
            route_entry_parts(&e.id()),
            Some((&e.kind[..], &e.file[..], &e.entry[..]))
        );
        assert_eq!(route_entry_parts("cables/acsr.ohlw"), None);
    }
}
