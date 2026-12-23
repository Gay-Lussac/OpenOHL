// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation or a ground picked: its text ([`Doc`]), what it reads as, and
//! what is missing or cannot be, each at its key.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

use ohl_foundation_link::FootMovements;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::problem::Problem;
use toml_edit::DocumentMut;

use crate::doc::Doc;
use crate::edit::Editing;
use crate::files::{FOUNDATIONS, GROUNDS, MOVEMENTS, name};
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

    fn parse_text(text: &str) -> Result<Self, String>;
    fn found(&self) -> Vec<Problem>;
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

    fn parse_text(text: &str) -> Result<Self, String> {
        Self::parse(text)
    }

    fn found(&self) -> Vec<Problem> {
        self.problems()
    }

    /// (Its version is that of what it holds.)
    fn change(
        d: &mut DocumentMut,
        change: impl FnOnce(&mut DocumentMut) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = inside_forms::has_steel(d);
        change(d)?;
        inside_forms::keep_version(d, before);
        Ok(())
    }
}

impl Kept for GroundProfile {
    const EXTENSION: &'static str = GROUNDS;
    const FORM: &'static [Part] = forms::GROUND;
    const WHAT: &'static str = "ground";

    fn parse_text(text: &str) -> Result<Self, String> {
        Self::parse(text)
    }

    fn found(&self) -> Vec<Problem> {
        self.problems()
    }
}

impl Kept for FootMovements {
    const EXTENSION: &'static str = MOVEMENTS;
    const FORM: &'static [Part] = forms::MEASURED;
    const WHAT: &'static str = "measured movements";

    fn parse_text(text: &str) -> Result<Self, String> {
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
}

/// One picked, or a new one.
pub(crate) struct Picked<T> {
    pub doc: Doc,
    /// Of its text.
    pub stamp: u64,
    pub read: Result<T, String>,
    /// The last that read, with its text's values, while its text does not.
    last: Option<(T, toml::Table)>,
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

    fn of(doc: Doc) -> Self {
        let mut p = Self {
            doc,
            stamp: 0,
            read: Err(String::new()),
            last: None,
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
            None => T::parse_text(self.doc.plain()),
        };
        self.read = read.map_err(|e| match self.doc.path() {
            Some(p) => format!("{}: {e}", p.display()),
            None => e,
        });
        self.values = self.doc.plain().parse().ok();
        if let (Ok(t), Some(v)) = (&self.read, &self.values) {
            self.last = Some((t.clone(), v.clone()));
        }
        self.looked = self.values.as_ref().map(look::<T>).unwrap_or_default();
    }

    /// Reads its file again when it was written since.
    pub fn look(&mut self) {
        if self.doc.look() {
            self.follow();
        }
    }

    /// Whether closing it would lose something.
    pub fn unsaved(&self) -> bool {
        self.doc.unsaved() || !self.editing.unread.is_empty()
    }

    /// What it reads as, or did last.
    pub fn shown(&self) -> Option<&T> {
        self.last.as_ref().map(|(t, _)| t)
    }

    /// What it says as a number, with what was typed and does not read.
    pub fn says(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.stamp.hash(&mut h);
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

fn look<T: Kept>(values: &toml::Table) -> Looked {
    let mut copy = values.clone();
    let mut walk = Walk {
        out: Looked::default(),
        filled: BTreeSet::new(),
    };
    walk.table(T::FORM, &mut copy, "");
    let Walk { mut out, filled } = walk;
    if let Ok(t) = toml::Value::Table(copy).try_into::<T>() {
        let of_a_stand_in =
            |p: &Problem| filled.contains(&p.at) || p.with.iter().any(|w| filled.contains(w));
        out.problems
            .extend(t.found().into_iter().filter(|p| !of_a_stand_in(p)));
    }
    out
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

    #[test]
    fn a_layer_says_what_it_lacks() {
        let l = of::<GroundProfile>(
            "id = \"g\"\norigin = \"test\"\n[water]\n[[layer]]\nname = \"a\"\n[[layer]]\n",
        );
        assert_eq!(ways(&l.missing), ["water.depth", "layer.1.name"]);
        let at: Vec<&str> = l.problems.iter().map(|p| p.at.as_str()).collect();
        assert_eq!(at, ["layer.0.to"]);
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
        assert!(seen >= 9);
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
}
