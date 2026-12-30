// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Every note NOT ON THE SAFE SIDE or NOT CHECKED of the programs has a
//! category and a short line of its own (`ohl_document::notes`), and every
//! other note a short line: read from the texts in the sources, since most are
//! made only in rare cases.

use std::path::{Path, PathBuf};

use ohl_document::is_warning;
use ohl_document::notes::{About, Category, SHORT, Weight, category, short};

/// The Rust files below `dir`, tests and measurements left out.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(dir) else {
        return;
    };
    for path in all.filter_map(|e| e.ok().map(|e| e.path())) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if !["tests", "target", "benches"].contains(&name.as_str()) {
                sources(&path, out);
            }
        } else if name.ends_with(".rs")
            && !["tests.rs", "test.rs", "bench.rs", "shots.rs"]
                .iter()
                .any(|e| name.ends_with(e))
        {
            out.push(path);
        }
    }
}

/// Whether a text after the code `before` is put among the notes of a result:
/// `notes.push(format!(`, `notes.extend([`, `warnings.push(`.
fn to_the_notes(before: &str) -> bool {
    let from = before.rfind([';', '{', '}']).map_or(0, |k| k + 1);
    let code: String = (before[from..].chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    ["notes.push(", "notes.extend(", "warnings.push("]
        .iter()
        .filter_map(|p| code.rfind(p).map(|k| &code[k + p.len()..]))
        .any(|rest| ["", "format!(", "[format!(", "["].contains(&rest))
}

/// The string literals of `text`, comments and the tests at its end left out,
/// each with whether it is put among the notes of a result.
fn literals(text: &str) -> Vec<(String, bool)> {
    let end = (text.match_indices("#[cfg(test)]\n"))
        .map(|(k, _)| k)
        .find(|k| {
            let next = text[*k + 13..].lines().next().unwrap_or_default();
            next.contains("mod ") && next.ends_with('{')
        })
        .unwrap_or(text.len());
    let c: Vec<char> = text[..end].chars().collect();
    let mut out = Vec::new();
    // The code before a text, without comments and other texts.
    let mut code = String::new();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '\'' if c.get(i + 1) == Some(&'\\') => i += 4,
            '\'' if c.get(i + 2) == Some(&'\'') => i += 3,
            'r' if c.get(i + 1) == Some(&'#') && c.get(i + 2) == Some(&'"') => {
                let from = i + 3;
                i = from;
                while i + 1 < c.len() && !(c[i] == '"' && c[i + 1] == '#') {
                    i += 1;
                }
                out.push((c[from..i].iter().collect(), to_the_notes(&code)));
                code.push('"');
                i += 2;
            }
            '"' => {
                let mut s = String::new();
                i += 1;
                while i < c.len() && c[i] != '"' {
                    if c[i] != '\\' {
                        s.push(c[i]);
                        i += 1;
                        continue;
                    }
                    match c.get(i + 1) {
                        Some('\n') => {
                            i += 2;
                            while c.get(i).is_some_and(|c| c.is_whitespace()) {
                                i += 1;
                            }
                            continue;
                        }
                        Some('n') => s.push('\n'),
                        Some(c) => s.push(*c),
                        None => {}
                    }
                    i += 2;
                }
                out.push((s, to_the_notes(&code)));
                code.push('"');
                i += 1;
            }
            a => {
                code.push(a);
                i += 1;
            }
        }
    }
    out
}

/// `text` with a word in each place a value is written.
fn filled(text: &str) -> String {
    let marks = [
        ("{NOT_SAFE}", ohl_document::NOT_SAFE),
        ("{NOT_CHECKED}", ohl_document::NOT_CHECKED),
        ("{NOT_ALL_CHECKED}", ohl_document::NOT_ALL_CHECKED),
    ];
    let mut t = text.replace("{{", "").replace("}}", "");
    for (a, b) in marks {
        t = t.replace(a, b);
    }
    let mut out = String::new();
    let mut rest = t.as_str();
    while let Some(k) = rest.find('{') {
        out.push_str(&rest[..k]);
        let e = rest[k..].find('}').map_or(rest.len(), |e| k + e + 1);
        let word = out.ends_with(|c: char| c.is_alphabetic());
        let what = &rest[k + 1..e.saturating_sub(1).max(k + 1)];
        out.push_str(match what {
            _ if word => "",
            w if w.contains(":.") => "12.5",
            "n" | "count" => "3",
            _ => "S12",
        });
        rest = &rest[e..];
    }
    out + rest
}

/// Texts that hold the words and are no notes of a result: explanations of a
/// setting, and lines that only count the notes.
const NO_NOTES: [&str; 19] = [
    "The swing band holds still air, the full blowouts",
    "On an offline working set's file, a tower of your working set",
    "For looking, not a clearance",
    "not all checked (NOT ON THE SAFE SIDE: hover why)",
    "the usage table's last column says why",
    "Not checked: ",
    "NOT ON THE SAFE SIDE, nothing else open",
    "NOT ON THE SAFE SIDE by their methods alone",
    "S12 NOT ON THE SAFE SIDE",
    "Nothing is left open",
    "What keeps it from passing",
    "<p class=",
    "see the whole text",
    "The longest a bar is in one piece",
    "NOT ON THE SAFE SIDE or not checked in the results",
    "NOT ON THE SAFE SIDE with these methods",
    "the search is not finished; the lowest found so far",
    "a line case without its other side",
    "yes: where a light one-bolt end",
];

/// The notes of the crates below `folder`: where, and the text.
fn notes(folder: &str) -> Vec<(String, String, Weight)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    sources(&root.join(folder), &mut files);
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let name = f.strip_prefix(&root).unwrap().display().to_string();
        for (l, of_a_result) in literals(&text) {
            let l = filled(&l);
            let words = l.split_whitespace().count();
            // (The marks alone, and what counts them: "2 notes … below".)
            let none = NO_NOTES.iter().any(|t| l.contains(t));
            if none || name.starts_with("crates/ohl-document/") {
                continue;
            }
            if is_warning(&l) && words > 8 {
                out.push((name.clone(), l, Weight::Red));
            } else if of_a_result && words > 3 {
                out.push((name.clone(), l, Weight::Plain));
            }
        }
    }
    out
}

/// The programs.
const FOLDERS: [&str; 2] = ["crates", "apps"];

#[test]
fn every_note_has_a_category_and_a_short_line() {
    let show = std::env::var_os("OHL_SHOW_NOTES").is_some();
    let mut bad = Vec::new();
    let mut n = 0;
    for (at, note, weight) in FOLDERS.iter().flat_map(|f| notes(f)) {
        n += 1;
        let c = category(&note, weight);
        let s = short(&note);
        // (Put together of texts that are read where they are made.)
        if !s.replace("S12", "").contains(char::is_alphabetic) || s == "Model: S12" {
            continue;
        }
        if show {
            println!("{:<44}| {s}\t{at}\t{}", c.title(), note.replace('\n', " "));
        }
        let why = match () {
            () if c == Category::NotSafe(About::Other) => "no category",
            () if s.chars().count() < 12 => "too short",
            () if s.chars().count() > SHORT || s.ends_with('…') => "too long",
            () => continue,
        };
        bad.push(format!("{why}: {at}: {note}\n    → {s}"));
    }
    assert!(n > 600, "{n} notes read");
    assert!(
        bad.is_empty(),
        "{} of {n}, to be given a row in ohl_document::notes::KNOWN or other words:\n{}",
        bad.len(),
        bad.join("\n")
    );
}
