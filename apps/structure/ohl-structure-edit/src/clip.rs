// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A copy as text** (2026-12-21): what Copy puts on the system clipboard
//! and Paste reads, between two windows, two running programs, or kept as a
//! file. A small TOML text: a header (`format`, `version`, `what`, the
//! structure file version its tables are written in, the id of the structure
//! it comes from — never a path nor a person's name), then the tables exactly
//! as the structure file has them. They are read by the structure file's own
//! reader, so a new field of that format is carried without new code here.
//!
//! Only a text that starts as such a copy is taken; one of a newer program
//! is refused by name, never read in part.

use ohl_structures::{LibraryItem, StructureType};
use toml_edit::{DocumentMut, Item, Table};

/// The text's `format`.
pub const CLIP_FORMAT: &str = "ohl-structure-clip";

/// The format's version this program writes and reads.
pub const CLIP_VERSION: i64 = 1;

/// What a copy holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum What {
    /// A joint's detail: every end's connection, plates, crossing bolts.
    Joint,
    /// One member end's bolts, leg, gauges and distances.
    End,
    /// One member's section, class, buckling lengths and grade.
    Member,
    /// One plate's thickness and steel.
    Plate,
    /// Members with their joints, and the details of the joints whole in it.
    Part,
    /// Load cases.
    LoadCases,
    /// The pole: its outline and what it is made of.
    Pole,
    /// Equipment fixed to the structure.
    Equipment,
}

impl What {
    /// Every one.
    pub const ALL: [What; 8] = [
        What::Joint,
        What::End,
        What::Member,
        What::Plate,
        What::Part,
        What::LoadCases,
        What::Pole,
        What::Equipment,
    ];

    /// As the text says it.
    pub fn as_str(self) -> &'static str {
        match self {
            What::Joint => "joint",
            What::End => "end",
            What::Member => "member",
            What::Plate => "plate",
            What::Part => "part",
            What::LoadCases => "load_cases",
            What::Pole => "pole",
            What::Equipment => "equipment",
        }
    }
}

/// The header's own keys: the rest is the structure's.
const HEADER: [&str; 8] = [
    "format",
    "version",
    "what",
    "structure_version",
    "source",
    "of",
    "at",
    "open",
];

/// A copy.
#[derive(Debug, Clone)]
pub struct Clip {
    /// What it holds.
    pub what: What,
    /// The id of the structure it comes from.
    pub source: String,
    /// What it was copied from: the joint; the member (an end, a member);
    /// the plate.
    pub of: String,
    /// An end's joint.
    pub at: Option<String>,
    /// A part's joints that had members which were not copied: where it was
    /// joined to the rest.
    pub open: Vec<String>,
    /// The structure file version its tables are written in.
    pub structure_version: u32,
    /// The tables.
    pub tables: DocumentMut,
    /// What the tables name of the libraries where it was copied, for a
    /// structure whose libraries lack it: `used_section`, `used_material`
    /// (as a section library writes them) and `used_bolt`.
    pub used: DocumentMut,
}

/// The tables of [`Clip::used`].
pub const USED: [&str; 3] = ["used_section", "used_material", "used_bolt"];

impl Clip {
    /// Its text, for the clipboard.
    pub fn text(&self) -> String {
        let mut doc = DocumentMut::new();
        doc.insert("format", toml_edit::value(CLIP_FORMAT));
        doc.insert("version", toml_edit::value(CLIP_VERSION));
        doc.insert("what", toml_edit::value(self.what.as_str()));
        doc.insert(
            "structure_version",
            toml_edit::value(i64::from(self.structure_version)),
        );
        doc.insert("source", toml_edit::value(self.source.as_str()));
        doc.insert("of", toml_edit::value(self.of.as_str()));
        if let Some(at) = &self.at {
            doc.insert("at", toml_edit::value(at.as_str()));
        }
        if !self.open.is_empty() {
            let open: toml_edit::Array = self.open.iter().map(String::as_str).collect();
            doc.insert("open", toml_edit::value(open));
        }
        // (Values before tables, as a TOML text must have them.)
        for tables in [false, true] {
            for (k, v) in self.tables.iter() {
                if (v.is_table() || v.is_array_of_tables()) == tables && !HEADER.contains(&k) {
                    doc.insert(k, v.clone());
                }
            }
        }
        for (k, v) in self.used.iter() {
            doc.insert(k, v.clone());
        }
        placed(&mut doc);
        doc.to_string()
    }

