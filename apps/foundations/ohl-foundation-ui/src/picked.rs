// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation or a ground picked: its text ([`Doc`]), what it reads as, and
//! what is missing or cannot be, each at its key.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ohl_foundation_link::{FootMovements, library};
use ohl_foundation_model::corner::Corners;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::parts::{self, Filled, Library, List, Parts, Taken};
use ohl_foundation_model::problem::Problem;
use toml_edit::DocumentMut;

use crate::corner;
use crate::doc::Doc;
use crate::edit::Editing;
use crate::files::{FOUNDATIONS, GROUNDS, MOVEMENTS, name, written};
use crate::forms::{self, Either, Field, Kind, Part, UNSHOWN};
use crate::inside_forms;

/// What the files of the panel hold.
pub(crate) trait Kept: Clone + serde::de::DeserializeOwned {
    /// The extension of its files.
    const EXTENSION: &'static str;
    /// Its keys.
    const FORM: &'static [Part];
    /// What it is, in words.
    const WHAT: &'static str;

    /// `parts`: the entries at hand for the names in it.
    fn parse_text(text: &str, parts: &Parts) -> Result<Self, String>;
    fn found(&self) -> Vec<Problem>;
    /// The library files with entries it can name, in `folders`.
    fn library(_folders: &[PathBuf]) -> Vec<PathBuf> {
        Vec::new()
    }
    /// Whether it can be drawn without the values at `missing`.
    fn drawn_without(_missing: &[(String, String)]) -> bool {
        false
    }
    /// What is needed besides, by what else `values` say: the ways to it.
    fn needed_besides(_values: &toml::Table) -> Vec<String> {
        Vec::new()
    }
    /// Lays the values of the entries named in `values` into them.
    fn fill(_values: &mut toml::Table, _parts: &Parts) -> Filled {
        Filled::default()
    }
    /// Whether `values` are of a foundation its beams alone bear: what stands
    /// under a leg is called a corner then, and goes with the beam.
    fn by_beams(_values: &toml::Table) -> bool {
        false
    }
    /// One change of its text, with what else in it follows from that.
    fn change(
        d: &mut DocumentMut,
        change: impl FnOnce(&mut DocumentMut) -> Result<(), String>,
    ) -> Result<(), String> {
        change(d)
    }
}

impl Kept for FoundationType {
    const EXTENSION: &'static str = FOUNDATIONS;
    const FORM: &'static [Part] = forms::FOUNDATION;
    const WHAT: &'static str = "foundation";

    fn parse_text(text: &str, parts: &Parts) -> Result<Self, String> {
        Self::parse_with(text, parts)
    }

    fn found(&self) -> Vec<Problem> {
        self.problems()
    }

    fn library(folders: &[PathBuf]) -> Vec<PathBuf> {
        library::files_of(folders, &LISTS)
    }

    /// Its measures are what a drawing needs: not its id, nor what its
    /// concrete weighs.
    fn drawn_without(missing: &[(String, String)]) -> bool {
        const SIZES: [&str; 10] = [
            "length",
            "width",
            "diameter",
            "chimney_width",
            "chimney_diameter",
            "pad_height",
            "depth",
            "height",
            "underside",
            "at",
        ];
        const SHAPES: [&str; 5] = ["embedded", "block", "footing", "slab", "frame"];
        !missing.iter().any(|(way, _)| {
            let mut steps = way.split('.');
            let shape = steps.next().is_some_and(|s| SHAPES.contains(&s));
            shape && steps.next_back().is_some_and(|k| SIZES.contains(&k))
        })
    }

    fn fill(values: &mut toml::Table, parts: &Parts) -> Filled {
        parts::fill(values, parts)
    }

    fn by_beams(values: &toml::Table) -> bool {
        corner::by_beams(values)
    }

    /// (Its version is that of what it holds; a corner goes with its beam.)
    fn change(
        d: &mut DocumentMut,
        change: impl FnOnce(&mut DocumentMut) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = inside_forms::version_of(d);
        let values = d.to_string().parse::<toml::Table>().unwrap_or_default();
        change(d)?;
        corner::follow(d, &values)?;
        inside_forms::keep_version(d, before);
        Ok(())
    }
}

