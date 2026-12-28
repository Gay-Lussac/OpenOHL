// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Structure type library (`*.ohls`) and insulator assembly library
//! (`*.ohli`): one item per file, TOML with units, loaded from directories
//! (DESIGN_GOALS §10–11).
//!
//! - [`structures`]: structure types in local axes, placement into a line.
//! - [`beside`]: the files a library file names, beside it and nowhere
//!   else.
//! - [`insulators`]: suspension, V-string and strain assemblies.
//! - [`derive`](mod@derive): draft libraries derived from the attachment geometry of an
//!   existing line.
//! - [`templates`]: pylon templates (`*.ohlpt`), the face of a pylon as a
//!   few dimensions, building structure types of level 1.
//! - [`pole`]: the pole of a pole structure, named (`.ohlp`) or described
//!   in the structure file (`[pole]`, levels 1 to 3).
//! - [`extensions`]: height extensions, their bodies and leg extensions.
//! - [`on_members`]: joints inserted on members (a point read from a
//!   file that put it along a member).
//! - [`placed_files`]: the names of the files kept for one placed
//!   structure beside its structure file, and whose they are.
//! - [`string_volumes`]: the volumes on an assembly's strings, their
//!   freedoms, several strings in one assembly (roadmap O6).

/// Snow on a structure's members, in words, said not on the safe side with
/// every snow on them (2026-11-08): on each member's own plan only.
pub const SNOW_BRIDGING: &str = "snow bridging between members (plan bracing, a platform) and \
     snow on gusset plates not counted — the snow on each member's own plan only, so the real \
     snow load can be larger (no input for it yet: keep a margin where snow can bridge)";

pub mod beside;
pub mod bolts;
pub mod connections;
pub mod derive;
pub mod equipment;
pub mod extensions;
pub mod insulators;
pub mod on_members;
pub mod placed_files;
pub mod pole;
pub mod stick;
pub mod string_volumes;
pub mod structures;
pub mod templates;

#[cfg(test)]
mod connection_index_tests;
#[cfg(test)]
mod connection_tests;
#[cfg(test)]
mod joint_tests;
#[cfg(test)]
mod light_tests;
#[cfg(test)]
mod pole_extension_tests;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

pub use beside::file_beside;
pub use equipment::Equipment;
pub use extensions::{ExtendedBody, Extension, LegChoice, LegExtension, LegLength};
pub use insulators::{
    AssemblyKind, InsulatorAssembly, InsulatorLibrary, InsulatorLimits, RatingKind,
};
pub use pole::{InlinePole, PoleRef, PoleRing, PoleShape, PoleWall};
pub use stick::{Stick, StickBuilder, StickLine};
pub use string_volumes::{
    Along, Arrangement, ElectricalState, Freedom, ShapeKind, StringShape, StringVolumes,
};
pub use structures::{
    AllowedSpans, AttachmentCapacity, Capacity, Detail, Interaction, Joint, JointKind, JointSource,
    NOT_ATTACH, ON_JOINT, PlacedAttachment, PlacedPoint, PlacedString, PlacedStrings, PlacedWire,
    PointPlace, REVIEWED_VERSION, SAME_JOINT, SpanLimit, StructureLibrary, StructureType,
    StructureWind, TypePoint, TypeString, TypeWire, UNLINKED_POINT_VERSION, WindBand, point_joints,
    unlinked_words,
};

/// Error loading a library item.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryError {
    /// File concerned.
    pub path: PathBuf,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

impl std::error::Error for LibraryError {}

/// An item stored one per file in a library directory.
pub trait LibraryItem: Sized + for<'de> serde::Deserialize<'de> {
    /// File extension, without the dot.
    const EXTENSION: &'static str;
    /// Human-readable kind, for messages.
    const KIND: &'static str;

    /// Unique id.
    fn id(&self) -> &str;

    /// Plausibility checks.
    fn check(&self) -> Result<(), String>;

