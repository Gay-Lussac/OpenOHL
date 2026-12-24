// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The library of foundation parts (`.ohlfparts`): concretes, reinforcing
//! steels, micropiles and anchor bolts, each an entry with an id and where
//! its values come from. A foundation (file version 3) names one with
//! `entry = "<id>"` in the table whose values it gives:
//!
//! ```toml
//! format = "ohl-foundation-parts"
//! version = 1
//!
//! [[concrete]]
//! id = "example-concrete-25"
//! origin = "example"           # standard, maker, test, typical, assumed, example
//! source = "invented"          # required: which document, of which date
//! strength = "25 MPa"
//! ```
//!
//! **The entry's values are laid under those typed, in the file's own table,
//! before it is read** ([`fill`]), so everything that reads a foundation finds
//! what it would find with the values typed. Nothing is silent: what was taken,
//! what the foundation says otherwise and what then no longer counts is kept
//! ([`Taken`]). A name that nobody or more than one file says takes nothing.
//!
//! Bolts of cleats and the steel of plates have their libraries already
//! (`.ohlb`, the materials of `.ohlsec`): their entries come in through
//! [`Parts::put`].

use std::collections::BTreeMap;
use std::fmt;

use ohl_core::units::{Area, Density, Force, Length, Stress};
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use crate::foundation::Concrete;
use crate::problem::{Problem, Problems};
use crate::steel::BoltEnd;

/// `format` header of a library of foundation parts.
pub const PARTS_FILE_FORMAT: &str = "ohl-foundation-parts";
/// The version written.
pub const PARTS_FILE_VERSION: u32 = 1;
/// File extension of a library of foundation parts.
pub const PARTS_FILE_EXTENSION: &str = "ohlfparts";
/// Its folder, beside `Foundations` and `Grounds`.
pub const PARTS_FOLDER: &str = "FoundationParts";
/// The first version of a foundation's file that can name an entry.
pub const PARTS_SINCE_VERSION: u32 = 3;

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum List {
    /// `[[concrete]]`.
    Concrete,
    /// `[[reinforcement]]`.
    Reinforcement,
    /// `[[micropile]]`.
    Micropile,
    /// `[[anchor_bolt]]`.
    AnchorBolt,
    /// A bolt of the structures' bolt library.
    Bolt,
    /// A material of the cross-section library.
    Material,
}

impl List {
    /// Those of a `.ohlfparts` file.
    pub const OWN: [Self; 4] = [
        Self::Concrete,
        Self::Reinforcement,
        Self::Micropile,
        Self::AnchorBolt,
    ];

    /// Its key in the file.
    pub fn key(self) -> &'static str {
        match self {
            Self::Concrete => "concrete",
            Self::Reinforcement => "reinforcement",
            Self::Micropile => "micropile",
            Self::AnchorBolt => "anchor_bolt",
            Self::Bolt => "bolt",
            Self::Material => "material",
        }
    }

    /// One of it, in words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Concrete => "concrete",
            Self::Reinforcement => "reinforcing steel",
            Self::Micropile => "micropile",
            Self::AnchorBolt => "anchor bolt",
            Self::Bolt => "bolt",
            Self::Material => "material",
        }
    }

    /// The library it is in, in words.
    pub fn library(self) -> &'static str {
        match self {
            Self::Bolt => "the bolt library",
            Self::Material => "the materials of the cross-section library",
            _ => "the library of foundation parts",
        }
    }

    /// Which of its values a foundation takes, and under which key.
    pub fn gives(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Concrete => &[
                ("class", "class"),
                ("strength", "strength"),
                ("elasticity", "elasticity"),
                ("density", "density"),
                ("largest_aggregate", "largest_aggregate"),
            ],
            Self::Reinforcement => &[
                ("grade", "grade"),
                ("yield_strength", "yield_strength"),
                ("tensile_strength", "tensile_strength"),
            ],
            Self::Micropile => &[
                ("drill_diameter", "diameter"),
                ("bar_area", "bar_area"),
                ("bar_diameter", "bar_diameter"),
                ("bar_outside", "bar_outside"),
                ("bar_inside", "bar_inside"),
                ("bar_yield", "bar_yield"),
                ("bar_tensile", "bar_tensile"),
                ("elasticity", "elasticity"),
                ("grout_strength", "grout_strength"),
                ("grout_elasticity", "grout_elasticity"),
                ("stated_load", "stated_load"),
            ],
            Self::AnchorBolt => &[
                ("diameter", "diameter"),
                ("thread_area", "thread_area"),
                ("grade", "grade"),
                ("yield_strength", "yield_strength"),
                ("tensile_strength", "tensile_strength"),
                ("end", "end"),
                ("end_size", "end_size"),
                ("end_thickness", "end_thickness"),
            ],
            Self::Bolt => &[
                ("diameter", "bolt_diameter"),
                ("grade", "bolt_grade"),
                ("yield_strength", "bolt_yield_strength"),
                ("tensile_strength", "bolt_tensile_strength"),
            ],
            Self::Material => &[("yield_strength", "yield_strength")],
        }
    }

    /// What of the entry no longer counts where the foundation says the first
    /// one itself: it belongs to the other value. (The word of a class or a
    /// grade and its strengths go together, a data sheet's load and its bar.)
    fn falls_with(self) -> &'static [(&'static str, &'static [&'static str])] {
        const LOAD: &str = "stated_load";
        match self {
            Self::Concrete => &[("class", &["strength"]), ("strength", &["class"])],
            Self::Reinforcement => &[
                ("grade", &["yield_strength", "tensile_strength"]),
                ("yield_strength", &["grade", "tensile_strength"]),
                ("tensile_strength", &["grade", "yield_strength"]),
            ],
            Self::Micropile => &[
                (
                    "bar_area",
                    &["bar_diameter", "bar_outside", "bar_inside", LOAD],
                ),
                (
                    "bar_diameter",
                    &["bar_area", "bar_outside", "bar_inside", LOAD],
                ),
                ("bar_yield", &["bar_tensile", LOAD]),
                ("bar_tensile", &["bar_yield", LOAD]),
            ],
            Self::AnchorBolt => &[
                ("diameter", &["thread_area"]),
                ("grade", &["yield_strength", "tensile_strength"]),
                ("yield_strength", &["grade", "tensile_strength"]),
                ("tensile_strength", &["grade", "yield_strength"]),
                ("end", &["end_size", "end_thickness"]),
            ],
            Self::Bolt => &[
                (
                    "bolt_grade",
                    &["bolt_yield_strength", "bolt_tensile_strength"],
                ),
                (
                    "bolt_yield_strength",
                    &["bolt_grade", "bolt_tensile_strength"],
                ),
                (
                    "bolt_tensile_strength",
                    &["bolt_grade", "bolt_yield_strength"],
                ),
            ],
            Self::Material => &[],
        }
    }
}

