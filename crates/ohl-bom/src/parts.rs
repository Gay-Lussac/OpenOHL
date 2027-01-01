// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The parts library (`*.ohlparts`, TOML, format `ohl-parts` version 1;
//! roadmap O31, 2026-12-13) and the bill of parts made from it.
//!
//! ```toml
//! format = "ohl-parts"
//! version = 1
//! name = "Example parts (invented)"
//!
//! [[part]]
//! id = "BOLT-M16-60"
//! description = "Bolt M16 x 60 with nut, galvanised"
//! unit = "pcs"            # what one counts: pcs, m, kg, set …
//! mass = "0.16 kg"        # per unit (optional; g, kg or t)
//! keys = { erp = "100234", supplier = "S-0001" }   # free (optional)
//!
//! [[assembly]]
//! id = "EARTHING-SET"
//! description = "Earthing of one structure"
//! items = [
//!   { part = "EARTH-ROD", quantity = 4 },
//!   { part = "EARTH-TAPE", quantity = 12.5 },     # in the part's unit
//! ]
//!
//! [[structure_type]]      # what a structure type is built from
//! type = "type-02"
//! items = [{ assembly = "EARTHING-SET" }, { part = "SIGN-DANGER" }]
//!
//! [[structure_type]]      # added for this extension of the type
//! type = "type-02"
//! extension = "+3"
//! items = [{ part = "BODY-EXT-3" }]
//!
//! [[insulator]]           # per insulator assembly strung
//! id = "I-220-single"     # as the bill of materials names it
//! items = [{ assembly = "SUSPENSION-FITTINGS" }]
//! ```
//!
//! An assembly may hold other assemblies (never itself, also not through
//! others: a cycle is refused). An item's `quantity` (default 1) is in its
//! part's unit, or a count of an assembly. A library is one file or every
//! `*.ohlparts` of a folder; an id given twice is refused. References are
//! checked when the bill is made, not when a file is read (a file may
//! refer to the parts of another): a part or assembly not in the library
//! is listed in the bill as such and in its notes — never dropped.
//!
//! The structure types and insulator assemblies are referred to by their
//! ids **from the parts library**: their own files (`.ohls`, `.ohli`) are
//! not changed, and an older program reads them as before.
//!
//! [`parts_bill`] makes the bill of a line: per structure, what its type
//! (and extension) and its insulator assemblies strung are built from,
//! each row traceable to its source (structure, type or insulator
//! assembly, the assemblies it came through); totals per part over the
//! line, a route ([`PartsBill::for_route`]) or chosen structures
//! ([`PartsBill::for_structures`]). Written as CSV ([`PartsBill::rows_csv`],
//! [`PartsBill::totals_csv`]), as a text table ([`PartsBill::text`]) or
//! as the exchange file ([`PartsBill::exchange`], JSON, format
//! `ohl-parts-bill` version 2) an ERP connection could read.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use ohl_core::text::csv_field;
use ohl_line::Line;
use ohl_line::route_libraries::entry_of;
use serde::{Deserialize, Serialize};

use crate::versions::{self, first_own};

/// The file extension of a parts library.
pub const PARTS_FILE_EXTENSION: &str = "ohlparts";

/// The library kind of the parts libraries in a project file.
pub const KIND: &str = "parts";

/// The format id in a parts library's header.
pub const PARTS_FORMAT: &str = "ohl-parts";

/// The newest version of the format this program reads.
pub const PARTS_FILE_VERSION: u32 = 1;

/// The format id of the exchange file ([`PartsBill::exchange`]).
pub const EXCHANGE_FORMAT: &str = "ohl-parts-bill";

/// The version of the exchange file: 2 since the comparison with another
/// line (`compared`, roadmap O31 part 2); a file without one holds what
/// version 1 held.
pub const EXCHANGE_VERSION: u32 = 2;

/// What a part not in the library is described as in the bill.
pub const NOT_IN_LIBRARY: &str = "NOT IN THE PARTS LIBRARY";

/// A part: what is ordered, counted in its unit.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// Unique id (letters, digits, `-`, `_`, `.`).
    pub id: String,
    /// What it is.
    pub description: String,
    /// What one counts it in: `pcs`, `m`, `kg`, `set` … (a label: nothing
    /// is converted).
    pub unit: String,
    /// Mass per unit, kg (none: not given; the bill's mass leaves it out
    /// and says so).
    #[serde(
        default,
        rename = "mass",
        deserialize_with = "mass_kg",
        skip_serializing_if = "Option::is_none"
    )]
    pub mass_kg: Option<f64>,
    /// Free keys: a supplier's code, the ERP's item number … (kept as text).
    #[serde(
        default,
        deserialize_with = "keys",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub keys: BTreeMap<String, String>,
}

/// One item of an assembly or of a type's or insulator's list: a part or
/// an assembly, and how many.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// A part's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// An assembly's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<String>,
    /// How many: in the part's unit, or assemblies (default 1).
    #[serde(default = "one")]
    pub quantity: f64,
}

