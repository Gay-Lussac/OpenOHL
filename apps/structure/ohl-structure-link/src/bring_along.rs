// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What a copy needs of the libraries** (2026-12-21), for a paste into
//! another structure. A structure file names its cross-sections, steels and
//! bolts; what they are is in the libraries beside it. The copy carries what
//! it names ([`with_used`]); before a paste each is compared with the
//! libraries there ([`bring_along`]):
//!
//! - the same name with the same values: used as it is;
//! - the same name with other values: nothing there is changed; the copy's
//!   gets a name of its own and the pasted members take it;
//! - missing: it comes along.
//!
//! What comes along is written into one section library file of the
//! structure's own ([`COPIED_FILE`]), whole (shape, dimensions, material), and
//! only what the pasted parts name in the end ([`Brought::library_text`]). A
//! bolt of a bolt library that is not the same there is written at the
//! connection by its diameter, hole and grade.

use std::collections::{BTreeMap, BTreeSet};

use ohl_sections::{Material, Section, SectionLibrary};
use ohl_structure_edit::clip::Clip;
use ohl_structure_edit::section_library::copy_id;
use ohl_structures::bolts::{BoltLibrary, BoltType};
use ohl_structures::{LibraryItem, StructureType};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, TableLike};

/// The file name of the section library what comes along is written into, in
/// the structure's `Sections` folder.
pub const COPIED_FILE: &str = "copied-sections.ohlsec";

fn word<'a>(t: &'a dyn TableLike, k: &str) -> Option<&'a str> {
    t.get(k).and_then(Item::as_str)
}

/// Every table of `item` and those in it, each with the key it is under.
fn each_table(key: &str, item: &mut Item, f: &mut dyn FnMut(&str, &mut dyn TableLike)) {
    match item {
        Item::ArrayOfTables(a) => {
            for t in a.iter_mut() {
                each_in(key, t, f);
            }
        }
        Item::Value(toml_edit::Value::Array(a)) => {
            for v in a.iter_mut() {
                if let Some(t) = v.as_inline_table_mut() {
                    each_in(key, t, f);
                }
            }
        }
        other => {
            if let Some(t) = other.as_table_like_mut() {
                each_in(key, t, f);
            }
        }
    }
}

fn each_in(key: &str, t: &mut dyn TableLike, f: &mut dyn FnMut(&str, &mut dyn TableLike)) {
    f(key, t);
    for (k, v) in t.iter_mut() {
        let k = k.get().to_owned();
        each_table(&k, v, f);
    }
}

/// The tables a copy names its library items in.
fn naming(clip: &mut Clip, f: &mut dyn FnMut(&str, &mut dyn TableLike)) {
    for k in [
        "member",
        "plate",
        "connection",
        "crossing",
        "splice",
        "fields",
        "pole",
    ] {
        if let Some(item) = clip.tables.get_mut(k) {
            each_table(k, item, f);
        }
    }
}

/// The names of the sections, materials and bolts copy `clip` gives.
fn named(clip: &Clip) -> [BTreeSet<String>; 3] {
    let mut out: [BTreeSet<String>; 3] = Default::default();
    naming(&mut clip.clone(), &mut |key, t| {
        for (k, k_of) in ["section", "material", "bolt"].iter().enumerate() {
            // (A bolt is named where its diameter or count is.)
            if *k_of == "bolt" && !key.ends_with("bolts") {
                continue;
            }
            if let Some(s) = word(t, k_of) {
                out[k].insert(s.to_owned());
            }
        }
    });
    out
}

