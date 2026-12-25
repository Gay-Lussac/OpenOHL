// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The project's notes (roadmap O34, decided 2026-12-25): a text of the
//! user's own printed on the first page of a report — the client, the
//! basis of the design, what a reader has to know. A project keeps one per
//! line, a library file of kind [`KIND`] with the "library" right; a single
//! line file reads the one beside it ([`beside`]). No calculation reads it.
//!
//! The file (`.ohlnotes`) is TOML: `format = "ohl-project-notes"`,
//! `version = 1`, `text`. The text changed on two branches is a conflict to
//! settle, never one side dropped in silence.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The library kind a project keeps them under.
pub const KIND: &str = "project-notes";
/// The extension of the file.
pub const EXTENSION: &str = "ohlnotes";
/// The file's name in a project: one per line.
pub const FILE: &str = "notes.ohlnotes";
/// The version of the format written.
pub const VERSION: u32 = 1;

const FORMAT: &str = "ohl-project-notes";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Notes {
    format: String,
    version: u32,
    text: String,
}

/// The notes in the text of file `name`; why it does not read.
pub fn parse(name: &str, file: &str) -> Result<String, String> {
    // The version first: a newer file may hold fields not known here.
    #[derive(Deserialize)]
    struct Head {
        format: Option<String>,
        version: Option<u32>,
    }
    let bad = |e: String| format!("the project's notes ({name}): {e}");
    let head: Head = toml::from_str(file).map_err(|e| bad(e.to_string()))?;
    if head.format.as_deref() != Some(FORMAT) {
        return Err(bad(format!("format = \"{FORMAT}\" missing")));
    }
    if head.version.is_some_and(|v| v > VERSION) {
        return Err(bad(format!(
            "version {}: made by a newer OpenOHL (this one reads up to {VERSION})",
            head.version.unwrap_or_default()
        )));
    }
    let n: Notes = toml::from_str(file).map_err(|e| bad(e.to_string()))?;
    Ok(n.text)
}

/// The file holding `text` (spaces at its end and at the ends of its lines
/// taken off).
pub fn write(text: &str) -> String {
    let lines: Vec<&str> = text.trim_end().lines().map(str::trim_end).collect();
    toml::to_string_pretty(&Notes {
        format: FORMAT.into(),
        version: VERSION,
        text: lines.join("\n"),
    })
    .expect("two texts and a number")
}

/// Where the notes of a single line file are: beside it, under its name
/// (`example.ohl.json`: `example.ohlnotes`).
pub fn beside(line: &Path) -> PathBuf {
    let name = line
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let stem = name
        .strip_suffix(".ohl.json")
        .or_else(|| name.rsplit_once('.').map(|(s, _)| s))
        .unwrap_or(&name);
    line.with_file_name(format!("{stem}.{EXTENSION}"))
}

/// The notes in file `path`; empty when there is none.
pub fn read(path: &Path) -> Result<String, String> {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&name, &text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("the project's notes ({name}): {e}")),
    }
}

/// The notes among a project line's files of kind [`KIND`] (name, text);
/// empty when there is none.
pub fn of_files(files: &[(String, String)]) -> Result<String, String> {
    match files.iter().find(|f| f.0 == FILE) {
        Some((name, text)) => parse(name, text),
        None => Ok(String::new()),
    }
}

#[cfg(test)]
mod tests {
    use ohl_session::Session;
    use ohl_session::versions::{Choices, Side};

    use super::*;

    fn project(name: &str) -> (PathBuf, Session) {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-notes-{}-{name}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("p.ohl");
        let mut s = Session::open(&file).unwrap();
        s.import(&crate::tests::example().0, "ana").unwrap();
        (file, s)
    }

    fn put(s: &mut Session, text: &str) {
        s.put_library_file("ana", KIND, FILE, &write(text)).unwrap();
    }

    fn notes(s: &Session) -> String {
        of_files(&s.library_files(KIND).unwrap()).unwrap()
    }