fn one() -> f64 {
    1.0
}

/// An assembly: parts (and other assemblies) used together.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assembly {
    /// Unique id (no part has it either).
    pub id: String,
    /// What it is.
    pub description: String,
    /// What it holds.
    #[serde(default)]
    pub items: Vec<Item>,
    /// Free keys, as a part's.
    #[serde(
        default,
        deserialize_with = "keys",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub keys: BTreeMap<String, String>,
}

/// What a structure type (or one extension of it) is built from.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypeParts {
    /// The structure type's id.
    #[serde(rename = "type")]
    pub structure_type: String,
    /// The extension (none: the type's own, for every extension; given:
    /// added for that extension).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    /// What it is built from.
    #[serde(default)]
    pub items: Vec<Item>,
}

/// What one insulator assembly strung is built from.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InsulatorParts {
    /// The insulator assembly's id, or an inline string's name as the bill
    /// of materials names it (`string suspension 3.500 m`).
    pub id: String,
    /// What it is built from.
    #[serde(default)]
    pub items: Vec<Item>,
}

/// One parts library file as written.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PartsFile {
    /// `"ohl-parts"` (optional header).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Format version (optional; at most [`PARTS_FILE_VERSION`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// A name for the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Parts.
    #[serde(default, rename = "part")]
    pub parts: Vec<Part>,
    /// Assemblies.
    #[serde(default, rename = "assembly")]
    pub assemblies: Vec<Assembly>,
    /// Structure types.
    #[serde(default, rename = "structure_type")]
    pub types: Vec<TypeParts>,
    /// Insulator assemblies.
    #[serde(default, rename = "insulator")]
    pub insulators: Vec<InsulatorParts>,
}

/// A mass: a number (kg) or a text with its unit (`"0.16 kg"`, `"160 g"`,
/// `"1.2 t"`); at least 0.
fn mass_kg<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum M {
        N(f64),
        T(String),
    }
    let kg = match M::deserialize(d)? {
        M::N(x) => x,
        M::T(t) => parse_mass(&t).map_err(serde::de::Error::custom)?,
    };
    if kg.is_finite() && kg >= 0.0 {
        Ok(Some(kg))
    } else {
        Err(serde::de::Error::custom(format!(
            "mass {kg}: give a mass of 0 or more"
        )))
    }
}

/// `"0.16 kg"`, `"160 g"`, `"1.2 t"` (or a bare number: kg) in kg.
pub fn parse_mass(text: &str) -> Result<f64, String> {
    let t = text.trim();
    let split = t.find(|c: char| c.is_alphabetic()).unwrap_or(t.len());
    let (number, unit) = t.split_at(split);
    let x: f64 = number
        .trim()
        .parse()
        .map_err(|_| format!("mass \"{text}\": give a number and g, kg or t"))?;
    let factor = match unit.trim() {
        "" | "kg" => 1.0,
        "g" => 1e-3,
        "t" => 1e3,
        other => return Err(format!("mass \"{text}\": unit {other} (give g, kg or t)")),
    };
    Ok(x * factor)
}

/// Free keys: text, integer or boolean values, kept as text.
fn keys<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, String>, D::Error> {
    let raw: BTreeMap<String, toml::Value> = BTreeMap::deserialize(d)?;
    raw.into_iter()
        .map(|(k, v)| {
            let text = match v {
                toml::Value::String(s) => s,
                toml::Value::Integer(i) => i.to_string(),
                toml::Value::Float(f) => f.to_string(),
                toml::Value::Boolean(b) => b.to_string(),
                _ => {
                    return Err(serde::de::Error::custom(format!(
                        "key {k}: give a text or a number"
                    )));
                }
            };
            Ok((k, text))
        })
        .collect()
}

/// Whether `id` is a library id: letters, digits, `-`, `_` and `.`, not
/// empty.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

impl Item {
    /// What it refers to: `part X` or `assembly Y`.
    pub fn target(&self) -> String {
        match (&self.part, &self.assembly) {
            (Some(p), _) => format!("part {p}"),
            (None, Some(a)) => format!("assembly {a}"),
            (None, None) => "nothing".into(),
        }
    }

    fn check(&self, owner: &str) -> Result<(), String> {
        match (&self.part, &self.assembly) {
            (Some(_), Some(_)) | (None, None) => {
                return Err(format!(
                    "{owner}: an item gives either part or assembly (one of them)"
                ));
            }
            _ => {}
        }
        if !(self.quantity.is_finite() && self.quantity > 0.0) {
            return Err(format!(
                "{owner}: {} quantity {}: give a number above 0",
                self.target(),
                self.quantity
            ));
        }
        Ok(())
    }
}