/// All a foundation can name an entry of, to choose from.
pub(crate) const LISTS: [List; 6] = [
    List::Concrete,
    List::Reinforcement,
    List::Micropile,
    List::AnchorBolt,
    List::Bolt,
    List::Material,
];

impl Kept for Library {
    const EXTENSION: &'static str = parts::PARTS_FILE_EXTENSION;
    const FORM: &'static [Part] = crate::parts_forms::LIBRARY;
    const WHAT: &'static str = "library";

    fn parse_text(text: &str, _: &Parts) -> Result<Self, String> {
        parts::read_file(text)?;
        toml::from_str(text).map_err(|e| e.to_string())
    }

    fn found(&self) -> Vec<Problem> {
        self.problems()
    }
}

impl Kept for GroundProfile {
    const EXTENSION: &'static str = GROUNDS;
    const FORM: &'static [Part] = forms::GROUND;
    const WHAT: &'static str = "ground";

    fn parse_text(text: &str, _: &Parts) -> Result<Self, String> {
        Self::parse(text)
    }

    fn found(&self) -> Vec<Problem> {
        self.problems()
    }

    /// Without boreholes, how deep each layer but the last goes.
    fn needed_besides(values: &toml::Table) -> Vec<String> {
        if values.contains_key("borehole") {
            return Vec::new();
        }
        let layers = values.get("layer").and_then(toml::Value::as_array);
        let layers = layers.map_or(&[][..], Vec::as_slice);
        let above = layers.split_last().map_or(&[][..], |(_, above)| above);
        (above.iter().enumerate())
            .filter(|(_, l)| l.get("to").is_none())
            .map(|(k, _)| format!("layer.{k}.to"))
            .collect()
    }
}

impl Kept for FootMovements {
    const EXTENSION: &'static str = MOVEMENTS;
    const FORM: &'static [Part] = forms::MEASURED;
    const WHAT: &'static str = "measured movements";

    fn parse_text(text: &str, _: &Parts) -> Result<Self, String> {
        Self::parse(text)
    }

    fn found(&self) -> Vec<Problem> {
        self.problems()
    }
}

/// What a text says, key by key.
#[derive(Debug, Default)]
pub(crate) struct Looked {
    /// Needed and not there: the way to it and its name.
    pub missing: Vec<(String, String)>,
    /// What cannot be so.
    pub problems: Vec<Problem>,
    /// Keys the program does not know.
    pub unknown: Vec<String>,
    /// What it takes from the entries it names.
    pub taken: Vec<Taken>,
    /// Its values with those of the entries laid in.
    pub filled: toml::Table,
}

/// One picked, or a new one.
pub(crate) struct Picked<T> {
    pub doc: Doc,
    /// The structure's folder, where one in no file looks for its libraries.
    near: Option<PathBuf>,
    /// The file it is a copy of: until it is saved, the entries it names are
    /// those of the libraries there.
    copy_of: Option<PathBuf>,
    /// The library files looked in, as they were then.
    libraries: Vec<(PathBuf, Option<SystemTime>)>,
    /// Their entries.
    pub parts: Parts,
    /// What of them it names, as a number.
    named: u64,
    /// Of its text.
    pub stamp: u64,
    pub read: Result<T, String>,
    /// The last that read, with its text's values, while its text does not.
    last: Option<(T, toml::Table)>,
    /// One to be drawn that lacks what a drawing does not need (its id, what
    /// its concrete weighs): stand-ins are in it, nothing may be calculated
    /// of it.
    to_draw: Option<T>,
    /// What is drawn is what its text says now, not what it said before.
    pub drawn_now: bool,
    /// Its fields are those of a foundation its beams alone bear. It stays as
    /// it is while one is typed in.
    pub by_beams: bool,
    /// Its text's values (none: it is no TOML).
    pub values: Option<toml::Table>,
    pub looked: Looked,
    /// What its fields keep beside the text.
    pub editing: Editing,
    /// Said of the last change that could not be made.
    pub said: Option<String>,
    /// What it comes to under the structure open, at its keys: no reason not
    /// to read it.
    pub found: Vec<Problem>,
}

impl<T: Kept> Picked<T> {
    pub fn open(path: PathBuf) -> Self {
        Self::of(Doc::read(path))
    }

