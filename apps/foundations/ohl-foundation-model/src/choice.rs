// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What was chosen in OHL-Foundations for a structure to stand on, in a file
//! beside the structure's (`….foundation-choice.toml`): the foundation and
//! the ground by the ids their files say, and whether the ground was
//! confirmed.
//!
//! For a structure of a line **the line stays the truth**: the file only
//! hands a choice over to OHL-Design, once. So it says what the line said
//! when the choice was made ([`Choice::instead_of`]): where the line says
//! something else by now, nobody overwrites it silently. For a structure on
//! its own the file is where the choice is kept.

use serde::{Deserialize, Serialize};

/// The `format` of the file.
pub const CHOICE_FILE_FORMAT: &str = "ohl-foundation-choice";

/// The version written, and the newest read.
pub const CHOICE_FILE_VERSION: u32 = 1;

/// A foundation and a ground, by id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandsOn {
    /// The `id` of the foundation type (none: not said).
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub foundation: Option<String>,
    /// The `id` of the ground (none: not said).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<String>,
    /// The ground was confirmed for this structure where it stands.
    #[serde(default)]
    pub confirmed: bool,
}

impl StandsOn {
    /// In words: "foundation pad-2.8, ground gravel (confirmed)".
    pub fn words(&self) -> String {
        let or_none = |id: &Option<String>| id.clone().unwrap_or_else(|| "none".into());
        let confirmed = match (&self.ground, self.confirmed) {
            (None, _) => "",
            (_, true) => " (confirmed)",
            (_, false) => " (not confirmed)",
        };
        format!(
            "foundation {}, ground {}{confirmed}",
            or_none(&self.foundation),
            or_none(&self.ground)
        )
    }
}

/// The file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    format: String,
    version: u32,
    /// The placed structure (empty: the structure on its own).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub structure: String,
    /// When it was made: milliseconds since 1970, UTC. The same choice made
    /// again is another file.
    pub made: u64,
    /// Where the structure stood when its ground was confirmed, in the
    /// line's coordinates, m (none: not known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 3]>,
    /// What was chosen.
    pub stands_on: StandsOn,
    /// What the line said then.
    #[serde(default)]
    pub instead_of: StandsOn,
}

impl Choice {
    /// `stands_on` chosen now for the placed structure `structure` (empty:
    /// on its own), where the line said `instead_of`.
    pub fn new(structure: &str, stands_on: StandsOn, instead_of: StandsOn) -> Self {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self {
            format: CHOICE_FILE_FORMAT.into(),
            version: CHOICE_FILE_VERSION,
            structure: structure.into(),
            made: since.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0)),
            at: None,
            stands_on,
            instead_of,
        }
    }

    /// The file's text.
    pub fn to_toml(&self) -> Result<String, String> {
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        Ok(format!(
            "# What the structure stands on, as chosen in OHL-Foundations.\n{text}"
        ))
    }

    /// Of a file's text.
    pub fn parse(text: &str) -> Result<Self, String> {
        checked_head(text, CHOICE_FILE_FORMAT)?;
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// The file `path` read (none: there is none).
    pub fn load(path: &std::path::Path) -> Result<Option<Self>, String> {
        let Some(text) = text_of(path)? else {
            return Ok(None);
        };
        Self::parse(&text)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The `format` of the file with choices for many structures.
pub const CHOICES_FILE_FORMAT: &str = "ohl-foundation-choices";

/// What was chosen for one of many structures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForOne {
    /// The placed structure.
    pub structure: String,
    /// As [`Choice::at`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 3]>,
    /// What was chosen.
    pub stands_on: StandsOn,
    /// What the line said then.
    #[serde(default)]
    pub instead_of: StandsOn,
}

/// Choices for several structures of a line, made at once and handed over to
/// OHL-Design in one file: one edit there. Each is taken or refused by itself,
/// as that of one structure is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choices {
    format: String,
    version: u32,
    /// As [`Choice::made`].
    pub made: u64,
    /// The structures, each once.
    pub choice: Vec<ForOne>,
}

impl Choices {
    /// `all`, chosen now.
    pub fn new(all: Vec<ForOne>) -> Self {
        Self {
            format: CHOICES_FILE_FORMAT.into(),
            version: CHOICE_FILE_VERSION,
            made: Choice::new("", StandsOn::default(), StandsOn::default()).made,
            choice: all,
        }
    }