/// Where an entry's values come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryOrigin {
    /// A class of a standard.
    Standard,
    /// Its maker's data sheet or approval.
    Maker,
    /// Tested.
    Test,
    /// A typical value: to be confirmed.
    Typical,
    /// Assumed: to be confirmed.
    Assumed,
    /// Invented, to show how it is done: for no real foundation.
    Example,
}

impl EntryOrigin {
    /// All of them, with their words in a file.
    pub const ALL: [(&'static str, Self); 6] = [
        ("standard", Self::Standard),
        ("maker", Self::Maker),
        ("test", Self::Test),
        ("typical", Self::Typical),
        ("assumed", Self::Assumed),
        ("example", Self::Example),
    ];

    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Standard => "class of a standard",
            Self::Maker => "data sheet",
            Self::Test => "test",
            Self::Typical => "typical value, to be confirmed",
            Self::Assumed => "assumed, to be confirmed",
            Self::Example => "an example with invented values, for no real foundation",
        }
    }

    /// As files write it.
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|a| a.1 == self).map_or("", |a| a.0)
    }

    /// Whether its values are nothing to build on yet.
    pub fn to_confirm(self) -> bool {
        matches!(self, Self::Typical | Self::Assumed | Self::Example)
    }
}

/// A load that a data sheet or an approval states for a pile or its bar.
/// Shown beside what is calculated, never in its place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatedLoad {
    /// What kind of load it is.
    pub what: LoadKind,
    /// Pulled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<Force>,
    /// Pushed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<Force>,
    /// What it holds for ("the bar alone", "30 mm of grout round it").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub condition: String,
    /// The document, where it is another than the entry's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// What a stated load is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadKind {
    /// The steel begins to yield.
    Yield,
    /// A characteristic resistance, before any factor.
    Characteristic,
    /// What may act, factors taken off already.
    Permitted,
}

impl LoadKind {
    /// As files write it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Yield => "yield",
            Self::Characteristic => "characteristic",
            Self::Permitted => "permitted",
        }
    }
}