impl PartsFile {
    /// Reads one file's text and checks it on its own: its header, its
    /// ids (valid, none twice), units, masses, quantities. What its items
    /// refer to is checked when the bill is made (another file may hold
    /// it).
    pub fn parse(text: &str) -> Result<Self, String> {
        let f: PartsFile = toml::from_str(text).map_err(|e| e.to_string())?;
        if let Some(format) = &f.format
            && format != PARTS_FORMAT
        {
            return Err(format!(
                "format \"{format}\": not a parts library ({PARTS_FORMAT})"
            ));
        }
        if let Some(v) = f.version
            && v > PARTS_FILE_VERSION
        {
            return Err(format!(
                "version {v}: newer than this program reads ({PARTS_FILE_VERSION}); update OpenOHL"
            ));
        }
        let mut ids = BTreeSet::new();
        for p in &f.parts {
            if !valid_id(&p.id) {
                return Err(format!(
                    "part \"{}\": an id of letters, digits, - _ and .",
                    p.id
                ));
            }
            if !ids.insert(p.id.as_str()) {
                return Err(format!("part {}: given twice", p.id));
            }
            if p.unit.trim().is_empty() {
                return Err(format!("part {}: give its unit (pcs, m, kg …)", p.id));
            }
        }
        for a in &f.assemblies {
            if !valid_id(&a.id) {
                return Err(format!(
                    "assembly \"{}\": an id of letters, digits, - _ and .",
                    a.id
                ));
            }
            if !ids.insert(a.id.as_str()) {
                return Err(format!("assembly {}: its id is given twice", a.id));
            }
            for i in &a.items {
                i.check(&format!("assembly {}", a.id))?;
            }
        }
        let mut types = BTreeSet::new();
        for t in &f.types {
            let owner = match &t.extension {
                Some(e) => format!("structure type {} extension {e}", t.structure_type),
                None => format!("structure type {}", t.structure_type),
            };
            if !types.insert((t.structure_type.as_str(), t.extension.as_deref())) {
                return Err(format!("{owner}: given twice"));
            }
            for i in &t.items {
                i.check(&owner)?;
            }
        }
        let mut insulators = BTreeSet::new();
        for s in &f.insulators {
            let owner = format!("insulator {}", s.id);
            if !insulators.insert(s.id.as_str()) {
                return Err(format!("{owner}: given twice"));
            }
            for i in &s.items {
                i.check(&owner)?;
            }
        }
        Ok(f)
    }
}

/// A parts library: the files of a folder (or one file) together.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartsLibrary {
    /// Parts by id, with the file each is in.
    pub parts: BTreeMap<String, (Part, String)>,
    /// Assemblies by id, with their file.
    pub assemblies: BTreeMap<String, (Assembly, String)>,
    /// Structure types (and extensions), with their file.
    pub types: BTreeMap<(String, Option<String>), (TypeParts, String)>,
    /// Insulator assemblies, with their file.
    pub insulators: BTreeMap<String, (InsulatorParts, String)>,
    /// The files read (their names), in order.
    pub files: Vec<String>,
}

impl PartsLibrary {
    /// The library of `files` (name, text): each read and checked, an id
    /// given in two files refused, an assembly holding itself (also
    /// through others) refused.
    pub fn from_texts(files: &[(String, String)]) -> Result<Self, String> {
        let mut lib = PartsLibrary::default();
        for (name, text) in files {
            let f = PartsFile::parse(text).map_err(|e| format!("{name}: {e}"))?;
            lib.add(f, name)?;
        }
        lib.check_cycles()?;
        Ok(lib)
    }