    /// Each as the choice for one structure.
    pub fn each(&self) -> impl Iterator<Item = Choice> {
        self.choice.iter().map(|c| Choice {
            made: self.made,
            at: c.at,
            ..Choice::new(&c.structure, c.stands_on.clone(), c.instead_of.clone())
        })
    }

    /// The file's text.
    pub fn to_toml(&self) -> Result<String, String> {
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        Ok(format!(
            "# What structures of a line stand on, as chosen in OHL-Foundations.\n{text}"
        ))
    }

    /// The file `path` read (none: there is none).
    pub fn load(path: &std::path::Path) -> Result<Option<Self>, String> {
        let Some(text) = text_of(path)? else {
            return Ok(None);
        };
        let read = checked_head(&text, CHOICES_FILE_FORMAT)
            .and_then(|()| toml::from_str(&text).map_err(|e| e.to_string()));
        read.map(Some)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The text of the file `path` (none: there is none).
fn text_of(path: &std::path::Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Whether `text` is of the format `format` and of a version read here.
fn checked_head(text: &str, format: &str) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Head {
        #[serde(default)]
        format: String,
        #[serde(default)]
        version: u32,
    }
    let h: Head = toml::from_str(text).map_err(|e| e.to_string())?;
    if h.format != format {
        return Err(format!("format {:?}, not {format:?}", h.format));
    }
    if h.version == 0 || h.version > CHOICE_FILE_VERSION {
        return Err(format!(
            "version {}: this program reads up to {CHOICE_FILE_VERSION}",
            h.version
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(confirmed: bool) -> StandsOn {
        StandsOn {
            foundation: Some("pad-2.8".into()),
            ground: Some("gravel".into()),
            confirmed,
        }
    }

    #[test]
    fn written_and_read_it_says_the_same() {
        let mut c = Choice::new("T2", pad(true), StandsOn::default());
        c.at = Some([2_600_030.0, 1_200_040.5, 480.0]);
        assert!(c.made > 1_700_000_000_000);
        let text = c.to_toml().unwrap();
        assert_eq!(Choice::parse(&text), Ok(c));
        let own = Choice::new("", pad(false), StandsOn::default());
        assert_eq!(Choice::parse(&own.to_toml().unwrap()), Ok(own));
        assert_eq!(
            pad(false).words(),
            "foundation pad-2.8, ground gravel (not confirmed)"
        );
    }

    #[test]
    fn those_for_many_are_each_one() {
        let one = |id: &str, on: StandsOn| ForOne {
            structure: id.into(),
            at: on.confirmed.then_some([1.0, 2.0, 3.0]),
            stands_on: on,
            instead_of: pad(false),
        };
        let all = Choices::new(vec![one("T2", pad(true)), one("T3", StandsOn::default())]);
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-choices-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("L.choices.toml");
        assert_eq!(Choices::load(&path), Ok(None));
        std::fs::write(&path, all.to_toml().unwrap()).unwrap();
        assert_eq!(Choices::load(&path).unwrap().unwrap(), all);
        let each: Vec<Choice> = all.each().collect();
        assert_eq!((each.len(), each[0].structure.as_str()), (2, "T2"));
        assert_eq!(each[0].at, Some([1.0, 2.0, 3.0]));
        assert_eq!((&each[0].stands_on, each[0].made), (&pad(true), all.made));
        assert_eq!(each[1].instead_of, pad(false));
        // The file for one structure is another one, and each says so.
        std::fs::write(&path, each[0].to_toml().unwrap()).unwrap();
        assert!(Choices::load(&path).unwrap_err().contains("format"));
        assert!(Choice::parse(&all.to_toml().unwrap()).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn another_file_or_a_newer_one_is_refused() {
        let text = Choice::new("T2", pad(true), pad(false)).to_toml().unwrap();
        let newer = text.replace("version = 1", "version = 2");
        assert!(Choice::parse(&newer).unwrap_err().contains("reads up to 1"));
        assert!(
            Choice::parse("id = \"pad\"")
                .unwrap_err()
                .contains("format")
        );
        assert!(Choice::parse(&format!("{text}more = 1\n")).is_err());
    }
}