    /// The copy `text` holds, or why there is none to paste.
    pub fn read(text: &str) -> Result<Self, String> {
        const NONE: &str = "The clipboard holds no OHL-Structure copy";
        if !text.trim_start().starts_with("format") || !text.contains(CLIP_FORMAT) {
            return Err(NONE.to_owned());
        }
        let mut doc: DocumentMut = text
            .parse()
            .map_err(|e| format!("The copy on the clipboard does not read: {e}"))?;
        let word = |k: &str| doc.get(k).and_then(Item::as_str).map(str::to_owned);
        if word("format").as_deref() != Some(CLIP_FORMAT) {
            return Err(NONE.to_owned());
        }
        let number = |k: &str| {
            doc.get(k)
                .and_then(Item::as_integer)
                .ok_or_else(|| format!("The copy on the clipboard gives no {k}"))
        };
        let version = number("version")?;
        if version > CLIP_VERSION {
            return Err(format!(
                "The copy was made by a newer version of the program (copy format {version}, this \
                 one reads {CLIP_VERSION})"
            ));
        }
        let structure_version = number("structure_version")?;
        let ours = ohl_structures::structures::STRUCTURE_FILE_VERSION;
        if structure_version > i64::from(ours) {
            return Err(format!(
                "The copy was made by a newer version of the program (structure file version \
                 {structure_version}, this one reads {ours})"
            ));
        }
        let what = word("what").unwrap_or_default();
        let what = What::ALL
            .into_iter()
            .find(|w| w.as_str() == what)
            .ok_or_else(|| {
                format!("This version of the program cannot paste a copy of \"{what}\"")
            })?;
        let (source, of, at) = (
            word("source").unwrap_or_default(),
            word("of").ok_or("The copy on the clipboard does not say what it is of")?,
            word("at"),
        );
        let open = doc.get("open").and_then(Item::as_array);
        let open = open
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        for k in HEADER {
            doc.remove(k);
        }
        let mut used = DocumentMut::new();
        for k in USED {
            if let Some(v) = doc.remove(k) {
                used.insert(k, v);
            }
        }
        let clip = Self {
            what,
            source,
            of,
            at,
            open,
            structure_version: u32::try_from(structure_version).unwrap_or(1),
            tables: doc,
            used,
        };
        // Read as a structure once: what is wrong in it is said now.
        clip.structure()?;
        Ok(clip)
    }

    /// Its tables as a structure file's text (a structure of these parts
    /// only), and that structure read.
    pub fn structure(&self) -> Result<(String, StructureType), String> {
        let mut doc = DocumentMut::new();
        doc.insert("id", toml_edit::value("copy"));
        doc.insert("name", toml_edit::value("copy"));
        doc.insert(
            "version",
            toml_edit::value(i64::from(self.structure_version)),
        );
        for tables in [false, true] {
            for (k, v) in self.tables.iter() {
                if (v.is_table() || v.is_array_of_tables()) == tables
                    && !matches!(k, "id" | "name" | "version" | "fields")
                {
                    doc.insert(k, v.clone());
                }
            }
        }
        if doc.get("kind").is_none() {
            doc.insert("kind", toml_edit::value("lattice"));
        }
        placed(&mut doc);
        let text = doc.to_string();
        let t = StructureType::parse(std::path::Path::new("copy.ohls"), &text)
            .map_err(|e| format!("The copy on the clipboard does not read: {}", e.message))?;
        Ok((text, t))
    }

    /// The one table it holds under `key` (an end's fields, a member, a
    /// plate).
    pub fn table(&self, key: &str) -> Option<&Table> {
        match self.tables.get(key)? {
            Item::Table(t) => Some(t),
            Item::ArrayOfTables(a) => a.iter().next(),
            _ => None,
        }
    }

