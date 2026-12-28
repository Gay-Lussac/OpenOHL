// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The libraries a foundation names entries of ([`parts`]), found beside its
//! file: foundation parts (`FoundationParts`), the bolts of the structures
//! (`Bolts`) and the materials of the cross-section library (`Sections`), in
//! the foundation's own folder and in the one above it — so beside a file in
//! `Foundations` those of the project. Only files of what a foundation names
//! are read.

use std::path::{Path, PathBuf};

use ohl_core::files::{dir_of, files_with_extension, has_extension};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::parts::{
    self, Entry, List, PARTS_FILE_EXTENSION, PARTS_FOLDER, Parts, read_file,
};
use ohl_sections::{SECTION_FILE_EXTENSION, SectionLibrary};
use ohl_structure_link::plugin_check;
use ohl_structures::bolts::{BOLT_FILE_EXTENSION, BOLTS_FOLDER, BoltLibrary};

/// The folder of the cross-section library beside structures.
const SECTIONS_FOLDER: &str = "Sections";

type Kind = (&'static str, &'static str, fn(List) -> bool);

/// The kinds of files with entries: their folder, their extension, and
/// whether they hold a list.
const KINDS: [Kind; 3] = [
    (PARTS_FOLDER, PARTS_FILE_EXTENSION, |l| {
        List::OWN.contains(&l)
    }),
    (BOLTS_FOLDER, BOLT_FILE_EXTENSION, |l| l == List::Bolt),
    (SECTIONS_FOLDER, SECTION_FILE_EXTENSION, |l| {
        l == List::Material
    }),
];

/// The folders the libraries of the foundation in `file` stand in: its own and
/// the one above.
pub fn folders_of(file: &Path) -> Vec<PathBuf> {
    folders_from(&dir_of(file))
}

/// The same from its folder.
pub fn folders_from(dir: &Path) -> Vec<PathBuf> {
    let own = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let above = own.parent().map(Path::to_path_buf);
    [Some(own), above].into_iter().flatten().collect()
}

/// The files in `folders` that hold entries of a kind the foundation `text`
/// names. (The cross-section library of a project stands beside the folder of
/// its structures, `sections`: one folder further up.)
pub fn files(folders: &[PathBuf], text: &str) -> Vec<PathBuf> {
    files_of(folders, &parts::named(text))
}

/// The files in `folders` that hold entries of `lists`.
pub fn files_of(folders: &[PathBuf], lists: &[List]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut looked = Vec::new();
    for (folder, extension, holds) in KINDS {
        if !lists.iter().any(|l| holds(*l)) {
            continue;
        }
        let mut at: Vec<PathBuf> = folders.iter().map(|f| f.join(folder)).collect();
        if folder == SECTIONS_FOLDER {
            let up = folders.last().and_then(|f| f.parent());
            let small = folders.iter().map(PathBuf::as_path).chain(up);
            at.extend(small.map(|f| f.join("sections")));
        }
        for dir in at {
            // (The same folder where capitals do not count.)
            let Ok(dir) = dir.canonicalize() else {
                continue;
            };
            if !looked.contains(&dir) {
                out.extend(files_with_extension(&dir, extension));
                looked.push(dir);
            }
        }
    }
    out
}

/// The entries of the library file `name` that holds `text`.
fn entries_of(name: &str, text: &str) -> Result<Vec<Entry>, String> {
    let is = |extension: &str| has_extension(Path::new(name), extension);
    if is(BOLT_FILE_EXTENSION) {
        BoltLibrary::parse(text).map(|l| bolts(&l))
    } else if is(SECTION_FILE_EXTENSION) {
        SectionLibrary::parse(text).map(|l| materials(&l))
    } else {
        read_file(text)
    }
}

/// The entries of the library files `all`, each its name and its text or why
/// it is not to be read. One that does not read gives nothing and is named
/// where a name is looked for in vain.
pub fn read_texts(all: impl IntoIterator<Item = (String, Result<String, String>)>) -> Parts {
    let mut out = Parts::default();
    for (name, text) in all {
        match text.and_then(|t| entries_of(&name, &t)) {
            Ok(entries) => entries.into_iter().for_each(|e| out.put(&name, e)),
            Err(e) => out.put_unread(&name, e),
        }
    }
    out
}

/// The same of files.
pub fn read_files(all: &[PathBuf]) -> Parts {
    read_texts(all.iter().map(|f| {
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        let text = std::fs::read_to_string(f).map_err(|e| e.to_string());
        (name.into_owned(), text)
    }))
}

