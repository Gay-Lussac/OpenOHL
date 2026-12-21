// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Kept details** (2026-12-21): a copy ([`Clip`]) kept as a file, to be
//! used again in this structure or another. One file per detail,
//! `Details/<name>.ohlkd` beside the structures: the copy's text as the
//! clipboard has it, with four fields of its own after the copy's header —
//! `name`, `description`, `tags` and `kept` (the date). Nothing kept counts
//! as passing where it is used: it is checked there like any other detail.

use toml_edit::DocumentMut;

use crate::clip::{Clip, What};

/// The files' extension.
pub const KEPT_EXTENSION: &str = "ohlkd";

/// The folder beside the structures they are kept in.
pub const KEPT_FOLDER: &str = "Details";

/// The folder of the examples shipped with the program, from its root.
pub const SHIPPED_FOLDER: &str = "libraries/details";

/// The fields of its own.
const FIELDS: [&str; 4] = ["name", "description", "tags", "kept"];

/// A detail kept.
#[derive(Debug, Clone)]
pub struct Kept {
    /// Its name, and the file's.
    pub name: String,
    /// What it is, in a few words.
    pub description: String,
    /// Words to find it by.
    pub tags: Vec<String>,
    /// When it was kept (YYYY-MM-DD).
    pub kept: String,
    /// The copy.
    pub clip: Clip,
}

impl Kept {
    /// As written in its file.
    pub fn text(&self) -> String {
        let clip = self.clip.text();
        let mut own = format!(
            "name = {}\ndescription = {}\ntags = {}\nkept = {}\n",
            toml_edit::Value::from(self.name.as_str()),
            toml_edit::Value::from(self.description.as_str()),
            toml_edit::Value::Array(self.tags.iter().map(String::as_str).collect()),
            toml_edit::Value::from(self.kept.as_str()),
        );
        // After the copy's header values, before its tables.
        match clip.find("\n[") {
            Some(k) => {
                own.insert(0, '\n');
                let (a, b) = clip.split_at(k + 1);
                format!("{a}{own}{b}")
            }
            None => format!("{clip}{own}"),
        }
    }

    /// Read from its file's text. Err: why it does not read (a field it does
    /// not know is named).
    pub fn read(text: &str) -> Result<Self, String> {
        let mut doc: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
        let word = |doc: &DocumentMut, k: &str| -> Result<String, String> {
            match doc.get(k) {
                None => Ok(String::new()),
                Some(v) => v
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("{k}: a text is wanted")),
            }
        };
        let name = word(&doc, "name")?;
        if name.trim().is_empty() {
            return Err("name: a kept detail has a name".to_owned());
        }
        let description = word(&doc, "description")?;
        let kept = word(&doc, "kept")?;
        let tags = match doc.get("tags") {
            None => Vec::new(),
            Some(v) => v
                .as_array()
                .ok_or("tags: a list of words is wanted")?
                .iter()
                .map(|t| {
                    t.as_str()
                        .map(str::to_owned)
                        .ok_or("tags: words are wanted")
                })
                .collect::<Result<_, _>>()?,
        };
        for k in FIELDS {
            doc.remove(k);
        }
        let clip = Clip::read(&doc.to_string()).map_err(|e| {
            e.replace("The copy on the clipboard", "The kept detail")
                .replace("The clipboard holds", "The file holds")
        })?;
        Ok(Self {
            name,
            description,
            tags,
            kept,
            clip,
        })
    }

    /// What it holds, in words: "a joint's detail", "a part: 12 members…".
    pub fn kind(&self) -> String {
        match self.clip.what {
            What::Joint => "a joint's detail".to_owned(),
            What::Part => format!("a part: {}", self.clip.of),
            _ => self.clip.words(),
        }
    }

    /// Whether `words` (lower case, each) are all in its name, description,
    /// tags or kind.
    pub fn matches(&self, words: &str) -> bool {
        let all = format!(
            "{} {} {} {}",
            self.name,
            self.description,
            self.tags.join(" "),
            self.kind()
        )
        .to_lowercase();
        words
            .to_lowercase()
            .split_whitespace()
            .all(|w| all.contains(w))
    }
}

/// A file name of its own for `name`: what a file name may not hold
/// replaced.
pub fn file_name(name: &str) -> String {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    format!("{clean}.{KEPT_EXTENSION}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "id = \"S\"\nname = \"s\"\nkind = \"lattice\"\nversion = 7\n\
        [[node]]\nid = \"A\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n\
        [[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"3 m\"]\n\
        [[member]]\nid = \"M\"\nnodes = [\"A\", \"B\"]\n";

    /// Written and read again it is the same; a field it does not know is
    /// named.
    #[test]
    fn a_kept_detail_reads_as_written_and_names_a_typo() {
        let doc: DocumentMut = S.parse().unwrap();
        let t = ohl_structures::LibraryItem::parse(std::path::Path::new("s.ohls"), S).unwrap();
        let clip = crate::clip::copy_member(&doc, &t, "M").unwrap();
        let k = Kept {
            name: "A \"leg\"".into(),
            description: "one member".into(),
            tags: vec!["leg".into(), "example".into()],
            kept: "2026-12-21".into(),
            clip,
        };
        let text = k.text();
        let again = Kept::read(&text).unwrap();
        assert_eq!(
            (&again.name, &again.tags, &again.kept),
            (&k.name, &k.tags, &k.kept)
        );
        assert_eq!(
            again.clip.text().replace("\n\n", "\n"),
            k.clip.text().replace("\n\n", "\n")
        );
        assert!(again.matches("LEG one"));
        assert!(!again.matches("arm"));
        let typo = text.replace("kept = ", "typo_key = 1\nkept = ");
        let e = Kept::read(&typo).unwrap_err();
        assert!(e.contains("typo_key"), "{e}");
        let nameless: String = text
            .lines()
            .filter(|l| !l.starts_with("name = "))
            .map(|l| format!("{l}\n"))
            .collect();
        assert!(Kept::read(&nameless).is_err());
        assert_eq!(file_name("arm / tip"), "arm - tip.ohlkd");
    }
}