macro_rules! body {
    ($name:ident { $($(#[$attr:meta])* $field:ident: $type:ty,)* }) => {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name {
            $($(#[$attr])* #[serde(default)] $field: $type,)*
        }
    };
}

body! { Reinforcement {
    grade: String,
    yield_strength: Option<Stress>,
    tensile_strength: Option<Stress>,
    elasticity: Option<Stress>,
    density: Option<Density>,
    diameters: Vec<Length>,
} }

body! { Micropile {
    drill_diameter: Option<Length>,
    bar_area: Option<Area>,
    bar_diameter: Option<Length>,
    bar_outside: Option<Length>,
    bar_inside: Option<Length>,
    bar_yield: Option<Stress>,
    bar_tensile: Option<Stress>,
    casing: Option<Tube>,
    elasticity: Option<Stress>,
    grout_strength: Option<Stress>,
    grout_elasticity: Option<Stress>,
    stated_load: Vec<StatedLoad>,
} }

/// A casing without its length: that is the foundation's.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tube {
    diameter: Length,
    wall: Length,
    #[serde(rename = "yield")]
    yields_at: Stress,
    #[serde(default, rename = "threaded")]
    _threaded: Option<bool>,
}

body! { AnchorBolt {
    diameter: Option<Length>,
    thread_area: Option<Area>,
    #[serde(rename = "grade")]
    _grade: String,
    yield_strength: Option<Stress>,
    tensile_strength: Option<Stress>,
    elasticity: Option<Stress>,
    density: Option<Density>,
    end: Option<BoltEnd>,
    end_size: Option<Length>,
    end_thickness: Option<Length>,
} }

/// The keys every entry can have.
const HEAD: [&str; 5] = ["id", "name", "origin", "source", "note"];

/// An entry of a library.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// What it is.
    pub list: List,
    /// Its id.
    pub id: String,
    /// Its name (empty: none).
    pub name: String,
    /// Where its values come from; none: its library does not say it (bolts,
    /// materials).
    pub origin: Option<EntryOrigin>,
    /// Which document.
    pub source: String,
    /// A note.
    pub note: String,
    /// Its values, as the file has them.
    pub values: Table,
}

impl Entry {
    /// What its table in list `list` of a file says, whether it can be so or
    /// not.
    pub fn of(list: List, table: &Table) -> Self {
        let word = |key: &str| {
            let v = table.get(key).and_then(Value::as_str).unwrap_or_default();
            v.trim().to_owned()
        };
        let origin = word("origin");
        Self {
            list,
            id: word("id"),
            name: word("name"),
            origin: (EntryOrigin::ALL.iter())
                .find(|(w, _)| *w == origin)
                .map(|(_, o)| *o),
            source: word("source"),
            note: word("note"),
            values: (table.iter())
                .filter(|(k, _)| !HEAD.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        }
    }

    /// The same, refused where it cannot be so.
    pub fn read(list: List, table: &Table) -> Result<Self, String> {
        let entry = Self::of(list, table);
        let of = |e: String| {
            let id = if entry.id.is_empty() { "?" } else { &entry.id };
            format!("{} {id}: {e}", list.words())
        };
        if let Some(k) = (HEAD.iter()).find(|k| table.get(**k).is_some_and(|v| !v.is_str())) {
            return Err(of(format!("{k} is not a word")));
        }
        match problems_of(list, table).into_iter().next() {
            Some(p) => Err(of(p.to_string())),
            None => Ok(entry),
        }
    }

    /// What it cannot be, each at its key; `origin` as the file has it.
    fn problems(&self, origin: &str) -> Vec<Problem> {
        let mut out = Problems::default();
        let good = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
        if self.id.is_empty() || !self.id.chars().all(good) {
            out.say("id", "its id takes letters, digits, - _ . (not empty)");
        }
        if self.origin.is_none() {
            let all = EntryOrigin::ALL.map(|(w, _)| w).join(", ");
            out.say(
                "origin",
                if origin.is_empty() {
                    format!("where its values come from is missing (origin: {all})")
                } else {
                    format!("origin \"{origin}\" is none of {all}")
                },
            );
        }
        if self.source.is_empty() {
            out.say(
                "source",
                "the document its values are from is missing (source)",
            );
        }
        self.check_values(&mut out);
        out.all
    }

    fn check_values(&self, out: &mut Problems) {
        fn read<T: serde::de::DeserializeOwned>(t: &Table, out: &mut Problems) -> Option<T> {
            match Value::Table(t.clone()).try_into::<T>() {
                Ok(v) => Some(v),
                Err(e) => {
                    out.say("", e.to_string().trim().to_owned());
                    None
                }
            }
        }
        fn above<T: Copy>(out: &mut Problems, si: fn(T) -> f64, all: &[(&str, Option<T>)]) {
            for (at, v) in all {
                if let Some(v) = v {
                    out.positive(at, at, si(*v));
                }
            }
        }
        fn breaks(out: &mut Problems, keys: [&str; 2], y: Option<Stress>, b: Option<Stress>) {
            if y.zip(b).is_some_and(|(y, b)| b < y) {
                out.say_with(keys[1], &[keys[0]], "it would break before it yields");
            }
        }
        let t = &self.values;
        match self.list {
            List::Concrete => {
                let Some(c) = read::<Concrete>(t, out) else {
                    return;
                };
                above(
                    out,
                    Stress::si,
                    &[("strength", c.strength), ("elasticity", c.elasticity)],
                );
                above(out, |d: Density| d.si(), &[("density", c.density)]);
                above(
                    out,
                    Length::si,
                    &[("largest_aggregate", c.largest_aggregate)],
                );
            }
            List::Reinforcement => {
                let Some(r) = read::<Reinforcement>(t, out) else {
                    return;
                };
                if r.grade.trim().is_empty() && t.contains_key("grade") {
                    out.say("grade", "the grade is empty");
                }
                above(
                    out,
                    Stress::si,
                    &[
                        ("yield_strength", r.yield_strength),
                        ("tensile_strength", r.tensile_strength),
                        ("elasticity", r.elasticity),
                    ],
                );
                above(out, |d: Density| d.si(), &[("density", r.density)]);
                for d in r.diameters {
                    out.positive("diameters", "a diameter", d.si());
                }
                let both = ["yield_strength", "tensile_strength"];
                breaks(out, both, r.yield_strength, r.tensile_strength);
            }
            List::Micropile => {
                if let Some(p) = read::<Micropile>(t, out) {
                    p.check(out);
                }
            }
            List::AnchorBolt => {
                let Some(b) = read::<AnchorBolt>(t, out) else {
                    return;
                };
                above(
                    out,
                    Stress::si,
                    &[
                        ("yield_strength", b.yield_strength),
                        ("tensile_strength", b.tensile_strength),
                        ("elasticity", b.elasticity),
                    ],
                );
                above(out, |d: Density| d.si(), &[("density", b.density)]);
                above(
                    out,
                    Length::si,
                    &[
                        ("diameter", b.diameter),
                        ("end_size", b.end_size),
                        ("end_thickness", b.end_thickness),
                    ],
                );
                above(out, Area::si, &[("thread_area", b.thread_area)]);
                if (b.thread_area.zip(b.diameter)).is_some_and(|(a, d)| a.si() > circle(d)) {
                    out.say_with(
                        "thread_area",
                        &["diameter"],
                        "the thread's area is more than the whole bolt's",
                    );
                }
                if b.end.is_none() && (b.end_size.is_some() || b.end_thickness.is_some()) {
                    out.say_with(
                        "end",
                        &["end_size", "end_thickness"],
                        "what holds its end is missing (end)",
                    );
                }
                let both = ["yield_strength", "tensile_strength"];
                breaks(out, both, b.yield_strength, b.tensile_strength);
            }
            // (Read by their own libraries.)
            List::Bolt | List::Material => {}
        }
    }

    /// Its table, as a file has it.
    pub fn table(&self) -> Table {
        let mut out = Table::new();
        let origin = self.origin.map_or("", EntryOrigin::word);
        for (k, v) in [
            ("id", self.id.as_str()),
            ("name", &self.name),
            ("origin", origin),
            ("source", &self.source),
            ("note", &self.note),
        ] {
            if !v.is_empty() {
                out.insert(k.into(), v.into());
            }
        }
        out.extend(self.values.clone());
        out
    }

    /// Whether `other` has the same values, whatever its name and note.
    pub fn same_values(&self, other: &Self) -> bool {
        self.list == other.list && self.values == other.values
    }

    /// Its name, or its id.
    pub fn title(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    /// Its main values in one line.
    pub fn in_short(&self) -> String {
        let keys: &[(&str, &str)] = match self.list {
            List::Concrete => &[("class", ""), ("strength", ""), ("elasticity", "E ")],
            List::Reinforcement => &[("grade", ""), ("yield_strength", "yields at ")],
            List::Micropile => &[
                ("drill_diameter", "drilled "),
                ("bar_outside", "bar "),
                ("bar_diameter", "bar "),
                ("bar_yield", "yields at "),
            ],
            List::AnchorBolt | List::Bolt => &[("diameter", ""), ("grade", "")],
            List::Material => &[("yield_strength", "yields at ")],
        };
        let mut out: Vec<String> = (keys.iter())
            .filter_map(|(k, word)| Some(format!("{word}{}", in_words(self.values.get(*k)?))))
            .collect();
        if self.values.contains_key("casing") {
            out.push("with a casing".into());
        }
        out.join(", ")
    }

    /// All it says, sorted, as one text: another text, another entry.
    pub fn canonical(&self) -> String {
        let mut all = self.values.clone();
        for (k, v) in [
            ("id", &self.id),
            ("name", &self.name),
            ("source", &self.source),
            ("note", &self.note),
        ] {
            all.insert(k.into(), Value::String(v.clone()));
        }
        let origin = self.origin.map_or("", EntryOrigin::word);
        all.insert("origin".into(), origin.into());
        format!("{} {}", self.list.key(), sorted(&Value::Table(all)))
    }
}

impl Micropile {
    fn check(&self, out: &mut Problems) {
        for (at, v) in [
            ("drill_diameter", self.drill_diameter),
            ("bar_diameter", self.bar_diameter),
            ("bar_outside", self.bar_outside),
            ("bar_inside", self.bar_inside),
        ] {
            if let Some(v) = v {
                out.positive(at, at, v.si());
            }
        }
        for (at, v) in [
            ("bar_yield", self.bar_yield),
            ("bar_tensile", self.bar_tensile),
            ("elasticity", self.elasticity),
            ("grout_strength", self.grout_strength),
            ("grout_elasticity", self.grout_elasticity),
        ] {
            if let Some(v) = v {
                out.positive(at, at, v.si());
            }
        }
        if let Some(a) = self.bar_area {
            out.positive("bar_area", "bar_area", a.si());
        }
        if self.bar_area.is_some() && self.bar_diameter.is_some() {
            out.say_with(
                "bar_diameter",
                &["bar_area"],
                "a bar takes bar_area or bar_diameter",
            );
        }
        // A thread cuts into the steel: the ring between the diameters is
        // more than what carries.
        if self.bar_area.is_none() && (self.bar_outside.is_some() || self.bar_inside.is_some()) {
            out.say_with(
                "bar_area",
                &["bar_outside", "bar_inside"],
                "the bar's area is missing (bar_area, of its data sheet): worked out from the \
                 diameters it would be too large, the thread cuts into it",
            );
        }
        if (self.bar_outside.zip(self.bar_inside)).is_some_and(|(o, i)| i >= o) {
            out.say_with(
                "bar_inside",
                &["bar_outside"],
                "the bar is wider inside than outside",
            );
        }
        if (self.bar_outside.zip(self.bar_area)).is_some_and(|(o, a)| a.si() > circle(o)) {
            out.say_with(
                "bar_area",
                &["bar_outside"],
                "the bar's area is more than its outside diameter holds",
            );
        }
        if (self.bar_yield.zip(self.bar_tensile)).is_some_and(|(y, b)| b < y) {
            out.say_with(
                "bar_tensile",
                &["bar_yield"],
                "the bar would break before it yields",
            );
        }
        let bar = self.bar_outside.or(self.bar_diameter);
        let mut room = self.drill_diameter;
        if let Some(c) = &self.casing {
            for (at, v) in [
                ("casing.diameter", c.diameter.si()),
                ("casing.wall", c.wall.si()),
                ("casing.yield", c.yields_at.si()),
            ] {
                out.positive(at, at, v);
            }
            if self.drill_diameter.is_some_and(|d| c.diameter > d) {
                out.say_with(
                    "casing.diameter",
                    &["drill_diameter"],
                    "the casing does not fit into the hole",
                );
            }
            room = Some(Length::from_si(c.diameter.si() - 2.0 * c.wall.si()));
        }
        if bar.zip(room).is_some_and(|(b, r)| b > r) {
            out.say_with(
                "bar_area",
                &["bar_outside", "bar_diameter", "drill_diameter", "casing"],
                "the bar does not fit into it",
            );
        }
        for (k, l) in self.stated_load.iter().enumerate() {
            if l.pull.is_none() && l.push.is_none() {
                out.say(
                    &format!("stated_load.{k}"),
                    "a stated load takes pull, push or both",
                );
            }
            for (key, v) in [("pull", l.pull), ("push", l.push)] {
                if let Some(v) = v {
                    out.positive(&format!("stated_load.{k}.{key}"), key, v.si());
                }
            }
        }
    }
}

/// The area of a circle, m².
fn circle(d: Length) -> f64 {
    std::f64::consts::FRAC_PI_4 * d.si() * d.si()
}

/// A value in words.
pub fn in_words(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Boolean(true) => "yes".into(),
        Value::Boolean(false) => "no".into(),
        Value::Array(a) => a.iter().map(in_words).collect::<Vec<_>>().join(", "),
        Value::Table(t) => {
            let mut all: Vec<_> = t.iter().collect();
            all.sort_by_key(|(k, _)| (*k).clone());
            let all = all.iter().map(|(k, v)| format!("{k} {}", in_words(v)));
            all.collect::<Vec<_>>().join(", ")
        }
        v => v.to_string(),
    }
}

/// A value with its keys in order.
fn sorted(v: &Value) -> String {
    match v {
        Value::Table(t) => {
            let mut all: Vec<_> = t.iter().collect();
            all.sort_by_key(|(k, _)| (*k).clone());
            let all = all.iter().map(|(k, v)| format!("{k}={}", sorted(v)));
            format!("{{{}}}", all.collect::<Vec<_>>().join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(sorted).collect::<Vec<_>>().join(",")),
        v => v.to_string(),
    }
}

/// The entries of a `.ohlfparts` file.
pub fn read_file(text: &str) -> Result<Vec<Entry>, String> {
    let t: Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let format = match t.get("format") {
        None => None,
        Some(v) => Some(v.as_str().ok_or("format is not a word")?),
    };
    let version = match t.get("version") {
        None => None,
        Some(v) => Some(
            (v.as_integer().and_then(|v| u32::try_from(v).ok())).ok_or("version is no number")?,
        ),
    };
    let supported = PARTS_FILE_VERSION;
    let what = "library of foundation parts";
    ohl_core::files::check_header(format, version, PARTS_FILE_FORMAT, supported, what)?;
    let known = |k: &str| {
        ["format", "version", "name", "note"].contains(&k) || List::OWN.iter().any(|l| l.key() == k)
    };
    if let Some(k) = t.keys().find(|k| !known(k)) {
        let all = List::OWN.map(|l| format!("[[{}]]", l.key())).join(", ");
        return Err(format!("\"{k}\" is not known: a library has {all}"));
    }
    let mut out: Vec<Entry> = Vec::new();
    for list in List::OWN {
        let rows = match t.get(list.key()) {
            None => continue,
            Some(Value::Array(rows)) => rows,
            Some(_) => return Err(format!("{0} is not a list: [[{0}]]", list.key())),
        };
        for row in rows {
            let row = (row.as_table())
                .ok_or_else(|| format!("{0} is not a list of tables: [[{0}]]", list.key()))?;
            let e = Entry::read(list, row)?;
            if let Some(other) = out.iter().find(|o| o.id == e.id) {
                return Err(format!(
                    "two entries have the id {}: a {} and a {}",
                    e.id,
                    other.list.words(),
                    list.words()
                ));
            }
            out.push(e);
        }
    }
    Ok(out)
}

/// What an entry's table (an entry of list `list` in a file) cannot be, each
/// at its key.
pub fn problems_of(list: List, table: &Table) -> Vec<Problem> {
    let origin = table.get("origin").and_then(Value::as_str);
    Entry::of(list, table).problems(origin.unwrap_or_default().trim())
}

/// What the table `table` of a foundation says itself, as the values of an
/// entry of `list` (the casing without its length: that is the foundation's).
pub fn values_for(list: List, table: &Table) -> Table {
    let mut out = Table::new();
    for (from, to) in list.gives() {
        if let Some(v) = table.get(*to) {
            out.insert((*from).to_owned(), v.clone());
        }
    }
    if list == List::Micropile
        && let Some(Value::Table(tube)) = table.get("casing")
    {
        let mut tube = tube.clone();
        tube.remove("length");
        if !tube.is_empty() {
            out.insert("casing".into(), Value::Table(tube));
        }
    }
    out
}

/// The tables of a library's text, in the order of the file, read or not: for
/// the page it is edited on.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Library(Table);

impl Library {
    /// Its rows, by list and place.
    pub fn rows(&self) -> impl Iterator<Item = (List, usize, &Table)> {
        List::OWN.into_iter().flat_map(|l| {
            let rows = self.0.get(l.key()).and_then(Value::as_array);
            (rows.into_iter().flatten().enumerate())
                .filter_map(move |(k, v)| Some((l, k, v.as_table()?)))
        })
    }

    /// What its entries cannot be, each at its key (`micropile.0.bar_area`).
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let id = |t: &Table| {
            let id = t.get("id").and_then(Value::as_str).unwrap_or_default();
            id.trim().to_owned()
        };
        for (l, k, t) in self.rows() {
            let at = |key: &str| match key {
                "" => format!("{}.{k}", l.key()),
                key => format!("{}.{k}.{key}", l.key()),
            };
            out.extend(problems_of(l, t).into_iter().map(|p| Problem {
                at: at(&p.at),
                with: p.with.iter().map(|w| at(w)).collect(),
                ..p
            }));
            let own = id(t);
            let before = self.rows().take_while(|(m, j, _)| (*m, *j) != (l, k));
            if !own.is_empty() && before.into_iter().any(|(_, _, o)| id(o) == own) {
                out.push(Problem {
                    at: at("id"),
                    with: Vec::new(),
                    of: String::new(),
                    text: format!("another entry of this file has the id {own}"),
                });
            }
        }
        out
    }
}

/// The libraries at hand: the entries of every file, by file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parts {
    held: Vec<(String, Entry)>,
    /// Files that do not read, and why.
    unread: Vec<(String, String)>,
}

impl Parts {
    /// Of files (name, text). One that does not read gives nothing and is
    /// named where a name is looked for in vain.
    pub fn of_files<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut out = Self::default();
        for (name, text) in files {
            match read_file(text) {
                Ok(all) => out
                    .held
                    .extend(all.into_iter().map(|e| (name.to_owned(), e))),
                Err(e) => out.unread.push((name.to_owned(), e)),
            }
        }
        out
    }

    /// The `.ohlfparts` files of a folder (none: an empty library).
    pub fn of_folder(dir: &std::path::Path) -> Self {
        let mut out = Self::default();
        out.add_folder(dir);
        out
    }

    /// Those of another folder too.
    pub fn add_folder(&mut self, dir: &std::path::Path) {
        for f in ohl_core::files::files_with_extension(dir, PARTS_FILE_EXTENSION) {
            let name = f
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            match std::fs::read_to_string(&f) {
                Ok(text) => {
                    let one = Self::of_files([(name.as_str(), text.as_str())]);
                    self.held.extend(one.held);
                    self.unread.extend(one.unread);
                }
                Err(e) => self.unread.push((name, e.to_string())),
            }
        }
    }

    /// One more, of file `file`.
    pub fn put(&mut self, file: &str, entry: Entry) {
        self.held.push((file.to_owned(), entry));
    }

    /// A file that does not read, and why.
    pub fn put_unread(&mut self, file: &str, why: String) {
        self.unread.push((file.to_owned(), why));
    }

    /// All of them, with their files.
    pub fn all(&self) -> impl Iterator<Item = (&str, &Entry)> {
        self.held.iter().map(|(f, e)| (f.as_str(), e))
    }

    /// The files that do not read, and why.
    pub fn unread(&self) -> &[(String, String)] {
        &self.unread
    }

    /// The one with the id `id` in list `list` and its file, or why none is
    /// taken.
    pub fn one(&self, list: List, id: &str) -> Result<(&str, &Entry), String> {
        // (The four lists of a file share their ids; bolts and materials are
        // libraries of their own.)
        let own = List::OWN.contains(&list);
        let there = |l: List| l == list || own && List::OWN.contains(&l);
        let found: Vec<(&str, &Entry)> = (self.all())
            .filter(|(_, e)| there(e.list) && e.id == id)
            .collect();
        match found[..] {
            [] => {
                let mut why = format!(
                    "no {} \"{id}\" in {}: nothing taken",
                    list.words(),
                    list.library()
                );
                if !self.unread.is_empty() {
                    let all = self.unread.iter().map(|(f, e)| format!("{f}: {e}"));
                    why += &format!(" (not readable: {})", all.collect::<Vec<_>>().join("; "));
                }
                Err(why)
            }
            [(file, e)] if e.list == list => Ok((file, e)),
            [(file, e)] => Err(format!(
                "\"{id}\" is a {}, not a {} (in {file}): nothing taken",
                e.list.words(),
                list.words()
            )),
            _ => {
                let files: Vec<&str> = found.iter().map(|(f, _)| *f).collect();
                Err(format!(
                    "{} files have an entry \"{id}\" ({}): none taken, one has to get another id",
                    files.len(),
                    files.join(", ")
                ))
            }
        }
    }
}

/// A value a foundation says itself where its entry says another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    /// Its key in the foundation.
    pub key: String,
    /// The foundation's.
    pub own: String,
    /// The entry's.
    pub entry: String,
}