    /// What it is, in words ("joint L4A's detail, from tower-7").
    pub fn words(&self) -> String {
        let what = match self.what {
            What::Joint => format!("joint {}'s detail", self.of),
            What::End => format!("{}'s end at {}", self.of, self.at.as_deref().unwrap_or("?")),
            What::Member => format!("member {}'s section and data", self.of),
            What::Plate => format!("plate {}'s thickness and steel", self.of),
            What::Part | What::LoadCases | What::Pole | What::Equipment => self.of.clone(),
        };
        format!("{what}, from {}", self.source)
    }
}

/// The tables' own places in the text they were copied from forgotten: they
/// are written in the order they are in.
fn placed(doc: &mut DocumentMut) {
    fn free(t: &mut Table) {
        t.set_position(None);
        for (_, item) in t.iter_mut() {
            match item {
                Item::Table(t) => free(t),
                Item::ArrayOfTables(a) => a.iter_mut().for_each(free),
                _ => {}
            }
        }
    }
    for (_, item) in doc.iter_mut() {
        match item {
            Item::Table(t) => free(t),
            Item::ArrayOfTables(a) => a.iter_mut().for_each(free),
            _ => {}
        }
    }
}

/// The fields of a member its copy carries: what it is made of and how it
/// is checked, not where it is, how it is turned nor its group.
pub const MEMBER_FIELDS: [&str; 10] = [
    "section",
    "kind",
    "k",
    "lk",
    "capacity_tension",
    "capacity_compression",
    "bending",
    "check",
    "design",
    "bolt_grade",
];

fn row<'a>(doc: &'a DocumentMut, key: &str, id: &str) -> Option<&'a Table> {
    doc.get(key)?
        .as_array_of_tables()?
        .iter()
        .find(|x| x.get("id").and_then(Item::as_str) == Some(id))
}

fn clip(t: &StructureType, what: What, of: &str, at: Option<&str>) -> Clip {
    Clip {
        what,
        source: t.id.clone(),
        of: of.to_owned(),
        at: at.map(str::to_owned),
        open: Vec::new(),
        structure_version: t.version.unwrap_or(1),
        tables: DocumentMut::new(),
        used: DocumentMut::new(),
    }
}

/// A copy of member `m`'s end at joint `j`: its bolts, leg, gauges and
/// distances. None: nothing given there.
pub fn copy_end(doc: &DocumentMut, t: &StructureType, m: &str, j: &str) -> Option<Clip> {
    let fields = crate::connection_edits::carried(doc, m, j);
    if fields.is_empty() {
        return None;
    }
    let mut c = clip(t, What::End, m, Some(j));
    c.tables.insert("fields", Item::Table(fields));
    Some(c)
}

/// A copy of member `m`'s section and data ([`MEMBER_FIELDS`]).
pub fn copy_member(doc: &DocumentMut, t: &StructureType, m: &str) -> Option<Clip> {
    let from = row(doc, "member", m)?;
    let mut x = Table::new();
    for (k, v) in from.iter() {
        if MEMBER_FIELDS.contains(&k) {
            x.insert(k, v.clone());
        }
    }
    let mut c = clip(t, What::Member, m, None);
    // The bolt grade it names, for a structure that has none of that name.
    if let Some(g) = x.get("bolt_grade").and_then(Item::as_str)
        && let Some(a) = doc.get("bolt_grade").and_then(Item::as_array_of_tables)
    {
        let mut rows = toml_edit::ArrayOfTables::new();
        for r in a.iter().filter(|r| grade_of(r) == Some(g)) {
            rows.push(r.clone());
        }
        c.tables.insert("bolt_grade", Item::ArrayOfTables(rows));
    }
    c.tables.insert("fields", Item::Table(x));
    Some(c)
}

/// A copy of plate `p`'s thickness and steel.
pub fn copy_plate(doc: &DocumentMut, t: &StructureType, p: &str) -> Option<Clip> {
    let from = row(doc, "plate", p)?;
    let mut x = Table::new();
    for k in ["thickness", "material"] {
        if let Some(v) = from.get(k) {
            x.insert(k, v.clone());
        }
    }
    let mut c = clip(t, What::Plate, p, None);
    c.tables.insert("fields", Item::Table(x));
    Some(c)
}