    #[test]
    fn a_text_is_written_and_read_as_it_is() {
        let text = "Client: Example Ltd.\n\n- ice: zone 2, \"see\" the criteria\n- 100 % \\ <b>";
        for text in [
            text,
            "one line",
            "",
            "ends in \"\"\"",
            "Höhe über Meer, ≥ 7 m",
        ] {
            assert_eq!(parse("x", &write(text)).unwrap(), text);
        }
        assert_eq!(parse("x", &write("a  \nb\n\n")).unwrap(), "a\nb");
        let newer = write("x").replace("version = 1", "version = 2\nclient = \"y\"");
        assert!(parse("x", &newer).unwrap_err().contains("newer OpenOHL"));
        assert!(parse("x", "text = \"a\"").is_err());
        let typo = write("x").replace("text =", "texts =");
        assert!(parse("x", &typo).is_err());
        assert_eq!(
            beside(Path::new("/a/line.ohl.json")),
            Path::new("/a/line.ohlnotes")
        );
        assert_eq!(beside(Path::new("l.xml")), Path::new("l.ohlnotes"));
        assert_eq!(read(Path::new("/no/such.ohlnotes")).unwrap(), "");
    }

    /// Notes changed on two branches: a conflict on the one file, settled
    /// to either side, with no text lost before it is.
    #[test]
    fn two_branches_meet_as_a_conflict_that_can_be_settled() {
        for (side, want) in [("theirs", "their basis"), ("ours", "our basis")] {
            let (_, mut s) = project(&format!("branches-{side}"));
            put(&mut s, "the basis");
            s.commit("ana", "with notes").unwrap();
            s.create_branch("ana", "alt", None).unwrap();
            s.checkout("ana", "alt").unwrap();
            put(&mut s, "their basis");
            s.commit("ana", "theirs").unwrap();
            s.checkout("ana", "main").unwrap();
            put(&mut s, "our basis");
            s.commit("ana", "ours").unwrap();
            let plan = s.merge_plan("alt", &Choices::new()).unwrap();
            let keys: Vec<&str> = plan.conflicts.iter().map(|c| c.key.as_str()).collect();
            assert_eq!(keys, [format!("library:{KIND}/{FILE}")]);
            assert!(s.merge("ana", "alt", None, &Choices::new()).is_err());
            assert_eq!(notes(&s), "our basis", "not merged: nothing changed");
            let choices = Choices::from([(keys[0].to_owned(), Side::parse(side).unwrap())]);
            s.merge("ana", "alt", None, &choices).unwrap();
            assert_eq!(notes(&s), want);
        }
        // Changed on one branch only: taken, no conflict.
        let (_, mut s) = project("one-branch");
        s.create_branch("ana", "alt", None).unwrap();
        s.checkout("ana", "alt").unwrap();
        put(&mut s, "theirs alone");
        s.commit("ana", "theirs").unwrap();
        s.checkout("ana", "main").unwrap();
        s.merge("ana", "alt", None, &Choices::new()).unwrap();
        assert_eq!(notes(&s), "theirs alone");
    }

    #[test]
    fn one_undo_brings_the_notes_before_back() {
        let (_, mut s) = project("undo");
        let line = s.export();
        put(&mut s, "first");
        put(&mut s, "second");
        s.undo("ana").unwrap();
        assert_eq!(notes(&s), "first");
        s.undo("ana").unwrap();
        assert_eq!(notes(&s), "");
        s.redo("ana").unwrap();
        assert_eq!(notes(&s), "first");
        // (Nothing of the line is in it.)
        assert_eq!(s.export(), line);
    }

    /// A program that does not know the kind opens the project, changes the
    /// line, commits, branches and closes it: the notes are there after.
    /// (Such a program asks for the kinds it knows; the project keeps every
    /// library object whatever its kind.)
    #[test]
    fn a_program_that_does_not_know_them_does_not_lose_them() {
        let (file, mut s) = project("older");
        put(&mut s, "kept");
        // A kind this program does not know either stands for the notes in
        // an older one.
        s.put_library_file("ana", "kind-of-later", "x.later", "a = 1\n")
            .unwrap();
        s.commit("ana", "with both").unwrap();
        drop(s);
        let mut s = Session::open(&file).unwrap();
        let mut t = s.line().structures[0].clone();
        t.position[0] += 1.0;
        s.apply(
            "ana",
            ohl_session::Command::Put {
                kind: ohl_session::Kind::Structure,
                id: t.id.clone(),
                value: serde_json::to_value(&t).unwrap(),
                ord: None,
            },
        )
        .unwrap();
        s.commit("ana", "a structure moved").unwrap();
        s.create_branch("ana", "alt", None).unwrap();
        s.checkout("ana", "alt").unwrap();
        s.checkout("ana", "main").unwrap();
        drop(s);
        let s = Session::open(&file).unwrap();
        assert_eq!(notes(&s), "kept");
        assert_eq!(s.library_files("kind-of-later").unwrap()[0].1, "a = 1\n");
    }
}