/// The entries at hand for the foundation `text` whose libraries stand in
/// `folders`.
pub fn beside(folders: &[PathBuf], text: &str) -> Parts {
    read_files(&files(folders, text))
}

/// The library files named one by one, or all of a folder.
pub fn files_named(all: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in all {
        if p.is_dir() {
            for (_, extension, _) in KINDS {
                out.extend(files_with_extension(p, extension));
            }
        } else {
            out.push(p.clone());
        }
    }
    out
}

/// The foundation in `file`, with the entries it names.
pub fn read(file: &Path) -> Result<FoundationType, String> {
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    FoundationType::parse_with(&text, &beside(&folders_of(file), &text))
}

/// `si` in a unit so many times smaller, as a file would have it.
fn typed(si: f64, times: f64, unit: &str) -> toml::Value {
    format!("{} {unit}", (si * times * 1e6).round() / 1e6).into()
}

fn stress(pa: f64) -> toml::Value {
    typed(pa, 1e-6, "MPa")
}

fn entry(list: List, id: &str, name: &str, values: Vec<(&str, Option<toml::Value>)>) -> Entry {
    Entry {
        list,
        id: id.to_owned(),
        name: name.to_owned(),
        origin: None,
        source: String::new(),
        note: String::new(),
        values: (values.into_iter())
            .filter_map(|(k, v)| Some((k.to_owned(), v?)))
            .collect(),
    }
}

/// The bolts of a bolt library.
pub fn bolts(l: &BoltLibrary) -> Vec<Entry> {
    (l.bolts.iter())
        .map(|b| {
            let values = vec![
                ("diameter", Some(typed(b.diameter.si(), 1e3, "mm"))),
                ("grade", b.grade.clone().map(toml::Value::from)),
                ("yield_strength", b.yield_strength.map(|v| stress(v.si()))),
                ("tensile_strength", b.ultimate.map(|v| stress(v.si()))),
            ];
            entry(List::Bolt, &b.id, b.name.as_deref().unwrap_or(""), values)
        })
        .collect()
}

/// The materials of a cross-section library.
pub fn materials(l: &SectionLibrary) -> Vec<Entry> {
    (l.materials.iter())
        .map(|m| {
            let values = vec![("yield_strength", m.yield_strength.map(stress))];
            entry(List::Material, &m.id, &m.name, values)
        })
        .collect()
}

/// An entry somebody offers to be taken into a library.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// Whose it is, in words ("plugin example 1.0.0").
    pub from: String,
    /// The file it is in.
    pub file: PathBuf,
    /// The entry.
    pub entry: Entry,
}

impl Offer {
    /// Those of the library file `file` of `from`.
    pub fn of_file(from: &str, file: &Path) -> Result<Vec<Self>, String> {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string());
        let all = text.and_then(|t| read_file(&t));
        let all = all.map_err(|e| format!("{}: {e}", file.display()))?;
        Ok((all.into_iter())
            .map(|entry| Self {
                from: from.to_owned(),
                file: file.to_path_buf(),
                entry,
            })
            .collect())
    }

    /// The entry as it is taken: with whom it was taken from in its note.
    pub fn taken(&self) -> Entry {
        let mut e = self.entry.clone();
        let from = format!("Taken from the {}", self.from);
        e.note = match e.note.is_empty() {
            true => from,
            false => format!("{}. {from}", e.note.trim_end_matches('.')),
        };
        e
    }
}