/// A copy of the load cases at `which` places of the file's list. None: none
/// there.
pub fn copy_cases(doc: &DocumentMut, t: &StructureType, which: &[usize]) -> Option<Clip> {
    let all = doc.get("load_case")?.as_array_of_tables()?;
    let mut rows = toml_edit::ArrayOfTables::new();
    for k in which {
        if let Some(x) = all.get(*k) {
            rows.push(x.clone());
        }
    }
    let of = match rows.len() {
        0 => return None,
        1 => format!(
            "load case \"{}\"",
            rows.get(0)?
                .get("name")
                .and_then(Item::as_str)
                .unwrap_or("")
        ),
        n => format!("{n} load cases"),
    };
    let mut c = clip(t, What::LoadCases, &of, None);
    c.tables.insert("load_case", Item::ArrayOfTables(rows));
    Some(c)
}

/// How load cases were pasted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CasesPasted {
    /// Added under their own name.
    pub added: Vec<String>,
    /// The same as here already.
    pub there: Vec<String>,
    /// Another case of the name is here, which stays: its name, and the one
    /// the pasted has.
    pub renamed: Vec<(String, String)>,
}

/// Load case copy `c` added to `doc`: none there is changed.
pub fn paste_cases(doc: &mut DocumentMut, c: &Clip) -> Result<CasesPasted, String> {
    let mut out = CasesPasted::default();
    let empty = toml_edit::ArrayOfTables::new();
    let new = c
        .tables
        .get("load_case")
        .and_then(Item::as_array_of_tables)
        .unwrap_or(&empty);
    let name = |t: &Table| {
        t.get("name")
            .and_then(Item::as_str)
            .unwrap_or("")
            .to_owned()
    };
    // (What a table says, however it is laid out.)
    let says = |t: &Table| toml::from_str::<toml::Table>(&t.to_string()).ok();
    let mut take = toml_edit::ArrayOfTables::new();
    for x in new.iter() {
        let n = name(x);
        let here: Vec<&Table> = doc
            .get("load_case")
            .and_then(Item::as_array_of_tables)
            .into_iter()
            .flat_map(|a| a.iter())
            .collect();
        match here.iter().find(|h| name(h) == n) {
            Some(h) if says(h).is_some() && says(h) == says(x) => out.there.push(n),
            Some(_) => {
                let free = (1..)
                    .map(|k| match k {
                        1 => format!("{n} (copy)"),
                        k => format!("{n} (copy {k})"),
                    })
                    .find(|f| here.iter().all(|h| name(h) != *f))
                    .unwrap_or_default();
                let mut x = x.clone();
                x.insert("name", toml_edit::value(free.as_str()));
                take.push(x);
                out.renamed.push((n, free));
            }
            None => {
                take.push(x.clone());
                out.added.push(n);
            }
        }
    }
    let mut text = DocumentMut::new();
    text.insert("load_case", Item::ArrayOfTables(take));
    crate::raise_version(doc, i64::from(c.structure_version));
    crate::merge_load_cases(doc, &text.to_string())?;
    Ok(out)
}

/// A copy of the equipment at `which` places of the file's list. None: none
/// there.
pub fn copy_equipment(doc: &DocumentMut, t: &StructureType, which: &[usize]) -> Option<Clip> {
    let all = doc.get("equipment")?.as_array_of_tables()?;
    let mut rows = toml_edit::ArrayOfTables::new();
    let mut names = Vec::new();
    for k in which {
        if let (Some(x), Some(e)) = (all.get(*k), t.equipment.get(*k)) {
            rows.push(x.clone());
            names.push(e.name(*k));
        }
    }
    if names.is_empty() {
        return None;
    }
    let of = format!("equipment {}", names.join(", "));
    let mut c = clip(t, What::Equipment, &of, None);
    c.tables.insert("equipment", Item::ArrayOfTables(rows));
    Some(c)
}

/// Equipment copy `c` added to that of `doc`; its names there.
pub fn paste_equipment(doc: &mut DocumentMut, c: &Clip) -> Vec<String> {
    let mut one = DocumentMut::new();
    if let Some(rows) = c.tables.get("equipment") {
        one.insert("equipment", rows.clone());
    }
    placed(&mut one);
    let Some(Item::ArrayOfTables(rows)) = one.remove("equipment") else {
        return Vec::new();
    };
    crate::raise_version(doc, i64::from(c.structure_version));
    crate::equipment::append(doc, &rows)
}