    /// Reads a file, or every `*.ohlparts` of a folder (by name); a folder
    /// without one: an empty library.
    pub fn load(path: &Path) -> Result<Self, String> {
        let paths = if path.is_dir() {
            ohl_core::files::files_with_extension(path, PARTS_FILE_EXTENSION)
        } else {
            vec![path.to_path_buf()]
        };
        let files = paths
            .iter()
            .map(|p| {
                let text =
                    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
                let name = p
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                Ok((name, text))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Self::from_texts(&files)
    }

    fn add(&mut self, f: PartsFile, file: &str) -> Result<(), String> {
        let twice = |what: &str, id: &str, other: &str| {
            format!("{file}: {what} {id}: given also in {other}")
        };
        for p in f.parts {
            if let Some((_, other)) = self.assemblies.get(&p.id) {
                return Err(twice("part", &p.id, other));
            }
            if let Some((_, other)) = self.parts.get(&p.id) {
                return Err(twice("part", &p.id, other));
            }
            self.parts.insert(p.id.clone(), (p, file.to_owned()));
        }
        for a in f.assemblies {
            if let Some((_, other)) = self.parts.get(&a.id) {
                return Err(twice("assembly", &a.id, other));
            }
            if let Some((_, other)) = self.assemblies.get(&a.id) {
                return Err(twice("assembly", &a.id, other));
            }
            self.assemblies.insert(a.id.clone(), (a, file.to_owned()));
        }
        for t in f.types {
            let key = (t.structure_type.clone(), t.extension.clone());
            if let Some((_, other)) = self.types.get(&key) {
                return Err(twice("structure type", &t.structure_type, other));
            }
            self.types.insert(key, (t, file.to_owned()));
        }
        for s in f.insulators {
            if let Some((_, other)) = self.insulators.get(&s.id) {
                return Err(twice("insulator", &s.id, other));
            }
            self.insulators.insert(s.id.clone(), (s, file.to_owned()));
        }
        self.files.push(file.to_owned());
        Ok(())
    }

    /// Refuses an assembly that holds itself, directly or through others.
    fn check_cycles(&self) -> Result<(), String> {
        // 0 not seen, 1 on the path, 2 done.
        let mut state: BTreeMap<&str, u8> = BTreeMap::new();
        fn visit<'a>(
            lib: &'a PartsLibrary,
            id: &'a str,
            state: &mut BTreeMap<&'a str, u8>,
            path: &mut Vec<&'a str>,
        ) -> Result<(), String> {
            match state.get(id) {
                Some(2) => return Ok(()),
                Some(1) => {
                    let from = path.iter().position(|p| *p == id).unwrap_or(0);
                    let mut cycle: Vec<&str> = path[from..].to_vec();
                    cycle.push(id);
                    return Err(format!("assembly {id} holds itself: {}", cycle.join(" ➡ ")));
                }
                _ => {}
            }
            let Some((a, _)) = lib.assemblies.get(id) else {
                return Ok(());
            };
            state.insert(id, 1);
            path.push(id);
            for i in &a.items {
                if let Some(sub) = &i.assembly {
                    visit(lib, sub, state, path)?;
                }
            }
            path.pop();
            state.insert(id, 2);
            Ok(())
        }
        for id in self.assemblies.keys() {
            visit(self, id, &mut state, &mut Vec::new())?;
        }
        Ok(())
    }

    /// What structure type `t` is built from (`extension`: what that adds), and
    /// whether that is the model's entry of a version of a route's own which the
    /// library does not list ([`crate::versions`]).
    pub fn structure_type(&self, t: &str, extension: Option<&str>) -> Option<(&TypeParts, bool)> {
        let key = |id: &str| (id.to_owned(), extension.map(str::to_owned));
        let (found, as_model) = first_own(t, |id| self.types.get(&key(id)))?;
        Some((&found.0, as_model))
    }

    /// What insulator assembly `id` is built from, as [`Self::structure_type`].
    pub fn insulator(&self, id: &str) -> Option<(&InsulatorParts, bool)> {
        let (found, as_model) = first_own(id, |id| self.insulators.get(id))?;
        Some((&found.0, as_model))
    }

    /// Whether it holds nothing.
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
            && self.assemblies.is_empty()
            && self.types.is_empty()
            && self.insulators.is_empty()
    }

    /// What its items refer to that it does not hold: one line each
    /// (`assembly X: part P not in the library`), for the library window.
    pub fn missing_references(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut check = |owner: String, items: &[Item]| {
            for i in items {
                let found = match (&i.part, &i.assembly) {
                    (Some(p), _) => self.parts.contains_key(p),
                    (None, Some(a)) => self.assemblies.contains_key(a),
                    (None, None) => true,
                };
                if !found {
                    out.push(format!("{owner}: {} not in the library", i.target()));
                }
            }
        };
        for (a, _) in self.assemblies.values() {
            check(format!("assembly {}", a.id), &a.items);
        }
        for (t, _) in self.types.values() {
            check(
                type_source(&t.structure_type, t.extension.as_deref()),
                &t.items,
            );
        }
        for (s, _) in self.insulators.values() {
            check(format!("insulator {}", s.id), &s.items);
        }
        out
    }

    /// The parts `items` × `factor` are made of, each with the assemblies
    /// it came through (outermost first); a reference not in the library
    /// as a part of that id with `missing`.
    fn expand(&self, items: &[Item], factor: f64, via: &mut Vec<String>, out: &mut Vec<Expanded>) {
        for i in items {
            let q = factor * i.quantity;
            match (&i.part, &i.assembly) {
                (Some(p), _) => out.push(Expanded {
                    part: p.clone(),
                    quantity: q,
                    via: via.clone(),
                    missing: !self.parts.contains_key(p),
                }),
                (None, Some(a)) => match self.assemblies.get(a) {
                    // Acyclic: checked when read.
                    Some((asm, _)) => {
                        via.push(a.clone());
                        self.expand(&asm.items, q, via, out);
                        via.pop();
                    }
                    None => out.push(Expanded {
                        part: a.clone(),
                        quantity: q,
                        via: via.clone(),
                        missing: true,
                    }),
                },
                (None, None) => {}
            }
        }
    }

    /// The key names its parts give, sorted (the exports' key columns).
    pub fn key_names(&self) -> Vec<String> {
        let mut out: BTreeSet<&String> = BTreeSet::new();
        for (p, _) in self.parts.values() {
            out.extend(p.keys.keys());
        }
        out.into_iter().cloned().collect()
    }
}