/// What a table of a foundation took from an entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    /// The way to the table: `concrete`, `footing.pile.0`.
    pub way: String,
    /// What the entry is.
    pub list: List,
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The file it is in.
    pub file: String,
    /// Where its values come from.
    pub origin: Option<EntryOrigin>,
    /// Which document.
    pub source: String,
    /// All it says, as one text ([`Entry::canonical`]).
    pub canonical: String,
    /// The values taken, by their keys in the foundation.
    pub values: Vec<(String, String)>,
    /// Those the foundation says itself instead.
    pub own: Vec<Own>,
    /// Those of the entry that do not count beside them.
    pub left: Vec<(String, String)>,
    /// What else is to be known.
    pub notes: Vec<String>,
}

impl fmt::Display for Taken {
    /// `micropile example-pile (rows.ohlfparts), an example …, invented`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.list.words(), self.id)?;
        if !self.file.is_empty() {
            write!(f, " ({})", self.file)?;
        }
        if let Some(o) = self.origin {
            write!(f, ", {}", o.words())?;
        }
        if !self.source.is_empty() {
            write!(f, ": {}", self.source)?;
        }
        Ok(())
    }
}

impl Taken {
    /// The table it is of, as the plugins and the results name it: without the
    /// shape's own name, rows counted from 1 (`pile.1`).
    pub fn table(&self) -> String {
        let way = ["footing.", "slab.", "block."]
            .iter()
            .find_map(|s| self.way.strip_prefix(s))
            .unwrap_or(&self.way);
        let step = |s: &str| {
            s.parse::<usize>()
                .map_or(s.to_owned(), |k| (k + 1).to_string())
        };
        way.split('.').map(step).collect::<Vec<_>>().join(".")
    }