/// A copy of the pole described in the file. None: no pole in it.
pub fn copy_pole(doc: &DocumentMut, t: &StructureType) -> Option<Clip> {
    let pole = doc.get("pole")?.as_table()?;
    let n = pole
        .get("outline")
        .and_then(Item::as_array_of_tables)
        .map_or(0, toml_edit::ArrayOfTables::len);
    let mut c = clip(t, What::Pole, &format!("the pole, {n} height(s)"), None);
    if let Some(k) = doc.get("kind") {
        c.tables.insert("kind", k.clone());
    }
    c.tables.insert("pole", Item::Table(pole.clone()));
    Some(c)
}

/// Pole copy `c` in the place of the pole of `doc`.
pub fn paste_pole(doc: &mut DocumentMut, c: &Clip) {
    let Some(pole) = c.tables.get("pole").cloned() else {
        return;
    };
    crate::raise_version(doc, i64::from(c.structure_version));
    doc.remove("pole");
    let mut one = DocumentMut::new();
    one.insert("pole", pole);
    placed(&mut one);
    if let Some(p) = one.remove("pole") {
        doc.insert("pole", p);
    }
}

/// Writes the fields of a member or plate copy `c` onto the row `ids` of
/// `key` (`member`, `plate`): `fields` replaced, one the copy does not give
/// taken out. How many rows were found.
fn put(doc: &mut DocumentMut, c: &Clip, key: &str, ids: &[String], fields: &[&str]) -> usize {
    let Some(from) = c.table("fields").cloned() else {
        return 0;
    };
    let Some(rows) = doc.get_mut(key).and_then(Item::as_array_of_tables_mut) else {
        return 0;
    };
    let mut n = 0;
    for x in rows.iter_mut() {
        if !x
            .get("id")
            .and_then(Item::as_str)
            .is_some_and(|id| ids.iter().any(|i| i == id))
        {
            continue;
        }
        n += 1;
        for k in fields {
            match from.get(k) {
                Some(v) => {
                    // (A sub-table inline: it keeps with its row.)
                    let v = match v {
                        Item::Table(t) => Item::Value(toml_edit::Value::InlineTable(
                            t.clone().into_inline_table(),
                        )),
                        other => other.clone(),
                    };
                    x.insert(k, v);
                }
                None => {
                    x.remove(k);
                }
            }
        }
    }
    n
}

/// Member copy `c` onto members `ids`: their section and data replaced,
/// their place, turn and group kept.
pub fn paste_member(doc: &mut DocumentMut, c: &Clip, ids: &[String]) -> usize {
    crate::raise_version(doc, i64::from(c.structure_version));
    bring_grades(doc, c);
    put(doc, c, "member", ids, &MEMBER_FIELDS)
}

fn grade_of(x: &Table) -> Option<&str> {
    x.get("grade").and_then(Item::as_str)
}

/// The bolt grades of copy `c` that `doc` does not have, written there. One
/// of the same name stays as it is there: said by those of `c` returned, when
/// a strength differs.
pub fn bring_grades(doc: &mut DocumentMut, c: &Clip) -> Vec<String> {
    let mut other = Vec::new();
    let Some(from) = c
        .tables
        .get("bolt_grade")
        .and_then(Item::as_array_of_tables)
    else {
        return other;
    };
    for x in from.iter() {
        let Some(g) = grade_of(x) else { continue };
        let there = doc
            .get("bolt_grade")
            .and_then(Item::as_array_of_tables)
            .and_then(|a| a.iter().find(|r| grade_of(r) == Some(g)));
        match there {
            Some(r) => {
                let word = |t: &Table, k: &str| t.get(k).and_then(Item::as_str).map(str::to_owned);
                if ["ultimate", "yield"]
                    .iter()
                    .any(|k| word(r, k) != word(x, k))
                {
                    other.push(g.to_owned());
                }
            }
            None => {
                let mut x = x.clone();
                x.set_position(None);
                if doc.get("bolt_grade").is_none() {
                    doc.insert("bolt_grade", Item::ArrayOfTables(Default::default()));
                }
                if let Some(a) = doc
                    .get_mut("bolt_grade")
                    .and_then(Item::as_array_of_tables_mut)
                {
                    a.push(x);
                }
            }
        }
    }
    other
}