    /// A new one with `text`, in no file.
    pub fn new(text: String) -> Self {
        Self::of(Doc::new(text))
    }

    /// A copy of what is in the file `of`, with `text`, in no file.
    pub fn copy(text: String, of: PathBuf) -> Self {
        let mut p = Self::new(text);
        p.copy_of = Some(of);
        p.follow();
        p
    }

    /// Another one with the same text, for what is only tried: in no file,
    /// with the same entries at hand.
    pub fn beside(&self) -> Self {
        let mut p = Self::new(self.doc.plain().to_owned());
        p.near.clone_from(&self.near);
        p.copy_of = (self.doc.path().map(Path::to_path_buf)).or_else(|| self.copy_of.clone());
        p.libraries.clone_from(&self.libraries);
        p.parts.clone_from(&self.parts);
        p.follow();
        p
    }

    fn of(doc: Doc) -> Self {
        let mut p = Self {
            doc,
            near: None,
            copy_of: None,
            libraries: Vec::new(),
            parts: Parts::default(),
            named: 0,
            stamp: 0,
            read: Err(String::new()),
            last: None,
            to_draw: None,
            drawn_now: false,
            by_beams: false,
            values: None,
            looked: Looked::default(),
            editing: Editing::default(),
            said: None,
            found: Vec::new(),
        };
        p.follow();
        p
    }

    /// Everything read from its text anew: after every change of it.
    pub fn follow(&mut self) {
        let mut h = DefaultHasher::new();
        (self.doc.text(), &self.doc.unread).hash(&mut h);
        self.stamp = h.finish();
        let read = match &self.doc.unread {
            Some(e) => Err(e.clone()),
            None => {
                // (Not with every letter typed: once per change of theirs.)
                let now = self.libraries_now();
                if now != self.libraries {
                    let files: Vec<PathBuf> = now.iter().map(|l| l.0.clone()).collect();
                    self.parts = library::read_files(&files);
                    self.libraries = now;
                }
                let mut h = DefaultHasher::new();
                parts::state(self.doc.plain(), &self.parts).hash(&mut h);
                self.named = h.finish();
                T::parse_text(self.doc.plain(), &self.parts)
            }
        };
        self.read = read.map_err(|e| match self.doc.path() {
            Some(p) => format!("{}: {e}", p.display()),
            None => e,
        });
        self.values = self.doc.plain().parse().ok();
        self.shape_again();
        if let (Ok(t), Some(v)) = (&self.read, &self.values) {
            self.last = Some((t.clone(), v.clone()));
        }
        let (looked, filled) =
            (self.values.as_ref()).map_or_else(Default::default, |v| look::<T>(v, &self.parts));
        self.looked = looked;
        self.drawn_now = self.read.is_ok();
        if self.read.is_ok() {
            self.to_draw = None;
        } else if !self.looked.missing.is_empty()
            && self.looked.problems.is_empty()
            && self.looked.unknown.is_empty()
            && T::drawn_without(&self.looked.missing)
        {
            self.to_draw = filled;
            self.drawn_now = self.to_draw.is_some();
        }
    }

    /// Whose fields it has, unless one is being typed in.
    pub fn shape_again(&mut self) {
        if !self.editing.is_typing() {
            self.by_beams = self.values.as_ref().is_some_and(T::by_beams);
        }
    }

    /// How its words are shown.
    pub fn corners(&self) -> Corners {
        Corners::when(self.by_beams).keeping(&self.values)
    }

    /// Its libraries read anew with the next look, whenever they were written.
    pub fn read_libraries_again(&mut self) {
        self.libraries.clear();
        self.parts = Parts::default();
    }

    /// The library files it can name entries of, and when each was written.
    fn libraries_now(&self) -> Vec<(PathBuf, Option<SystemTime>)> {
        let folders = match (self.doc.path().or(self.copy_of.as_deref()), &self.near) {
            (Some(f), _) => library::folders_of(f),
            (None, Some(d)) => library::folders_from(d),
            (None, None) => return Vec::new(),
        };
        (T::library(&folders).into_iter())
            .map(|f| {
                let at = written(&f);
                (f, at)
            })
            .collect()
    }