/// A bolt's values as one short text, to tell two of one name apart.
fn values_of(b: &BoltType) -> String {
    let b = BoltType {
        name: None,
        description: None,
        ..b.clone()
    };
    let h = format!("{b:?}")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, c| {
            (h ^ u64::from(c)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{h:016x}")
}

fn mm(l: ohl_core::units::Length) -> String {
    format!("{} mm", (l.si() * 1e6).round() / 1e3)
}

/// `clip` with what it names of the libraries of the structure copied from:
/// `files` are the section library's files, `sections` that library, `bolts`
/// the bolt library.
pub fn with_used(
    clip: &mut Clip,
    files: &[&DocumentMut],
    sections: &SectionLibrary,
    bolts: &BoltLibrary,
) {
    let [names, mut steels, bolt_names] = named(clip);
    let find = |key: &str, id: &str| {
        files
            .iter()
            .filter_map(|d| d.get(key)?.as_array_of_tables())
            .flat_map(ArrayOfTables::iter)
            .find(|t| word(*t, "id") == Some(id))
            .cloned()
    };
    let mut rows = ArrayOfTables::new();
    for id in &names {
        let (Some(mut t), Some(s)) = (find("section", id), sections.section(id)) else {
            continue;
        };
        // (Its file's default material, written out.)
        if let Some(m) = &s.material {
            t.insert("material", toml_edit::value(m.as_str()));
            steels.insert(m.clone());
        }
        rows.push(t);
    }
    let mut materials = ArrayOfTables::new();
    for t in steels.iter().filter_map(|id| find("material", id)) {
        materials.push(t);
    }
    let mut b = ArrayOfTables::new();
    for x in bolt_names.iter().filter_map(|id| bolts.get(id)) {
        let mut t = Table::new();
        t.insert("id", toml_edit::value(x.id.as_str()));
        t.insert("diameter", toml_edit::value(mm(x.diameter)));
        if let Some(h) = x.hole {
            t.insert("hole", toml_edit::value(mm(h)));
        }
        if let Some(g) = &x.grade {
            t.insert("grade", toml_edit::value(g.as_str()));
        }
        t.insert("values", toml_edit::value(values_of(x)));
        b.push(t);
    }
    let mut used = DocumentMut::new();
    for (k, a) in ohl_structure_edit::clip::USED
        .into_iter()
        .zip([rows, materials, b])
    {
        if !a.is_empty() {
            used.insert(k, Item::ArrayOfTables(a));
        }
    }
    clip.used = used;
}

/// A section or a material that comes along.
#[derive(Debug, Clone)]
struct Along {
    /// `section` or `material`.
    key: &'static str,
    /// Its name where it was copied, and here.
    was: String,
    now: String,
    /// As the library writes it, under its name here.
    table: Table,
}

/// A copy made ready for another structure's libraries.
#[derive(Debug, Clone)]
pub struct Brought {
    /// The copy, its names those here.
    pub clip: Clip,
    /// The section library here with what comes along.
    pub sections: SectionLibrary,
    /// What to say, beside what comes along: the bolts written out.
    pub notes: Vec<String>,
    along: Vec<Along>,
}

/// The two sections have the same shape, dimensions and given properties.
fn same_section(a: &Section, b: &Section) -> bool {
    a.shape == b.shape && a.given == b.given
}

/// The two materials have the same values.
fn same_material(a: &Material, b: &Material) -> bool {
    let plain = |m: &Material| Material {
        id: String::new(),
        name: String::new(),
        description: String::new(),
        ..m.clone()
    };
    plain(a) == plain(b)
}

/// `id`, or a name made from it for a copy that came along before.
fn a_copy_of(x: &str, id: &str) -> bool {
    x == id
        || x.strip_prefix(id)
            .and_then(|r| r.strip_prefix("-copy"))
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
}

/// `clip` for structure `t` with the libraries `sections` and `bolts`.
/// Err: what the copy says of its libraries does not read.
pub fn bring_along(
    clip: &Clip,
    t: &StructureType,
    sections: &SectionLibrary,
    bolts: &BoltLibrary,
) -> Result<Brought, String> {
    let mut out = Brought {
        clip: clip.clone(),
        sections: sections.clone(),
        notes: Vec::new(),
        along: Vec::new(),
    };
    let tables = |k: &str| {
        clip.used
            .get(k)
            .and_then(Item::as_array_of_tables)
            .cloned()
            .unwrap_or_default()
    };
    let mut doc = DocumentMut::new();
    doc.insert(
        "format",
        toml_edit::value(ohl_sections::SECTION_FILE_FORMAT),
    );
    doc.insert(
        "version",
        toml_edit::value(i64::from(ohl_sections::SECTION_FILE_VERSION)),
    );
    doc.insert("material", Item::ArrayOfTables(tables("used_material")));
    doc.insert("section", Item::ArrayOfTables(tables("used_section")));
    let from = SectionLibrary::parse(&doc.to_string())
        .map_err(|e| format!("the copy's cross-sections do not read: {e}"))?;
    let own = |a: &[toml::Table]| -> Vec<String> {
        a.iter()
            .filter_map(|x| x.get("id")?.as_str().map(str::to_owned))
            .collect()
    };
    let mut taken = [own(&t.sections), own(&t.materials)];
    taken[0].extend(sections.sections.iter().map(|s| s.id.clone()));
    taken[1].extend(sections.materials.iter().map(|m| m.id.clone()));
    let new_name = |taken: &mut Vec<String>, id: &str| {
        let n = if taken.iter().any(|x| x == id) {
            copy_id(taken.iter().map(String::as_str), id)
        } else {
            id.to_owned()
        };
        taken.push(n.clone());
        n
    };
    let table_of = |key: &str, id: &str| {
        tables(key)
            .iter()
            .find(|x| word(*x, "id") == Some(id))
            .cloned()
            .unwrap_or_default()
    };
    let mut steel: BTreeMap<String, String> = BTreeMap::new();
    for m in &from.materials {
        let there = sections
            .materials
            .iter()
            .find(|x| a_copy_of(&x.id, &m.id) && same_material(x, m));
        let now = match there {
            Some(x) => x.id.clone(),
            None => {
                let now = new_name(&mut taken[1], &m.id);
                let mut table = table_of("used_material", &m.id);
                noted(&mut table, &now, clip);
                out.sections.materials.push(Material {
                    id: now.clone(),
                    ..m.clone()
                });
                out.along.push(Along {
                    key: "material",
                    was: m.id.clone(),
                    now: now.clone(),
                    table,
                });
                now
            }
        };
        steel.insert(m.id.clone(), now);
    }
    let mut section: BTreeMap<String, String> = BTreeMap::new();
    for s in &from.sections {
        let material = s
            .material
            .as_ref()
            .map(|m| steel.get(m).cloned().unwrap_or_else(|| m.clone()));
        let there = sections
            .sections
            .iter()
            .find(|x| a_copy_of(&x.id, &s.id) && same_section(x, s) && x.material == material);
        let now = match there {
            Some(x) => x.id.clone(),
            None => {
                let now = new_name(&mut taken[0], &s.id);
                let mut table = table_of("used_section", &s.id);
                noted(&mut table, &now, clip);
                if let Some(m) = &material {
                    table.insert("material", toml_edit::value(m.as_str()));
                }
                out.sections.sections.push(Section {
                    id: now.clone(),
                    material,
                    ..s.clone()
                });
                out.along.push(Along {
                    key: "section",
                    was: s.id.clone(),
                    now: now.clone(),
                    table,
                });
                now
            }
        };
        section.insert(s.id.clone(), now);
    }
    // The bolts of a library that are not the same here.
    let carried = tables("used_bolt");
    let mut written: BTreeSet<String> = BTreeSet::new();
    let mut unknown: BTreeSet<String> = BTreeSet::new();
    naming(&mut out.clip, &mut |key, x| {
        for (k, names) in [("section", &section), ("material", &steel)] {
            if let Some(n) = word(x, k).and_then(|s| names.get(s)).cloned() {
                x.insert(k, toml_edit::value(n));
            }
        }
        if !key.ends_with("bolts") {
            return;
        }
        let Some(id) = word(x, "bolt").map(str::to_owned) else {
            return;
        };
        let here = bolts.get(&id).map(values_of);
        let Some(b) = carried.iter().find(|b| word(*b, "id") == Some(&id)) else {
            if here.is_none() {
                unknown.insert(id);
            }
            return;
        };
        if here.as_deref() == word(b, "values") {
            return;
        }
        x.remove("bolt");
        for k in ["diameter", "hole", "grade"] {
            if x.get(k).is_none()
                && let Some(v) = b.get(k)
            {
                x.insert(k, v.clone());
            }
        }
        written.insert(id);
    });
    for id in written {
        out.notes.push(format!(
            "bolt {id} is not in the bolt library here, or not the same: written at its \
             connections by diameter, hole and grade; its strengths and head sizes there do not \
             come along (the check takes the strength of the member's own bolts here)"
        ));
    }
    for id in unknown {
        out.notes
            .push(format!("bolt {id} is in no bolt library here"));
    }
    Ok(out)
}

/// `table` under its name here, with where it was copied from.
fn noted(table: &mut Table, id: &str, clip: &Clip) {
    table.set_position(None);
    table.insert("id", toml_edit::value(id));
    let note = format!("Copied from structure {}", clip.source);
    let was = word(table, "description").unwrap_or("").trim().to_owned();
    if !was.ends_with(&note) {
        let d = if was.is_empty() {
            note
        } else {
            format!("{}. {note}", was.trim_end_matches('.'))
        };
        table.insert("description", toml_edit::value(d));
    }
}

impl Brought {
    /// What of it structure `t` names: the sections of its members (not with
    /// `plates_only`), the materials of those and of its plates.
    fn needed(&self, t: &StructureType, plates_only: bool) -> Vec<&Along> {
        let sections: BTreeSet<&str> = t
            .members
            .iter()
            .filter(|_| !plates_only)
            .filter_map(|m| m.section.as_deref())
            .collect();
        let mut steels: BTreeSet<&str> = t
            .plates
            .iter()
            .filter_map(|p| p.material.as_deref())
            .collect();
        let mut sections = sections;
        if let Some(p) = t.pole.as_ref().and_then(ohl_structures::PoleRef::inline) {
            sections.extend(p.section.as_deref());
            steels.extend(p.material.as_deref());
        }
        steels.extend(
            self.along
                .iter()
                .filter(|a| a.key == "section" && sections.contains(a.now.as_str()))
                .filter_map(|a| word(&a.table, "material")),
        );
        self.along
            .iter()
            .filter(|a| {
                let names = if a.key == "section" {
                    &sections
                } else {
                    &steels
                };
                names.contains(a.now.as_str())
            })
            .collect()
    }

    /// The text of [`COPIED_FILE`] (`now`: as it is, none: not there yet)
    /// with what structure file `after` needs of what comes along. None:
    /// nothing to write.
    pub fn library_text(&self, now: Option<&str>, after: &str) -> Result<Option<String>, String> {
        let after = StructureType::parse(std::path::Path::new("structure.ohls"), after)
            .map_err(|e| e.to_string())?;
        let needed = self.needed(&after, false);
        if needed.is_empty() {
            return Ok(None);
        }
        let mut doc: DocumentMut = match now {
            Some(t) => t.parse(),
            None => ohl_structure_edit::section_library::new_library_text("Copied cross-sections")
                .parse(),
        }
        .map_err(|e| format!("{COPIED_FILE}: not TOML: {e}"))?;
        for a in needed {
            if doc.get(a.key).is_none() {
                doc.insert(a.key, Item::ArrayOfTables(Default::default()));
            }
            doc.get_mut(a.key)
                .and_then(Item::as_array_of_tables_mut)
                .ok_or_else(|| format!("{COPIED_FILE}: [{}] is not a list of tables", a.key))?
                .push(a.table.clone());
            // (A grade is a key of version 3.)
            if a.key == "material" && a.table.contains_key("grade") {
                let v = doc.get("version").and_then(Item::as_integer).unwrap_or(1);
                let least = i64::from(ohl_sections::GRADE_VERSION);
                doc["version"] = toml_edit::value(v.max(least));
            }
        }
        let text = doc.to_string();
        SectionLibrary::parse(&text).map_err(|e| format!("{COPIED_FILE}: {e}"))?;
        Ok(Some(text))
    }

    /// In words, what structure `t` needs of what comes along (with
    /// `plates_only`: for its plates).
    pub fn words(&self, t: &StructureType, plates_only: bool) -> Vec<String> {
        self.needed(t, plates_only)
            .into_iter()
            .map(|a| {
                let what = if a.key == "section" {
                    "Cross-section"
                } else {
                    "Material"
                };
                if a.was == a.now {
                    format!(
                        "{what} {} is not in the library here: it comes along",
                        a.was
                    )
                } else {
                    format!(
                        "{what} {} has other values here, which stay: the copy's comes along as {}",
                        a.was, a.now
                    )
                }
            })
            .collect()
    }
}