/// A part reached from a list, with how many and through what.
struct Expanded {
    part: String,
    quantity: f64,
    via: Vec<String>,
    missing: bool,
}

/// The note on `what` `id`, a route's own version, counted from the parts of the
/// model's entry.
fn as_the_models(what: &str, id: &str) -> Note {
    let entry = entry_of(id);
    Note {
        structure: None,
        text: format!(
            "NOT ON THE SAFE SIDE: {what} {id}: not in the parts library, counted with the parts \
             of {entry}. Left out: what that version changes. Why it can be unsafe: too few parts, \
             or others, are ordered. To make it safe: list {id} in the parts library, or compare \
             the two versions"
        ),
    }
}

/// `structure type T` or `structure type T extension E`.
fn type_source(t: &str, extension: Option<&str>) -> String {
    match extension {
        Some(e) => format!("structure type {t} extension {e}"),
        None => format!("structure type {t}"),
    }
}

/// One row of the bill: one part on one structure, from one source.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartRow {
    /// The structure's id.
    pub structure: String,
    /// Its routes.
    pub routes: Vec<String>,
    /// Its type (none: given by its attachments).
    pub structure_type: Option<String>,
    /// Its extension.
    pub extension: Option<String>,
    /// Where the part comes from: `structure type T`, `structure type T
    /// extension E` or `insulator I × n`.
    pub source: String,
    /// The assemblies it came through, outermost first.
    pub via: Vec<String>,
    /// The part's id.
    pub part: String,
    /// Its description ([`NOT_IN_LIBRARY`] when not in the library).
    pub description: String,
    /// Its unit (empty when not in the library).
    pub unit: String,
    /// How many, in its unit.
    pub quantity: f64,
    /// Their mass, kg (none: the part gives none, or it is not in the
    /// library).
    pub mass_kg: Option<f64>,
    /// The part is not in the library.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub missing: bool,
    /// The source without its count and by the model's entry, not a route's
    /// version of it (`insulator I`): what the comparison
    /// of two lines matches a structure's rows by ([`crate::parts_status`]).
    #[serde(skip)]
    pub source_key: String,
}

/// One part added up over the structures of the bill.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartTotal {
    /// The part's id.
    pub part: String,
    /// Its description.
    pub description: String,
    /// Its unit.
    pub unit: String,
    /// How many, in its unit.
    pub quantity: f64,
    /// Their mass, kg (none: the part gives none).
    pub mass_kg: Option<f64>,
    /// The structures holding it, in the line's order.
    pub structures: Vec<String>,
    /// The part's free keys.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, String>,
    /// The part is not in the library.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub missing: bool,
}

/// A note of the bill: what was not counted and why, about one structure
/// or the whole bill.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    /// The structure it is about (none: the bill).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structure: Option<String>,
    /// What.
    pub text: String,
}

/// The bill of parts of a line (or of a route, or chosen structures).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartsBill {
    /// The line's name.
    pub line: String,
    /// What it covers: `line`, `route <id>` or `structures`.
    pub scope: String,
    /// The library's files.
    pub library: Vec<String>,
    /// Every row, structure by structure in the line's order, each
    /// structure's rows in their sources' order.
    pub rows: Vec<PartRow>,
    /// Per part, by id.
    pub totals: Vec<PartTotal>,
    /// What was not counted, or counted from a part not in the library.
    pub notes: Vec<Note>,
    /// The key names of the library's parts (the exports' key columns).
    #[serde(skip)]
    pub key_names: Vec<String>,
    /// Every part's keys (for the totals of a part of a part filtered).
    #[serde(skip)]
    pub(crate) keys: BTreeMap<String, BTreeMap<String, String>>,
    /// The type each structure is counted as, by the structure's id.
    #[serde(skip)]
    pub(crate) types: BTreeMap<String, TypeRead>,
}

/// The type a structure is counted as.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TypeRead {
    /// The type's id, or that of the version its route's library set holds.
    pub id: String,
    /// The library says what that very version (with the structure's extension)
    /// is built from: not the model's in its place, not nothing.
    pub parts_known: bool,
}