    /// Reads its file again when it was written since, or a library it names
    /// entries of; `near`: the structure's folder.
    pub fn look(&mut self, near: Option<&Path>) {
        if self.near.as_deref() != near {
            self.near = near.map(Path::to_path_buf);
        }
        // (Both: what is on the disk is seen in any case.)
        let read = self.doc.look();
        if read || self.libraries_now() != self.libraries {
            self.follow();
        }
    }

    /// What it reads as, as a number: its text and the entries it names.
    pub fn state(&self) -> u64 {
        let mut h = DefaultHasher::new();
        (self.stamp, self.named).hash(&mut h);
        h.finish()
    }

    /// Whether closing it would lose something.
    pub fn unsaved(&self) -> bool {
        self.doc.unsaved() || !self.editing.unread.is_empty()
    }

    /// What it reads as, or did last.
    pub fn shown(&self) -> Option<&T> {
        self.last.as_ref().map(|(t, _)| t)
    }

    /// What is drawn of it: what it reads as or did last, or the measures of
    /// one that is not whole yet.
    pub fn drawn(&self) -> Option<&T> {
        self.to_draw.as_ref().or_else(|| self.shown())
    }

    /// Whether what is drawn is one that is not whole yet.
    pub fn drawn_early(&self) -> bool {
        self.to_draw.is_some()
    }

    /// What it says as a number, with what was typed and does not read.
    pub fn says(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.state().hash(&mut h);
        for (way, u) in &self.editing.unread {
            (way, &u.text).hash(&mut h);
        }
        h.finish()
    }

    /// The values of [`Self::shown`] as its text has them.
    pub fn shown_values(&self) -> Option<&toml::Table> {
        self.last.as_ref().map(|(_, v)| v)
    }

    /// Its name in a list.
    pub fn name(&self) -> String {
        if let Some(p) = self.doc.path() {
            return name(p);
        }
        let id = (self.values.as_ref())
            .and_then(|v| v.get("id")?.as_str())
            .filter(|id| !id.trim().is_empty());
        id.map_or_else(|| format!("new {}", T::WHAT), str::to_owned)
    }

    /// The value at `way`.
    pub fn value(&self, way: &str) -> Option<&toml::Value> {
        at(self.values.as_ref()?, way)
    }
}

/// The value the way `way` leads to.
pub(crate) fn at<'a>(table: &'a toml::Table, way: &str) -> Option<&'a toml::Value> {
    let mut steps = way.split('.');
    let mut v = table.get(steps.next()?)?;
    for s in steps {
        v = match v {
            toml::Value::Array(a) => a.get(s.parse::<usize>().ok()?)?,
            toml::Value::Table(t) => t.get(s)?,
            _ => return None,
        };
    }
    Some(v)
}

/// Puts `value` where the way `way` leads to, its tables being there.
pub(crate) fn put(table: &mut toml::Table, way: &str, value: toml::Value) {
    let Some((key, rest)) = way.split_once('.') else {
        table.insert(way.to_owned(), value);
        return;
    };
    match table.get_mut(key) {
        Some(toml::Value::Table(t)) => put(t, rest, value),
        Some(toml::Value::Array(rows)) => {
            if let Some((k, rest)) = rest.split_once('.')
                && let Some(toml::Value::Table(t)) =
                    k.parse::<usize>().ok().and_then(|k| rows.get_mut(k))
            {
                put(t, rest, value);
            }
        }
        _ => {}
    }
}

/// `key` below `way`.
pub(crate) fn below(way: &str, key: impl std::fmt::Display) -> String {
    if way.is_empty() {
        key.to_string()
    } else {
        format!("{way}.{key}")
    }
}

/// A value without its origin.
pub(crate) fn bare(v: &toml::Value) -> Option<&toml::Value> {
    match v {
        toml::Value::Table(t) => t.get("value"),
        v => Some(v),
    }
}

/// The option of `e` whose keys `table` has, the first of them.
pub(crate) fn option_of(e: &Either, table: &toml::Table) -> Option<usize> {
    let has = |o: &&[Field]| o.iter().any(|f| table.contains_key(f.key));
    e.options.iter().position(|(_, fields)| has(fields))
}