    /// Fills in what follows from the rest of the file, before the checks.
    fn prepare(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Parses and checks one file's text.
    fn parse(path: &Path, text: &str) -> Result<Self, LibraryError> {
        let error = |message: String| LibraryError {
            path: path.to_owned(),
            message,
        };
        let mut item: Self = toml::from_str(text).map_err(|e| error(e.to_string()))?;
        let id = item.id().to_owned();
        item.prepare()
            .map_err(|m| error(format!("{} {id}: {m}", Self::KIND)))?;
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        {
            return Err(error(format!(
                "id \"{id}\" must use only letters, digits, -, _ and ."
            )));
        }
        item.check()
            .map_err(|m| error(format!("{} {}: {m}", Self::KIND, item.id())))?;
        Ok(item)
    }
}

/// The text of a library item as something else holds it in memory (a
/// project's session its library files): what an item let go is read from
/// again ([`Library::light`]). The text never changes while it is held.
pub trait ItemText: Send + Sync {
    /// The text.
    fn text(&self) -> std::borrow::Cow<'_, str>;
}

/// An item: read, or let go and read again when first asked for.
struct Held<T> {
    item: std::sync::OnceLock<T>,
    /// The text `item` was read from, held elsewhere (none: the item is
    /// kept, it cannot be read again).
    text: Option<std::sync::Arc<dyn ItemText>>,
}

/// Items loaded from a library directory, by id. Each item is held once,
/// shared by the library's copies (2026-12-20: a copy costs its ids and
/// paths only).
///
/// A **light** library ([`Library::light`], 2026-12-21: the 1 556 types
/// of a country network took 0.4 GB as read) holds an item only from when
/// it is first asked for: [`Library::get`] and [`Library::iter`] read it
/// again from the very text it was read from before, held in memory by the
/// session, and always give the whole item. What asks for an item never
/// sees whether it was let go.
pub struct Library<T> {
    items: BTreeMap<String, std::sync::Arc<Held<T>>>,
    /// The file each item was read from.
    paths: BTreeMap<String, PathBuf>,
}

impl<T> Clone for Library<T> {
    fn clone(&self) -> Self {
        Self {
            items: self.items.clone(),
            paths: self.paths.clone(),
        }
    }
}

/// Its ids and files, and how many of its items are there (the items
/// themselves not written: a light library would read them all).
impl<T> fmt::Debug for Library<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let there = self.items.values().filter(|h| h.item.get().is_some());
        f.debug_struct("Library")
            .field("paths", &self.paths)
            .field("items", &self.items.len())
            .field("there", &there.count())
            .finish()
    }
}

impl<T> Default for Library<T> {
    fn default() -> Self {
        Self {
            items: BTreeMap::new(),
            paths: BTreeMap::new(),
        }
    }
}

impl<T: LibraryItem> Library<T> {
    /// Loads every `*.<extension>` file of a directory (not recursive), in
    /// name order; a missing directory gives an empty library. The files
    /// are read and parsed on every core (2026-12-19: 1.8 s for the 1 417
    /// types of a country network on one), then taken in name order: the
    /// same library, and the same first error.
    pub fn load_dir(dir: &Path) -> Result<Self, LibraryError>
    where
        T: Send,
    {
        Self::load_dir_held(dir, &|_| None)
    }

    /// [`Library::load_dir`], the texts of the files held elsewhere given
    /// by `held` (by file): an item whose file holds that very text can be
    /// let go and read again from it ([`Library::light`]); the others are
    /// kept whole.
    pub fn load_dir_held(
        dir: &Path,
        held: &(dyn Fn(&Path) -> Option<std::sync::Arc<dyn ItemText>> + Sync),
    ) -> Result<Self, LibraryError>
    where
        T: Send,
    {
        /// Fewer files than this: read on one core.
        const FEW: usize = 16;
        let mut library = Self::default();
        if !dir.exists() {
            return Ok(library);
        }
        let io = |path: &Path, e: std::io::Error| LibraryError {
            path: path.to_owned(),
            message: e.to_string(),
        };
        std::fs::read_dir(dir).map_err(|e| io(dir, e))?;
        let paths = ohl_core::files::files_with_extension(dir, T::EXTENSION);
        type Read<T> = (T, Option<std::sync::Arc<dyn ItemText>>);
        let read = |path: &PathBuf| -> Result<Read<T>, LibraryError> {
            let text = std::fs::read_to_string(path).map_err(|e| io(path, e))?;
            let held = held(path).filter(|h| h.text() == text);
            Ok((T::parse(path, &text)?, held))
        };
        let threads = ohl_core::parallel::count();
        let items: Vec<Result<Read<T>, LibraryError>> = if paths.len() < FEW || threads < 2 {
            paths.iter().map(read).collect()
        } else {
            ohl_core::parallel::map_by_parts(&paths, paths.len().div_ceil(threads), read)
        };
        for (path, item) in paths.iter().zip(items) {
            let (item, text) = item?;
            library.insert_held(path, item, text)?;
        }
        Ok(library)
    }

