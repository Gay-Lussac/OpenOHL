// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Files of foundations and grounds found by the `id` they say, as a
//! structure of a line names them (`ohl_line::StructureFoundation`) — not by
//! their file names. **None is taken where none or more than one says the
//! id**: which of two is meant nobody knows, so it is said and left open.

use std::fmt;

/// What a file says of itself, read without looking at the rest: a file that
/// cannot be calculated yet has an id too.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Named {
    /// Its `id`.
    pub id: String,
    /// Its `name` (empty: none).
    pub name: String,
}

impl Named {
    /// Of a file's text (none: not TOML, or without an id).
    pub fn read(text: &str) -> Option<Self> {
        let t: toml::Table = toml::from_str(text).ok()?;
        let word = |key: &str| Some(t.get(key)?.as_str()?.trim().to_owned());
        Some(Self {
            id: word("id").filter(|id| !id.is_empty())?,
            name: word("name").unwrap_or_default(),
        })
    }
}

/// Why no file is taken for an id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotTaken {
    /// No file says it.
    Missing,
    /// More than one says it: their names.
    Several(Vec<String>),
}

impl NotTaken {
    /// It in words, of the `what` ("foundation") with the id `id`.
    pub fn words(&self, what: &str, id: &str) -> String {
        match self {
            Self::Missing => format!("no file of the project says it is {what} {id}: none taken"),
            Self::Several(files) => format!(
                "{} files say they are {what} {id} ({}): none taken, one has to get another id",
                files.len(),
                files.join(", ")
            ),
        }
    }
}

impl fmt::Display for NotTaken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("missing"),
            Self::Several(files) => write!(f, "in {} files", files.len()),
        }
    }
}

/// The one of `files` (file name, what it says, anything) that says the id
/// `id`.
pub fn the_one<'a, T>(
    files: impl IntoIterator<Item = (&'a str, &'a Named, T)>,
    id: &str,
) -> Result<T, NotTaken> {
    let mut found: Vec<(&str, T)> = (files.into_iter())
        .filter(|(_, n, _)| n.id == id)
        .map(|(file, _, x)| (file, x))
        .collect();
    match found.len() {
        0 => Err(NotTaken::Missing),
        1 => Ok(found.remove(0).1),
        _ => Err(NotTaken::Several(
            found.into_iter().map(|(f, _)| f.to_owned()).collect(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_file_is_taken_none_and_two_are_said() {
        let named = |id: &str| Named {
            id: id.into(),
            name: String::new(),
        };
        let (a, b, c) = (named("pad-1"), named("pad-2"), named("pad-2"));
        let files = [("a.ohlfo", &a, 1), ("b.ohlfo", &b, 2), ("c.ohlfo", &c, 3)];
        assert_eq!(the_one(files, "pad-1"), Ok(1));
        let none = the_one(files, "pad-3").unwrap_err();
        assert_eq!(none, NotTaken::Missing);
        assert!(none.words("foundation", "pad-3").contains("none taken"));
        let two = the_one(files, "pad-2").unwrap_err();
        let words = two.words("foundation", "pad-2");
        assert!(words.contains("2 files") && words.contains("b.ohlfo, c.ohlfo"));
    }

    #[test]
    fn a_file_says_its_id_before_it_can_be_calculated() {
        let n = Named::read("id = \"BH-3\"\nname = \"Borehole 3\"\n").unwrap();
        assert_eq!((n.id.as_str(), n.name.as_str()), ("BH-3", "Borehole 3"));
        for none in ["", "id = \"\"", "id = 3", "not toml ["] {
            assert_eq!(Named::read(none), None, "{none}");
        }
    }
}