/// Goes through a text's values: a copy without what is unknown and with a
/// stand-in for what is missing is looked at by the model, and what it says of
/// the stand-ins is left out.
struct Walk {
    out: Looked,
    /// The ways to the stand-ins.
    filled: BTreeSet<String>,
}

impl Walk {
    fn field(&mut self, f: &Field, table: &mut toml::Table, way: &str) {
        let here = below(way, f.key);
        let value = table.get(f.key).and_then(bare);
        let empty = value.is_none_or(|v| v.as_str().is_some_and(|s| s.trim().is_empty()));
        if empty && f.without.is_none() {
            self.out.missing.push((here.clone(), f.label.to_owned()));
        } else {
            let bad = value.and_then(|v| {
                let text = forms::shown(f.kind, v);
                let known = match f.kind {
                    Kind::Choice(all) => all.iter().any(|c| c.0 == text),
                    _ => true,
                };
                if known {
                    forms::read(f.kind, &text, "").err()
                } else {
                    Some(format!("\"{text}\" is not one of the choices"))
                }
            });
            let Some(text) = bad else {
                return;
            };
            self.out.problems.push(Problem {
                at: here.clone(),
                with: Vec::new(),
                of: String::new(),
                text,
            });
        }
        table.insert(f.key.to_owned(), forms::stand_in(f.kind));
        self.filled.insert(here);
    }

    fn table(&mut self, parts: &[Part], table: &mut toml::Table, way: &str) {
        let mut known: Vec<&str> = Vec::new();
        for p in parts {
            match p {
                Part::One(f) => {
                    known.push(f.key);
                    if !UNSHOWN.contains(&f.key) {
                        self.field(f, table, way);
                    }
                }
                Part::Either(e) => {
                    known.extend(e.options.iter().flat_map(|o| o.1.iter().map(|f| f.key)));
                    let one = option_of(e, table).unwrap_or(0);
                    for (k, (_, fields)) in e.options.iter().enumerate() {
                        for f in *fields {
                            if k == one || table.contains_key(f.key) {
                                self.field(f, table, way);
                            }
                        }
                    }
                }
                Part::Sub(s) => {
                    known.push(s.key);
                    if let Some(toml::Value::Table(t)) = table.get_mut(s.key) {
                        self.table(s.parts, t, &below(way, s.key));
                    }
                }
                Part::Same(_) => {}
                Part::Rows(r) => {
                    known.push(r.key);
                    if let Some(toml::Value::Array(rows)) = table.get_mut(r.key) {
                        for (k, row) in rows.iter_mut().enumerate() {
                            if let toml::Value::Table(t) = row {
                                self.table(r.parts, t, &below(way, format!("{}.{k}", r.key)));
                            }
                        }
                    }
                }
            }
        }
        let unknown: Vec<String> = (table.keys())
            .filter(|k| !known.contains(&k.as_str()))
            .cloned()
            .collect();
        for k in unknown {
            table.remove(&k);
            self.out.unknown.push(below(way, k));
        }
    }
}