    /// Adds an item; duplicate ids are rejected.
    pub fn insert(&mut self, path: &Path, item: T) -> Result<(), LibraryError> {
        self.insert_held(path, item, None)
    }

    fn insert_held(
        &mut self,
        path: &Path,
        item: T,
        text: Option<std::sync::Arc<dyn ItemText>>,
    ) -> Result<(), LibraryError> {
        let id = item.id().to_owned();
        if self.items.contains_key(&id) {
            return Err(LibraryError {
                path: path.to_owned(),
                message: format!("duplicate {} id {id}", T::KIND),
            });
        }
        self.paths.insert(id.clone(), path.to_owned());
        let held = Held {
            item: item.into(),
            text,
        };
        self.items.insert(id, std::sync::Arc::new(held));
        Ok(())
    }

    /// This library with its items let go, each read again when first
    /// asked for from the text it was read from (those whose text nothing
    /// else holds are shared with this one, as in a copy). The same items
    /// whoever asks, to the last bit; this library and its copies keep
    /// theirs.
    pub fn light(&self) -> Self {
        let light = |h: &std::sync::Arc<Held<T>>| match &h.text {
            Some(text) => std::sync::Arc::new(Held {
                item: std::sync::OnceLock::new(),
                text: Some(text.clone()),
            }),
            None => h.clone(),
        };
        Self {
            items: self
                .items
                .iter()
                .map(|(id, h)| (id.clone(), light(h)))
                .collect(),
            paths: self.paths.clone(),
        }
    }

    /// Of the items that can be let go, how many are there (read), and how
    /// many there are.
    pub fn there(&self) -> (usize, usize) {
        let light = self.items.values().filter(|h| h.text.is_some());
        light.fold((0, 0), |(there, all), h| {
            (there + usize::from(h.item.get().is_some()), all + 1)
        })
    }

    /// Item `held` (id `id`): the one there, or read again from its text.
    /// Several threads asking at once: one reads it, the others wait for
    /// that item alone.
    ///
    /// Expected cost: nothing when there, else reading one item (about a
    /// millisecond for a lattice tower of some hundred members).
    fn item<'a>(&'a self, id: &str, held: &'a Held<T>) -> &'a T {
        held.item.get_or_init(|| {
            let text = held.text.as_ref().expect("an item let go has its text");
            let path = self.paths.get(id).map_or(Path::new(""), PathBuf::as_path);
            // (It was read from this very text before: it reads again.)
            T::parse(path, &text.text())
                .unwrap_or_else(|e| panic!("{} {id} read again: {e}", T::KIND))
        })
    }

    /// Reads every item let go, on every core (what goes through all of
    /// them next finds them there).
    pub fn read_every(&self)
    where
        T: Send + Sync,
    {
        let away: Vec<&String> = self
            .items
            .iter()
            .filter(|(_, h)| h.item.get().is_none())
            .map(|(id, _)| id)
            .collect();
        ohl_core::parallel::map_by_parts(&away, 8, |id| self.get(id).is_some());
    }

    /// The ids of its items, in their order (none read for it).
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.items.keys().map(String::as_str)
    }

    /// Whether it has an item `id` (not read for it).
    pub fn contains(&self, id: &str) -> bool {
        self.items.contains_key(id)
    }

    /// The file an item was read from (files it names are relative to
    /// its folder).
    pub fn path(&self, id: &str) -> Option<&Path> {
        self.paths.get(id).map(PathBuf::as_path)
    }

    /// Item by id, always whole (one let go is read again: [`Self::light`]).
    pub fn get(&self, id: &str) -> Option<&T> {
        self.items.get(id).map(|h| self.item(id, h))
    }

    /// All items, sorted by id, always whole (each one let go is read again
    /// when the iteration comes to it; [`Self::ids`] reads none).
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter().map(|(id, h)| self.item(id, h))
    }

    /// Number of items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the library is empty.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