    /// The same for people.
    pub fn place(&self) -> String {
        let table = self.table();
        let (name, nr) = match table.rsplit_once('.') {
            Some((rows, nr)) if nr.parse::<usize>().is_ok() => (rows, format!(" {nr}")),
            _ => (table.as_str(), String::new()),
        };
        let words = match name {
            "concrete" => "concrete",
            "bars" => "bars of the block",
            "chimney_bars" => "bars of the chimney",
            "pad_bars" => "bars of the pad",
            "pile_head_bars" => "rings round the heads of the micropiles",
            "frame.bars" => "bars of the beams",
            "pile" => "micropiles, row",
            "base_plate.bolts" => "anchor bolts",
            "stub.cleat" => "bolts of cleat",
            "base_plate" => "base plate",
            "base_plate.shear_key" => "shear key",
            "stub.end_plate" => "plate at the stub's end",
            other => other,
        };
        format!("{words}{nr}")
    }

    /// The values taken, in words.
    pub fn values_in_words(&self) -> String {
        let all = (self.values.iter())
            .map(|(k, v)| format!("{} {v}", k.replace('_', " ").replace('.', ", ")));
        all.collect::<Vec<_>>().join("; ")
    }

    /// What the foundation says otherwise, in words.
    pub fn otherwise(&self) -> Vec<String> {
        let own = self.own.iter().map(|o| {
            format!(
                "{} {}, this foundation's own; the entry says {}",
                o.key.replace('_', " "),
                o.own,
                o.entry
            )
        });
        let left = self.left.iter().map(|(k, v)| {
            format!(
                "{} {v} of the entry does not count beside it",
                k.replace('_', " ")
            )
        });
        own.chain(left).chain(self.notes.iter().cloned()).collect()
    }
}