/// What `values` say, and what they read as with stand-ins for what is
/// missing.
pub(crate) fn look<T: Kept>(values: &toml::Table, parts: &Parts) -> (Looked, Option<T>) {
    let mut copy = values.clone();
    let of_entries = T::fill(&mut copy, parts);
    let mut walk = Walk {
        out: Looked {
            taken: of_entries.taken,
            filled: copy.clone(),
            ..Looked::default()
        },
        filled: BTreeSet::new(),
    };
    walk.table(T::FORM, &mut copy, "");
    for way in T::needed_besides(values) {
        let label = forms::field(T::FORM, &way).map_or(way.as_str(), |f| f.label);
        walk.out.missing.push((way.clone(), label.to_owned()));
        walk.filled.insert(way);
    }
    let Walk { mut out, filled } = walk;
    out.problems.extend(of_entries.problems);
    let read = toml::Value::Table(copy).try_into::<T>().ok();
    if let Some(t) = &read {
        let of_a_stand_in =
            |p: &Problem| filled.contains(&p.at) || p.with.iter().any(|w| filled.contains(w));
        out.problems
            .extend(t.found().into_iter().filter(|p| !of_a_stand_in(p)));
    }
    if T::by_beams(values) {
        corner::in_words(&mut out, values);
    }
    (out, read)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ways(l: &[(String, String)]) -> Vec<&str> {
        l.iter().map(|m| m.0.as_str()).collect()
    }

    fn of<T: Kept>(text: &str) -> Looked {
        Picked::<T>::new(text.to_owned()).looked
    }

    #[test]
    fn what_is_missing_does_not_hide_what_cannot_be() {
        let l = of::<FoundationType>(
            "[footing]\npad_height = \"0 m\"\nchimney_width = \"9 m\"\ndepth = \"1 m\"\n\
             contact = \"glued\"\ncolour = 3\n",
        );
        assert_eq!(ways(&l.missing), ["id", "footing.length", "footing.width"]);
        let at: Vec<(&str, &str)> = (l.problems.iter())
            .map(|p| (p.at.as_str(), p.text.as_str()))
            .collect();
        // (Whether the chimney is wider than a pad not given is not known.)
        assert_eq!(
            at,
            [
                ("footing.contact", "\"glued\" is not one of the choices"),
                ("footing.pad_height", "pad_height is not above 0"),
            ]
        );
        assert_eq!(l.unknown, ["footing.colour"]);
    }

    /// A new one is seen as soon as its measures are there, and not before.
    #[test]
    fn the_measures_are_enough_to_draw_it() {
        let pad = "[footing]\npad_height = \"0.5 m\"\nchimney_width = \"0.6 m\"\nlength = 2\n\
                   width = 2\n[footing.fill]\n[concrete]\n";
        let p = Picked::<FoundationType>::new(pad.to_owned());
        assert!(p.drawn().is_none(), "not without its depth");
        let deep = pad.replace("width = 2", "width = 2\ndepth = 2");
        let p = Picked::<FoundationType>::new(deep.clone());
        assert!(p.drawn_early() && p.shown().is_none() && p.read.is_err());
        assert_eq!(p.drawn().unwrap().depth(), 2.0);
        // Not one that cannot be.
        let p = Picked::<FoundationType>::new(deep.replace("0.5 m", "3 m"));
        assert!(p.drawn().is_none());
    }

    #[test]
    fn a_layer_says_what_it_lacks() {
        let l = of::<GroundProfile>(
            "id = \"g\"\norigin = \"test\"\n[water]\n[[layer]]\nname = \"a\"\n[[layer]]\n",
        );
        assert_eq!(
            ways(&l.missing),
            ["water.depth", "layer.1.name", "layer.0.to"]
        );
        assert!(l.problems.is_empty(), "{:?}", l.problems);
        assert_eq!(l.missing[2].1, "Down to");
        // With boreholes it stands with them.
        let l = of::<GroundProfile>(
            "id = \"g\"\norigin = \"test\"\n[[layer]]\nname = \"a\"\n[[layer]]\nname = \"b\"\n\
             [[borehole]]\nname = \"1\"\nat = [0.0, 0.0]\nlayer = [{ name = \"a\", to = 1 }]\n",
        );
        assert!(l.missing.is_empty(), "{:?}", l.missing);
    }

    /// The examples have nothing missing, wrong or unknown.
    #[test]
    fn the_examples_are_whole() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
        let mut seen = 0;
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            let l = if path.extension().is_some_and(|e| e == FOUNDATIONS) {
                Picked::<FoundationType>::open(path.clone()).looked
            } else if path.extension().is_some_and(|e| e == GROUNDS) {
                Picked::<GroundProfile>::open(path.clone()).looked
            } else {
                continue;
            };
            seen += 1;
            let all = (l.missing.len(), l.problems.len(), l.unknown.len());
            assert_eq!(all, (0, 0, 0), "{}: {l:?}", path.display());
        }
        assert!(seen >= 10);
    }

    /// A file of before that names no entry is saved as it was but for what is
    /// changed: its version too, for the programs of before to read it. One
    /// that names an entry gets the version they refuse, and its own back
    /// once the name is gone.
    #[test]
    fn a_file_without_names_keeps_its_version() {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
        let to = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-kept-{}.ohlfo", std::process::id())),
        );
        let edit = |p: &mut Picked<FoundationType>, way: &str, v: &str| {
            let change = |d: &mut DocumentMut| match v {
                "" => {
                    crate::tree::remove(d, way);
                    Ok(())
                }
                v => crate::tree::set(d, way, v.into()),
            };
            let changed = |d: &mut DocumentMut| FoundationType::change(d, change);
            p.doc.edit(way, None, changed).unwrap();
            p.follow();
        };
        for (file, version) in [
            ("pad-footing.ohlfo", 1),
            ("block.ohlfo", 1),
            ("pad-with-stub.ohlfo", 2),
            ("block-with-anchor-bolts.ohlfo", 2),
        ] {
            let text = std::fs::read_to_string(from.join(file)).unwrap();
            let said = format!("version = {version}");
            assert!(text.contains(&said), "{file}");
            let mut p = Picked::<FoundationType>::open(from.join(file));
            let id = p.value("id").unwrap().as_str().unwrap().to_owned();
            edit(&mut p, "id", "another");
            p.doc.save(Some(&to), true).unwrap();
            let kept = std::fs::read_to_string(&to).unwrap();
            assert_eq!(
                kept,
                text.replacen(&format!("id = \"{id}\""), "id = \"another\"", 1),
                "{file}"
            );
            edit(&mut p, "concrete.entry", "example-concrete-25");
            assert!(p.doc.text().contains("version = 3"), "{file}");
            edit(&mut p, "concrete.entry", "");
            assert!(p.doc.text().contains(&said), "{file}");
            // What is said of laps needs one more.
            let bars = match file {
                "pad-with-stub.ohlfo" => "footing.pad_bars.piece",
                "block-with-anchor-bolts.ohlfo" => "block.bars.piece",
                _ => continue,
            };
            edit(&mut p, bars, "8 m");
            assert!(p.doc.text().contains("version = 4"), "{file}");
            edit(&mut p, bars, "");
            assert!(p.doc.text().contains(&said), "{file}");
        }
        std::fs::remove_file(&to).unwrap();
    }

    #[test]
    fn a_text_that_does_not_read_shows_the_last_that_did() {
        let text = "id = \"b\"\n[block]\ndiameter = \"2 m\"\ndepth = \"2 m\"\n";
        let mut p = Picked::<FoundationType>::new(text.to_owned());
        assert!(p.read.is_ok());
        p.doc
            .edit("depth", None, |d| {
                crate::tree::set(d, "block.depth", "0 m".into())
            })
            .unwrap();
        p.follow();
        assert!(p.read.is_err());
        assert_eq!(p.shown().unwrap().depth(), 2.0);
        assert_eq!(p.name(), "b");
    }

    /// An entry of the library beside it: its values are there, and another
    /// library gives another foundation.
    #[test]
    fn a_changed_entry_is_seen() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-picked-{}", std::process::id())),
        );
        let (own, lib) = (dir.join("Foundations"), dir.join("FoundationParts"));
        for d in [&own, &lib] {
            std::fs::create_dir_all(d).unwrap();
        }
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
        let read = |f: &str| std::fs::read_to_string(from.join(f)).unwrap();
        let file = own.join("pad.ohlfo");
        std::fs::write(&file, read("pad-on-named-micropiles.ohlfo")).unwrap();
        let mut p = Picked::<FoundationType>::open(file);
        assert!(p.read.as_ref().unwrap_err().contains("nothing taken"));
        let at: Vec<&str> = p.looked.problems.iter().map(|p| p.at.as_str()).collect();
        assert!(at.contains(&"concrete.entry") && at.contains(&"footing.pile.0.entry"));
        let parts = read("FoundationParts/example-parts.ohlfparts");
        std::fs::write(lib.join("a.ohlfparts"), &parts).unwrap();
        p.look(None);
        assert!(p.read.is_ok() && p.looked.problems.is_empty());
        let (before, text) = (p.state(), p.stamp);
        std::fs::write(lib.join("b.ohlfparts"), "").unwrap();
        p.look(None);
        assert_eq!(p.state(), before);
        let other = parts.replace("wall = \"8 mm\"", "wall = \"7 mm\"");
        std::fs::write(lib.join("a.ohlfparts"), other).unwrap();
        // (Written within the clock's step of the last look.)
        p.read_libraries_again();
        p.follow();
        assert_ne!(p.state(), before);
        assert_eq!(p.stamp, text);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