/// The bill of parts of `line` (its typed structures resolved, as for
/// [`crate::bill_of_materials`]) from `library`: per structure what its
/// type, its extension and its insulator assemblies strung are built from
/// ([`crate::structure_parts`]: as the bill of materials counts them).
/// A structure without a type, a type or insulator assembly the library
/// does not list, a part or assembly not in it: said in the notes (a part
/// not in it also as a row and a total marked missing).
///
/// Expected cost: linear in the structures and the items expanded (no
/// solve).
pub fn parts_bill(line: &Line, library: &PartsLibrary) -> PartsBill {
    let mut found = Vec::new();
    let structures = crate::structure_parts(line, &mut found);
    let mut notes: Vec<Note> = found
        .into_iter()
        .map(|text| Note {
            structure: text.split_whitespace().next().map(str::to_owned),
            text,
        })
        .collect();
    notes.extend(versions::several(line).iter().map(|s| Note {
        structure: Some(s.structure.clone()),
        text: s.note(),
    }));
    let routes = line.structure_routes();
    let mut rows = Vec::new();
    let mut said_version: BTreeSet<String> = BTreeSet::new();
    let mut said_extension: BTreeSet<(String, String)> = BTreeSet::new();
    let mut said_insulator: BTreeSet<String> = BTreeSet::new();
    let mut types = BTreeMap::new();
    for sp in &structures {
        let note = |text: String| Note {
            structure: Some(sp.structure.clone()),
            text,
        };
        // (source, its key without the count, items, how many).
        let mut lists: Vec<(String, String, &[Item], f64)> = Vec::new();
        match &sp.structure_type {
            None => notes.push(note(format!(
                "{}: no structure type (given by its attachments): its body not counted",
                sp.structure
            ))),
            Some(t) => {
                let known = |e| (library.structure_type(t, e)).is_some_and(|(_, model)| !model);
                let read = TypeRead {
                    id: t.clone(),
                    parts_known: known(None)
                        && (sp.extension.as_deref()).is_none_or(|e| known(Some(e))),
                };
                types.insert(sp.structure.clone(), read);
                match library.structure_type(t, None) {
                    Some((tp, as_model)) => {
                        let source = type_source(t, None);
                        let key = type_source(entry_of(t), None);
                        lists.push((source, key, &tp.items, 1.0));
                        if as_model && said_version.insert(t.clone()) {
                            notes.push(as_the_models("structure type", t));
                        }
                    }
                    None => notes.push(note(format!(
                        "{}: structure type {t} not in the parts library: its body not counted",
                        sp.structure
                    ))),
                }
                if let Some(e) = &sp.extension {
                    match library.structure_type(t, Some(e)) {
                        Some((tp, as_model)) => {
                            let source = type_source(t, Some(e));
                            let key = type_source(entry_of(t), Some(e));
                            lists.push((source, key, &tp.items, 1.0));
                            if as_model && said_version.insert(t.clone()) {
                                notes.push(as_the_models("structure type", t));
                            }
                        }
                        None => {
                            if said_extension.insert((t.clone(), e.clone())) {
                                notes.push(Note {
                                    structure: None,
                                    text: format!(
                                        "structure type {t} extension {e}: not in the parts \
                                         library (the type's own parts only)"
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
        for ins in &sp.insulators {
            match library.insulator(&ins.id) {
                Some((ip, as_model)) => {
                    lists.push((
                        format!("insulator {} × {}", ins.id, ins.count),
                        format!("insulator {}", entry_of(&ins.id)),
                        &ip.items,
                        ins.count as f64,
                    ));
                    if as_model && said_insulator.insert(ins.id.clone()) {
                        notes.push(as_the_models("insulator", &ins.id));
                    }
                }
                None => {
                    if said_insulator.insert(ins.id.clone()) {
                        notes.push(Note {
                            structure: None,
                            text: format!(
                                "insulator {}: not in the parts library: its parts not counted",
                                ins.id
                            ),
                        });
                    }
                }
            }
        }
        for (source, source_key, items, factor) in lists {
            let mut expanded = Vec::new();
            library.expand(items, factor, &mut Vec::new(), &mut expanded);
            for x in expanded {
                let part = library.parts.get(&x.part).map(|(p, _)| p);
                if x.missing {
                    notes.push(note(format!(
                        "{}: {source}{}: {} not in the parts library",
                        sp.structure,
                        via_words(&x.via),
                        x.part
                    )));
                }
                rows.push(PartRow {
                    structure: sp.structure.clone(),
                    routes: routes.get(&sp.structure).cloned().unwrap_or_default(),
                    structure_type: sp.structure_type.clone(),
                    extension: sp.extension.clone(),
                    source: source.clone(),
                    via: x.via,
                    part: x.part,
                    description: part.map_or(NOT_IN_LIBRARY.into(), |p| p.description.clone()),
                    unit: part.map_or(String::new(), |p| p.unit.clone()),
                    quantity: x.quantity,
                    mass_kg: part.and_then(|p| p.mass_kg).map(|m| m * x.quantity),
                    missing: x.missing,
                    source_key: source_key.clone(),
                });
            }
        }
    }
    let keys = library
        .parts
        .iter()
        .filter(|(_, (p, _))| !p.keys.is_empty())
        .map(|(id, (p, _))| (id.clone(), p.keys.clone()))
        .collect();
    let mut bill = PartsBill {
        line: line.name.clone(),
        scope: "line".into(),
        library: library.files.clone(),
        rows,
        totals: Vec::new(),
        notes,
        key_names: library.key_names(),
        keys,
        types,
    };
    bill.add_up();
    bill
}

/// ` (through A → B)`, or nothing.
fn via_words(via: &[String]) -> String {
    if via.is_empty() {
        String::new()
    } else {
        format!(" (through {})", via.join(" ➡ "))
    }
}

/// A quantity as written in the exports: to the millionth, without
/// trailing zeros.
pub fn quantity_text(q: f64) -> String {
    let t = format!("{:.6}", (q * 1e6).round() / 1e6);
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" { "0".into() } else { t.to_owned() }
}

/// A mass, kg, to the gram; empty when none.
fn mass_text(m: Option<f64>) -> String {
    m.map_or(String::new(), |m| format!("{m:.3}"))
}

/// The totals per part of `rows` (`keys`: every part's keys).
fn totals_of(
    rows: &[PartRow],
    keys: &BTreeMap<String, BTreeMap<String, String>>,
) -> Vec<PartTotal> {
    let mut totals: BTreeMap<String, PartTotal> = BTreeMap::new();
    for r in rows {
        let t = totals.entry(r.part.clone()).or_insert_with(|| PartTotal {
            part: r.part.clone(),
            description: r.description.clone(),
            unit: r.unit.clone(),
            quantity: 0.0,
            mass_kg: Some(0.0),
            structures: Vec::new(),
            keys: keys.get(&r.part).cloned().unwrap_or_default(),
            missing: r.missing,
        });
        t.quantity += r.quantity;
        t.mass_kg = match (t.mass_kg, r.mass_kg) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        };
        if t.structures.last() != Some(&r.structure) {
            t.structures.push(r.structure.clone());
        }
    }
    totals.into_values().collect()
}

impl PartsBill {
    /// The totals made again from the rows.
    fn add_up(&mut self) {
        self.totals = totals_of(&self.rows, &self.keys);
    }

    /// The bill of the structures `keep` says (their notes, and the
    /// bill's own), totals made again.
    fn only(&self, scope: String, keep: impl Fn(&PartRow) -> bool, ids: &BTreeSet<String>) -> Self {
        let mut out = self.clone();
        out.scope = scope;
        out.rows.retain(keep);
        out.notes
            .retain(|n| n.structure.as_ref().is_none_or(|s| ids.contains(s)));
        out.add_up();
        out
    }

    /// The bill of the structures on `route` (a structure on several
    /// routes is in each route's bill, once in the line's); `line` gives
    /// the structures of the route that hold no part, for their notes.
    pub fn for_route(&self, line: &Line, route: &str) -> Self {
        let ids: BTreeSet<String> = line
            .structure_routes()
            .into_iter()
            .filter(|(_, r)| r.iter().any(|x| x == route))
            .map(|(s, _)| s)
            .collect();
        self.only(
            format!("route {route}"),
            |r| ids.contains(&r.structure),
            &ids,
        )
    }

    /// The bill of the structures `ids`.
    pub fn for_structures(&self, ids: &[String]) -> Self {
        let ids: BTreeSet<String> = ids.iter().cloned().collect();
        self.only("structures".into(), |r| ids.contains(&r.structure), &ids)
    }

    /// The mass of the bill, kg, and the parts counted without a mass.
    pub fn mass(&self) -> (f64, Vec<String>) {
        let mut kg = 0.0;
        let mut without = Vec::new();
        for t in &self.totals {
            match t.mass_kg {
                Some(m) => kg += m,
                None => without.push(t.part.clone()),
            }
        }
        (kg, without)
    }

    /// The parts of each structure: per structure the totals of its rows
    /// (structure, total), in the line's order.
    pub fn per_structure(&self) -> Vec<(String, PartTotal)> {
        self.rows
            .chunk_by(|a, b| a.structure == b.structure)
            .flat_map(|rows| {
                let s = rows[0].structure.clone();
                totals_of(rows, &self.keys)
                    .into_iter()
                    .map(move |t| (s.clone(), t))
            })
            .collect()
    }

    fn key_cells(&self, keys: &BTreeMap<String, String>) -> String {
        self.key_names
            .iter()
            .map(|k| format!(",{}", csv_field(keys.get(k).map_or("", String::as_str))))
            .collect()
    }

    fn key_header(&self) -> String {
        self.key_names
            .iter()
            .map(|k| format!(",{}", csv_field(&format!("key:{k}"))))
            .collect()
    }

    /// The header of [`PartsBill::rows_csv`] before the key columns.
    pub const ROWS_HEADER: &'static str = "structure,routes,structure_type,extension,source,via,\
part,description,unit,quantity,mass_kg,missing";

    /// The header of [`PartsBill::totals_csv`] before the key columns.
    pub const TOTALS_HEADER: &'static str =
        "part,description,unit,quantity,mass_kg,structures,structure_ids,missing";

    /// Every row as CSV: one per part on a structure and its source
    /// (routes and the assemblies it came through joined by `;`), the
    /// part's keys in `key:<name>` columns; a part not in the library
    /// `missing` = `yes`. Then the notes, each a row `# note`.
    pub fn rows_csv(&self) -> String {
        let mut out = format!("{}{}\n", Self::ROWS_HEADER, self.key_header());
        for r in &self.rows {
            let keys = self.keys.get(&r.part).cloned().unwrap_or_default();
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{},{},{},{},{}{}",
                csv_field(&r.structure),
                csv_field(&r.routes.join(";")),
                csv_field(r.structure_type.as_deref().unwrap_or("")),
                csv_field(r.extension.as_deref().unwrap_or("")),
                csv_field(&r.source),
                csv_field(&r.via.join(";")),
                csv_field(&r.part),
                csv_field(&r.description),
                csv_field(&r.unit),
                quantity_text(r.quantity),
                mass_text(r.mass_kg),
                if r.missing { "yes" } else { "" },
                self.key_cells(&keys),
            );
        }
        self.notes_csv(&mut out);
        out
    }

    /// The totals as CSV: one row per part (the structures holding it
    /// counted and listed, joined by `;`), its keys in `key:<name>`
    /// columns. Then the notes, each a row `# note`.
    pub fn totals_csv(&self) -> String {
        let mut out = format!("{}{}\n", Self::TOTALS_HEADER, self.key_header());
        for t in &self.totals {
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{}{}",
                csv_field(&t.part),
                csv_field(&t.description),
                csv_field(&t.unit),
                quantity_text(t.quantity),
                mass_text(t.mass_kg),
                t.structures.len(),
                csv_field(&t.structures.join(";")),
                if t.missing { "yes" } else { "" },
                self.key_cells(&t.keys),
            );
        }
        self.notes_csv(&mut out);
        out
    }

    fn notes_csv(&self, out: &mut String) {
        crate::notes_csv(out, self.notes.iter().map(|n| n.text.clone()));
    }

    /// The exchange file (format `ohl-parts-bill` version 2): the bill's
    /// scope, the line and library it is made from, its totals, rows and
    /// notes — what an ERP connection reads (as JSON).
    pub fn exchange(&self) -> Exchange<'_> {
        self.exchange_with(None)
    }

    /// [`PartsBill::exchange`] with the comparison `compared` of this
    /// line with another (each structure's status, each part's action,
    /// totals per action: [`crate::parts_status`]).
    pub fn exchange_with<'a>(
        &'a self,
        compared: Option<&'a crate::parts_status::DifferenceBill>,
    ) -> Exchange<'a> {
        let (mass_kg, without) = self.mass();
        Exchange {
            format: EXCHANGE_FORMAT,
            version: EXCHANGE_VERSION,
            line: &self.line,
            scope: &self.scope,
            library: &self.library,
            mass_kg,
            parts_without_mass: without,
            totals: &self.totals,
            rows: &self.rows,
            notes: &self.notes,
            compared: compared.map(crate::parts_status::DifferenceBill::exchange),
        }
    }

    /// A text table of the totals, the mass and the notes.
    pub fn text(&self) -> String {
        let mut out = format!(
            "Bill of parts of {} ({}), from {}\n",
            self.line,
            self.scope,
            if self.library.is_empty() {
                "no parts library".to_owned()
            } else {
                self.library.join(", ")
            }
        );
        let w = self
            .totals
            .iter()
            .map(|t| t.part.chars().count())
            .max()
            .unwrap_or(4)
            .max(4);
        let _ = writeln!(
            out,
            "{:<w$}  {:>12}  {:<5}  {:>10}  {:>10}  description",
            "part", "quantity", "unit", "mass [kg]", "structures"
        );
        for t in &self.totals {
            let _ = writeln!(
                out,
                "{:<w$}  {:>12}  {:<5}  {:>10}  {:>10}  {}",
                t.part,
                quantity_text(t.quantity),
                t.unit,
                t.mass_kg.map_or("—".into(), |m| format!("{m:.1}")),
                t.structures.len(),
                t.description
            );
        }
        let (kg, without) = self.mass();
        let _ = write!(out, "mass {kg:.1} kg");
        if !without.is_empty() {
            let _ = write!(out, " (without {}: no mass given)", without.join(", "));
        }
        out.push('\n');
        for n in &self.notes {
            let _ = writeln!(out, "note: {}", n.text);
        }
        out
    }
}

/// The exchange file of a bill ([`PartsBill::exchange`]).
#[derive(Debug, Serialize)]
pub struct Exchange<'a> {
    /// [`EXCHANGE_FORMAT`].
    pub format: &'static str,
    /// [`EXCHANGE_VERSION`].
    pub version: u32,
    /// The line's name.
    pub line: &'a str,
    /// `line`, `route <id>` or `structures`.
    pub scope: &'a str,
    /// The parts library's files.
    pub library: &'a [String],
    /// The mass of the parts that give one, kg.
    pub mass_kg: f64,
    /// The parts counted without a mass.
    pub parts_without_mass: Vec<String>,
    /// Per part.
    pub totals: &'a [PartTotal],
    /// Per part, structure and source.
    pub rows: &'a [PartRow],
    /// What was not counted and why.
    pub notes: &'a [Note],
    /// The comparison with another line (version 2; none: not compared).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compared: Option<crate::parts_status::ComparedExchange<'a>>,
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