/// Plate copy `c` onto plates `ids`: their thickness and steel.
pub fn paste_plate(doc: &mut DocumentMut, c: &Clip, ids: &[String]) -> usize {
    put(doc, c, "plate", ids, &["thickness", "material"])
}

/// End copy `c` onto the member ends `ends` (member, joint): what each bolts
/// onto and where its bolts are given by place kept.
pub fn paste_end(doc: &mut DocumentMut, c: &Clip, ends: &[(String, String)]) -> usize {
    let Some(fields) = c.table("fields").cloned() else {
        return 0;
    };
    crate::raise_version(doc, i64::from(c.structure_version));
    for (m, j) in ends {
        crate::connection_edits::put_carried(doc, m, j, &fields);
    }
    ends.len()
}

/// Joint `joint`'s detail taken out: its ends' connections, plates and
/// crossing bolts (a splice stays: a copy does not carry it). How many
/// tables went.
pub fn cut_joint(doc: &mut DocumentMut, joint: &str) -> usize {
    let mut n = 0;
    for key in ["connection", "plate", "crossing"] {
        let Some(a) = doc.get_mut(key).and_then(Item::as_array_of_tables_mut) else {
            continue;
        };
        let before = a.len();
        a.retain(|x| x.get("joint").and_then(Item::as_str) != Some(joint));
        n += before - a.len();
        if a.is_empty() {
            doc.remove(key);
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (DocumentMut, StructureType) {
        let t = StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap();
        (text.parse().unwrap(), t)
    }

    const POLE: &str = "id = \"P\"\nname = \"p\"\nkind = \"pole\"\nversion = 7\n\
        [pole]\nshape = \"round\"\nmaterial = \"wood\"\n\
        [[pole.outline]]\nz = \"0 m\"\ndiameter = \"300 mm\"\n\
        [[pole.outline]]\nz = \"9 m\"\ndiameter = \"200 mm\"\n\
        [[load_case]]\nname = \"wind left\"\nstrength = 0.9\n\
        [[load_case]]\nname = \"ice\"\n";

    /// Cases pasted into another structure: none there is changed, one that
    /// is there already is not doubled, another of the name gets its own.
    #[test]
    fn load_cases_pasted_change_none_there() {
        let (doc, t) = read(POLE);
        let c = copy_cases(&doc, &t, &[0, 1]).unwrap();
        let c = Clip::read(&c.text()).unwrap();
        let (mut other, _) = read(
            "id = \"Q\"\nname = \"q\"\nkind = \"pole\"\n[[load_case]]\nname = \"ice\"\n\
             [[load_case]]\nname = \"wind left\"\nstrength = 0.8\n",
        );
        let p = paste_cases(&mut other, &c).unwrap();
        assert_eq!(p.there, ["ice"]);
        assert_eq!(p.added, Vec::<String>::new());
        let renamed = [("wind left".to_owned(), "wind left (copy)".to_owned())];
        assert_eq!(p.renamed, renamed);
        let (_, t) = read(&other.to_string());
        let strength = |k: usize| t.load_cases[k].get("strength").and_then(|v| v.as_float());
        assert_eq!(t.load_cases.len(), 3);
        assert_eq!((strength(1), strength(2)), (Some(0.8), Some(0.9)));
    }

    /// A pole pasted takes the place of the one there; back again the file
    /// says the same.
    #[test]
    fn a_pole_pasted_takes_the_place_of_the_one_there() {
        let (doc, t) = read(POLE);
        let c = Clip::read(&copy_pole(&doc, &t).unwrap().text()).unwrap();
        let (mut other, _) = read("id = \"Q\"\nname = \"q\"\nkind = \"pole\"\n");
        paste_pole(&mut other, &c);
        let (_, there) = read(&other.to_string());
        assert_eq!(there.pole, t.pole);
        let mut back = doc.clone();
        paste_pole(&mut back, &c);
        assert_eq!(read(&back.to_string()).1, t);
    }
}