/// A table of a foundation that can name an entry: where, by which key.
const PLACES: [(&str, &str, List); 24] = [
    ("concrete", "entry", List::Concrete),
    ("block.bars", "entry", List::Reinforcement),
    ("footing.chimney_bars", "entry", List::Reinforcement),
    ("footing.pad_bars", "entry", List::Reinforcement),
    ("footing.pile_head_bars", "entry", List::Reinforcement),
    ("slab.chimney_bars", "entry", List::Reinforcement),
    ("slab.pad_bars", "entry", List::Reinforcement),
    ("slab.pile_head_bars", "entry", List::Reinforcement),
    ("frame.bars", "entry", List::Reinforcement),
    ("footing.pile.*", "entry", List::Micropile),
    ("slab.pile.*", "entry", List::Micropile),
    ("block.base_plate.bolts", "entry", List::AnchorBolt),
    ("footing.base_plate.bolts", "entry", List::AnchorBolt),
    ("slab.base_plate.bolts", "entry", List::AnchorBolt),
    ("footing.stub.cleat.*", "bolt", List::Bolt),
    ("slab.stub.cleat.*", "bolt", List::Bolt),
    ("block.base_plate", "material", List::Material),
    ("footing.base_plate", "material", List::Material),
    ("slab.base_plate", "material", List::Material),
    ("block.base_plate.shear_key", "material", List::Material),
    ("footing.base_plate.shear_key", "material", List::Material),
    ("slab.base_plate.shear_key", "material", List::Material),
    ("footing.stub.end_plate", "material", List::Material),
    ("slab.stub.end_plate", "material", List::Material),
];

/// The keys that came with the names, in the tables of [`PLACES`]: a file with
/// one of them is of version 3.
const NEW_KEYS: [(List, &[&str]); 3] = [
    (List::Reinforcement, &["tensile_strength"]),
    (
        List::Micropile,
        &["bar_tensile", "bar_outside", "bar_inside", "stated_load"],
    ),
    (List::AnchorBolt, &["thread_area"]),
];