/// The entries the plugins found for a foundation in `folders` offer: those of
/// the library files in their folders (each plugin once, the first found; those
/// that come with OpenOHL in its own folder only), and what of them does not
/// read.
pub fn of_plugins(folders: &[&Path]) -> (Vec<Offer>, Vec<String>) {
    let (mut out, mut problems, mut seen) = (Vec::new(), Vec::new(), Vec::new());
    let mut roots: Vec<(PathBuf, bool)> = (plugin_check::bundled_root().into_iter())
        .map(|r| (r, true))
        .collect();
    roots.extend(crate::check::roots(folders).into_iter().map(|r| (r, false)));
    let found = (roots.iter()).flat_map(|(r, own)| {
        let all = ohl_plugins::discover(r).into_iter();
        all.map(move |f| (f, *own))
    });
    for (f, own) in found {
        let Ok(m) = &f.manifest else { continue };
        if own != plugin_check::is_bundled(&m.plugin.name) || seen.contains(&m.plugin.name) {
            continue;
        }
        seen.push(m.plugin.name.clone());
        let from = format!("plugin {} {}", m.plugin.name, m.plugin.version);
        for file in files_with_extension(&f.dir, PARTS_FILE_EXTENSION) {
            match Offer::of_file(&from, &file) {
                Ok(all) => out.extend(all),
                Err(e) => problems.push(e),
            }
        }
    }
    (out, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLATE: &str = "version = 3\nid = \"f\"\n[footing]\nlength = \"2 m\"\nwidth = \"2 \
         m\"\npad_height = \"0.5 m\"\nchimney_width = \"0.6 m\"\ndepth = \"2 \
         m\"\n[footing.stub]\nlength = \"1 m\"\n[footing.stub.end_plate]\nmaterial = \
         \"S\"\n[[footing.stub.cleat]]\nbolt = \"M20\"\n";

    /// The classes the Swiss plugin offers, against tables 3 and 5 of SIA
    /// 262:2013 (read in the standard).
    #[test]
    fn the_swiss_plugin_offers_the_classes_of_its_standard() {
        let (all, problems) = of_plugins(&[]);
        assert!(problems.is_empty(), "{problems:?}");
        let of = |list: List| {
            let own = all
                .iter()
                .filter(move |o| o.from.starts_with("plugin sia263 ") && o.entry.list == list);
            own.map(|o| (o.entry.name.as_str(), &o.entry.values))
        };
        let value = |v: &toml::Table, key: &str| v[key].as_str().unwrap().to_owned();
        let concrete: Vec<(&str, String)> = of(List::Concrete)
            .map(|(n, v)| (n, value(v, "strength")))
            .collect();
        let wanted = [
            ("C12/15", 12),
            ("C16/20", 16),
            ("C20/25", 20),
            ("C25/30", 25),
            ("C30/37", 30),
            ("C35/45", 35),
            ("C40/50", 40),
            ("C45/55", 45),
            ("C50/60", 50),
        ];
        assert_eq!(concrete, wanted.map(|(n, f)| (n, format!("{f} MPa"))));
        assert!(of(List::Concrete).all(|(_, v)| !v.contains_key("elasticity")));
        let steel: Vec<(&str, String)> = of(List::Reinforcement)
            .map(|(n, v)| (n, value(v, "yield_strength")))
            .collect();
        let wanted = [
            ("B500A", 500),
            ("B500B", 500),
            ("B500C", 500),
            ("B700B", 700),
        ];
        assert_eq!(steel, wanted.map(|(n, f)| (n, format!("{f} MPa"))));
        // Taken: it says from where.
        let one = all.iter().find(|o| o.entry.id == "sia262-c30-37").unwrap();
        assert!(one.taken().note.contains("plugin sia263 "));
        assert!(one.entry.source.contains("SIA 262:2013"));
    }

    /// In a project's folders: the bolts beside the structures, the
    /// cross-sections beside their folder.
    #[test]
    fn bolts_and_steel_are_found_in_a_projects_folders() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-parts-found-{}", std::process::id())),
        );
        let put = |at: &str, text: &str| {
            let at = dir.join(at);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        };
        put("structures/Foundations/f.ohlfo", PLATE);
        let file = dir.join("structures/Foundations/f.ohlfo");
        assert!(read(&file).unwrap_err().contains("\"M20\""));
        put(
            "structures/Bolts/a.ohlb",
            "[[bolt]]\nid = \"M20\"\ndiameter = \"20 mm\"\ngrade = \"x\"\nultimate = \"800 \
             MPa\"\nyield = \"640 MPa\"\n",
        );
        put(
            "sections/s.ohlsec",
            "[[material]]\nid = \"S\"\nname = \"Steel\"\nelasticity = \"210 GPa\"\ndensity = \
             \"7850 kg/m3\"\nyield = \"355 MPa\"\n",
        );
        let f = read(&file).unwrap();
        let stub = f.footing.as_ref().unwrap().stub.as_ref().unwrap();
        assert_eq!(stub.cleats[0].bolt_diameter.unwrap().si(), 0.02);
        assert_eq!(stub.cleats[0].bolt_tensile_strength.unwrap().si(), 800e6);
        let plate = stub.end_plate.as_ref().unwrap();
        assert_eq!(plate.yield_strength.unwrap().si(), 355e6);
        assert_eq!(f.taken.len(), 2);
        // The same bolt in the foundation's own folder: which one is meant?
        put(
            "structures/Foundations/Bolts/b.ohlb",
            "[[bolt]]\nid = \"M20\"\ndiameter = \"20 mm\"\n",
        );
        assert!(read(&file).unwrap_err().contains("2 files"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