/// A table that can name an entry, there or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The way to it.
    pub way: String,
    /// The key a name stands under.
    pub key: &'static str,
    /// Of which list.
    pub list: List,
    /// The name (none: no entry).
    pub id: Option<String>,
}

/// The table `way` leads to.
fn table_at<'a>(values: &'a Table, way: &str) -> Option<&'a Table> {
    let mut steps = way.split('.');
    let mut v = values.get(steps.next()?)?;
    for s in steps {
        v = match v {
            Value::Array(a) => a.get(s.parse::<usize>().ok()?)?,
            v => v.as_table()?.get(s)?,
        };
    }
    v.as_table()
}

fn table_at_mut<'a>(values: &'a mut Table, way: &str) -> Option<&'a mut Table> {
    let mut steps = way.split('.');
    let mut v = values.get_mut(steps.next()?)?;
    for s in steps {
        v = match v {
            Value::Array(a) => a.get_mut(s.parse::<usize>().ok()?)?,
            v => v.as_table_mut()?.get_mut(s)?,
        };
    }
    v.as_table_mut()
}

/// The tables of a foundation's `values` that can name an entry, those with a
/// name and those without.
pub fn places(values: &Table) -> Vec<Place> {
    let mut out = Vec::new();
    for (way, key, list) in PLACES {
        let ways: Vec<String> = match way.strip_suffix(".*") {
            None => vec![way.to_owned()],
            Some(rows) => {
                let (of, last) = rows.rsplit_once('.').unwrap_or(("", rows));
                let rows_there = table_at(values, of)
                    .and_then(|t| t.get(last)?.as_array())
                    .map_or(0, Vec::len);
                (0..rows_there).map(|k| format!("{rows}.{k}")).collect()
            }
        };
        for way in ways {
            let Some(t) = table_at(values, &way) else {
                continue;
            };
            let id = t.get(key).map(|v| match v {
                Value::String(s) => s.trim().to_owned(),
                v => v.to_string(),
            });
            out.push(Place {
                way,
                key,
                list,
                id: id.filter(|id| !id.is_empty()),
            });
        }
    }
    out
}

/// Whether a table of a foundation's `values` has the key of a name.
pub fn has_names(values: &Table) -> bool {
    (places(values).iter()).any(|p| table_at(values, &p.way).is_some_and(|t| t.contains_key(p.key)))
}

/// The key a name stands under in the table at `way` of a foundation, and the
/// list it is of (none: that table takes no entry).
pub fn name_key(way: &str) -> Option<(&'static str, List)> {
    let numbered = way
        .rsplit_once('.')
        .filter(|(_, k)| k.parse::<usize>().is_ok());
    (PLACES.iter())
        .find(|(w, ..)| match numbered {
            Some((rows, _)) => w.strip_suffix(".*") == Some(rows),
            None => *w == way,
        })
        .map(|(_, key, list)| (*key, *list))
}

/// The lists the foundation file `text` names entries of (it does not read:
/// none).
pub fn named(text: &str) -> Vec<List> {
    let values: Table = toml::from_str(text).unwrap_or_default();
    let mut all: Vec<List> = (places(&values).into_iter())
        .filter(|p| p.id.is_some())
        .map(|p| p.list)
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// What the entries say that the foundation file `text` names, as one text
/// (empty: it names none): another text, and what was worked out with the
/// foundation is out of date. An entry it does not name changes nothing.
pub fn state(text: &str, parts: &Parts) -> String {
    let mut all: Vec<String> = states(text, parts).into_values().collect();
    all.sort_unstable();
    all.dedup();
    all.join("\n")
}

/// The same entry by entry: each by its list and id in words, with what it
/// says.
pub fn states(text: &str, parts: &Parts) -> BTreeMap<String, String> {
    let values: Table = toml::from_str(text).unwrap_or_default();
    (places(&values).into_iter())
        .filter_map(|p| {
            let id = p.id?;
            let says = match parts.one(p.list, &id) {
                Ok((_, e)) => e.canonical(),
                Err(e) => e,
            };
            Some((format!("{} {id}", p.list.words()), says))
        })
        .collect()
}

/// Whether `values` hold anything a foundation's file has since version 3.
pub fn needs_version(values: &Table) -> bool {
    places(values).iter().any(|p| {
        let new = NEW_KEYS
            .iter()
            .find(|n| n.0 == p.list)
            .map_or(&[][..], |n| n.1);
        let own = p.list == List::Material && !p.way.ends_with("base_plate");
        table_at(values, &p.way).is_some_and(|t| {
            t.contains_key(p.key)
                || new.iter().any(|k| t.contains_key(*k))
                || own && t.contains_key("yield_strength")
        })
    })
}

/// What [`fill`] did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filled {
    /// What was taken from where.
    pub taken: Vec<Taken>,
    /// Names that take nothing, and why, at their keys.
    pub problems: Vec<Problem>,
}

/// Lays the values of the entries named in a foundation's `values` under those
/// it says itself, and takes the names out.
pub fn fill(values: &mut Table, parts: &Parts) -> Filled {
    let mut out = Filled::default();
    let places = places(values);
    // The reinforcing steels and anchor bolts, for the steel's stiffness.
    let mut steels: Vec<(String, Option<&Entry>)> = Vec::new();
    for p in &places {
        let Some(t) = table_at_mut(values, &p.way) else {
            continue;
        };
        t.remove(p.key);
        let steel = matches!(p.list, List::Reinforcement | List::AnchorBolt);
        let Some(id) = &p.id else {
            if steel {
                steels.push((p.way.clone(), None));
            }
            continue;
        };
        let say = |at: &str, text: String, out: &mut Filled| {
            out.problems.push(Problem {
                at: format!("{}.{at}", p.way),
                with: Vec::new(),
                of: String::new(),
                text,
            });
        };
        match parts.one(p.list, id) {
            Err(e) => say(p.key, e, &mut out),
            Ok((file, entry)) => {
                if steel {
                    steels.push((p.way.clone(), Some(entry)));
                }
                let (taken, problem) = lay(t, entry, file, &p.way);
                out.taken.push(taken);
                if let Some(e) = problem {
                    say("casing", e, &mut out);
                }
            }
        }
    }
    of_all_steel(values, &steels, &mut out);
    out
}

/// Lays `entry` of `file` under the table `t` at `way`; what it cannot do
/// without the foundation's own word.
fn lay(t: &mut Table, entry: &Entry, file: &str, way: &str) -> (Taken, Option<String>) {
    let mut problem = None;
    let mut taken = Taken {
        way: way.to_owned(),
        list: entry.list,
        id: entry.id.clone(),
        name: entry.name.clone(),
        file: file.to_owned(),
        origin: entry.origin,
        source: entry.source.clone(),
        canonical: entry.canonical(),
        values: Vec::new(),
        own: Vec::new(),
        left: Vec::new(),
        notes: Vec::new(),
    };
    let gives = entry.list.gives();
    let of_entry = |key: &str| {
        let (from, _) = gives.iter().find(|(_, to)| *to == key)?;
        entry.values.get(*from)
    };
    // What the foundation says itself, and what of the entry falls with it.
    let mut left: Vec<&str> = Vec::new();
    for (_, to) in gives {
        let Some(own) = t.get(*to) else { continue };
        let says = of_entry(to);
        if says == Some(own) {
            continue;
        }
        if let Some(v) = says {
            taken.own.push(Own {
                key: (*to).to_owned(),
                own: in_words(own),
                entry: in_words(v),
            });
        }
        let falls = entry.list.falls_with().iter().find(|(k, _)| k == to);
        // (A bar's diameter takes the place of its area. Else a value the entry
        // does not have replaces nothing.)
        let instead = matches!(*to, "bar_diameter" | "bar_area");
        if says.is_some() || instead {
            left.extend(falls.map_or(&[][..], |f| f.1));
        }
    }
    for (from, to) in gives {
        let Some(v) = entry.values.get(*from) else {
            continue;
        };
        if t.contains_key(*to) {
            continue;
        }
        if left.contains(to) {
            taken.left.push(((*to).to_owned(), in_words(v)));
            continue;
        }
        t.insert((*to).to_owned(), v.clone());
        taken.values.push(((*to).to_owned(), in_words(v)));
    }
    if let Some(Value::Table(tube)) = entry.values.get("casing") {
        if let Some(Value::Table(here)) = t.get_mut("casing") {
            for (k, v) in tube {
                let key = format!("casing.{k}");
                match here.get(k) {
                    Some(own) if own != v => taken.own.push(Own {
                        key,
                        own: in_words(own),
                        entry: in_words(v),
                    }),
                    Some(_) => {}
                    None => {
                        here.insert(k.clone(), v.clone());
                        taken.values.push((key, in_words(v)));
                    }
                }
            }
        } else {
            problem = Some(format!(
                "the micropile {} has a casing: how far down it goes here is missing (casing = {{ \
                 length = … }})",
                entry.id
            ));
        }
    }
    if let Some(Value::Array(all)) = entry.values.get("diameters") {
        let si = |v: &Value| v.clone().try_into::<Length>().ok().map(Length::si);
        let known: Vec<f64> = all.iter().filter_map(si).collect();
        let mut used = Vec::new();
        diameters(t, &mut used);
        for d in used {
            let there =
                |v: &Value| si(v).is_none_or(|d| known.iter().any(|k| (k - d).abs() < 1e-6));
            let words = in_words(&d);
            if !there(&d) && !taken.notes.iter().any(|n| n.starts_with(&words)) {
                taken.notes.push(format!(
                    "{words} is not among the diameters of {}: {}",
                    entry.id,
                    in_words(&Value::Array(all.clone()))
                ));
            }
        }
    }
    (taken, problem)
}

/// The bar diameters in a table of bars.
fn diameters(t: &Table, out: &mut Vec<Value>) {
    let mut keys: Vec<&String> = t.keys().collect();
    keys.sort();
    for k in keys {
        match &t[k.as_str()] {
            Value::Table(t) => diameters(t, out),
            v if k == "diameter" => out.push(v.clone()),
            _ => {}
        }
    }
}

/// The stiffness and density of all steel, where the foundation does not say
/// them and every bar and bolt in it is of an entry that says the same.
fn of_all_steel(values: &mut Table, steels: &[(String, Option<&Entry>)], out: &mut Filled) {
    if !steels.iter().any(|s| s.1.is_some()) {
        return;
    }
    for key in ["elasticity", "density"] {
        let typed = (values.get("steel")).and_then(|s| s.as_table()?.get(key));
        if typed.is_some() {
            continue;
        }
        let said: Vec<(&String, &Entry, &Value)> = (steels.iter())
            .filter_map(|(way, e)| Some((way, (*e)?, (*e)?.values.get(key)?)))
            .collect();
        let Some((_, first, v)) = said.first() else {
            continue;
        };
        let si = |v: &Value| match key {
            "density" => v.clone().try_into::<Density>().ok().map(|d| d.si()),
            _ => v.clone().try_into::<Stress>().ok().map(Stress::si),
        };
        if let Some((_, other, w)) = said.iter().find(|(_, _, w)| si(w) != si(v)) {
            out.problems.push(Problem {
                at: format!("steel.{key}"),
                with: said
                    .iter()
                    .map(|(way, ..)| format!("{way}.entry"))
                    .collect(),
                of: String::new(),
                text: format!(
                    "the entries say another {key} of the steel, {} {} and {} {}: which one counts \
                     has to be said ([steel] {key})",
                    first.id,
                    in_words(v),
                    other.id,
                    in_words(w)
                ),
            });
            continue;
        }
        // (One steel whose entry says nothing, or without an entry: not known
        // for all of it, and so missing as before.)
        if said.len() < steels.len() {
            continue;
        }
        let v = (*v).clone();
        let words = in_words(&v);
        let steel = (values.entry("steel")).or_insert_with(|| Value::Table(Table::new()));
        let Some(steel) = steel.as_table_mut() else {
            continue;
        };
        steel.insert(key.to_owned(), v);
        for (way, e, _) in &said {
            if let Some(t) = out
                .taken
                .iter_mut()
                .find(|t| t.way == **way && t.id == e.id)
            {
                t.values.push((format!("steel.{key}"), words.clone()));
            }
        }
    }
}
