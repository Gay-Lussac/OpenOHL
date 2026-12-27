// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The marks of Markdown in the notes of the programs, taken out where a
//! page is printed: a field of a file (`` `[footing.fill]` ``), a command
//! (`` `ohl zones` ``), the name of a control (`*The feet give*`) stand on
//! paper as plain words. The notes themselves keep them.
//!
//! **What somebody typed stays as typed.** Names stand in the middle of
//! notes, so the page is told what was typed ([`Typed`]): a mark that is in
//! such a text is never taken out, nor is one of the program's that cannot
//! be told from it. What has another form than the programs' own marks (a
//! name in capitals between backticks, `2*3*4`) stays too.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt::Debug;

const MARKS: [char; 2] = ['`', '*'];

/// The texts somebody typed that have a mark in them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Typed(BTreeSet<String>);

impl Typed {
    /// Every text within `value` (a name, a whole foundation, loads).
    ///
    /// Expected cost: `value` written once as text.
    pub fn add(&mut self, value: &(impl Debug + ?Sized)) {
        self.scan(&format!("{value:?}"));
    }

    /// Every text of a file (TOML, JSON) with `text`, but its comments.
    pub fn add_file(&mut self, text: &str) {
        for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
            self.scan(line);
        }
    }

    /// The pieces of `text` between quotes and escaped characters.
    fn scan(&mut self, text: &str) {
        if !text.contains(MARKS) {
            return;
        }
        let mut piece = String::new();
        let mut chars = text.chars();
        loop {
            let c = chars.next();
            match c {
                Some(c) if !matches!(c, '"' | '\'' | '\\' | '\n' | '\r') => piece.push(c),
                _ => {
                    if piece.contains(MARKS) {
                        self.0.insert(piece.clone());
                    }
                    piece.clear();
                    if c.is_none() {
                        return;
                    }
                    // (An escaped character: \n, \", \u{301}.)
                    if c == Some('\\')
                        && chars.next() == Some('u')
                        && chars.as_str().starts_with('{')
                    {
                        chars.by_ref().find(|c| *c == '}');
                    }
                }
            }
        }
    }

    /// Whether the mark at byte `at` of `text` is in one of them.
    fn holds(&self, text: &str, at: usize) -> bool {
        (self.0.iter()).any(|t| {
            text.match_indices(t.as_str())
                .any(|(k, _)| (k..k + t.len()).contains(&at))
        })
    }
}

/// Whether `inside`, between two marks `mark`, is what the programs mark: a
/// field or a command in small letters, a control's name in words.
fn ours(mark: char, inside: &str) -> bool {
    let (Some(first), Some(last)) = (inside.chars().next(), inside.chars().last()) else {
        return false;
    };
    if last == ' ' {
        return false;
    }
    match mark {
        '`' => {
            (first.is_ascii_lowercase() || first == '[')
                && inside
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.[]=\"- ".contains(c))
        }
        _ => {
            first.is_ascii_uppercase()
                && inside
                    .chars()
                    .all(|c| c.is_alphabetic() || " ,›…-".contains(c))
        }
    }
}

/// `text` without the programs' marks; those in what was `typed` stay.
pub fn without_marks<'a>(text: &'a str, typed: &Typed) -> Cow<'a, str> {
    if !text.contains(MARKS) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let (mut from, mut at) = (0, 0);
    while let Some(k) = text[at..].find(MARKS).map(|k| at + k) {
        let mark = text[k..].chars().next().expect("found");
        let end = text[k + 1..].find(mark).map(|e| k + 1 + e);
        let pair = end.filter(|e| {
            let beside = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == mark);
            ours(mark, &text[k + 1..*e])
                && beside(text[..k].chars().next_back())
                && beside(text[e + 1..].chars().next())
                && !typed.holds(text, k)
                && !typed.holds(text, *e)
        });
        match pair {
            Some(e) => {
                out.push_str(&text[from..k]);
                out.push_str(&text[k + 1..e]);
                (from, at) = (e + 1, e + 1);
            }
            None => at = k + 1,
        }
    }
    if from == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[from..]);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Block, Column, Document, Table};

    #[test]
    fn the_programs_marks_are_taken_out() {
        let none = Typed::default();
        let of = |t: &str| without_marks(t, &none).into_owned();
        assert_eq!(
            of("not given (`[footing.fill]`); so"),
            "not given ([footing.fill]); so"
        );
        assert_eq!(
            of("below `dug_away_to`: `head = \"fixed\"`"),
            "below dug_away_to: head = \"fixed\""
        );
        assert_eq!(
            of("as `ohl zones` lists (*The feet give*), or"),
            "as ohl zones lists (The feet give), or"
        );
        assert_eq!(of("`a` or `b`"), "a or b");
        // Another form than theirs: as it is.
        for t in [
            "2*3*4",
            "2 * 3 * 4",
            "a*B*c",
            "`",
            "``",
            "* one",
            "pad `A 1`",
            "b`slope`",
            "`two \nlines`",
            "** x **",
        ] {
            assert_eq!(of(t), t);
            assert!(matches!(without_marks(t, &none), Cow::Borrowed(_)));
        }
    }

    /// A user's own marks stay, wherever their text stands in a note, and
    /// the program's beside them go.
    #[test]
    fn what_somebody_typed_stays_as_typed() {
        #[derive(Debug)]
        #[allow(dead_code)]
        struct Ground {
            name: &'static str,
            layers: Vec<&'static str>,
        }
        let mut typed = Typed::default();
        typed.add(&Ground {
            name: "clay `slope`",
            layers: vec!["the \"*Old* fill\"", "e\u{301} `wet`", "plain"],
        });
        typed.add_file("# `points` and `surface`\nname = '`till`' # said\nother = \"x\"");
        let note = "layer 2 (`till`) of ground clay `slope`: `slope` not given; the \"*Old* fill\"";
        let want = "layer 2 (`till`) of ground clay `slope`: slope not given; the \"*Old* fill\"";
        assert_eq!(without_marks(note, &typed), want);
        assert_eq!(without_marks("e\u{301} `wet`", &typed), "e\u{301} `wet`");
        // (A file's comments are not names.)
        assert_eq!(without_marks("give `points`", &typed), "give points");
        // A name that is a field between marks and nothing else: the
        // program's own cannot be told from it, so both stay.
        assert_eq!(
            without_marks("`till` not given", &typed),
            "`till` not given"
        );
    }

    #[test]
    fn a_document_loses_them_in_its_words_and_not_in_what_is_quoted() {
        let mut d = Document::new("Report", "Line `x`", "2026-12-27");
        d.h2("Of `points`");
        d.para("give `points`");
        d.note("see *The feet give*");
        d.list(vec!["the pile `p`: `points`".into()]);
        d.blocks.push(Block::Pre("`points`".into()));
        let mut t = Table::new(vec![Column::text("Of"), Column::num("n")]);
        t.caption = "`points`".into();
        t.row(vec!["`points`".into(), "1".into()]);
        d.table(t);
        d.take_marks_out(|| {
            let mut typed = Typed::default();
            typed.add("pile `p`");
            typed
        });
        let h = d.html();
        assert!(h.contains("Line `x`"));
        assert!(h.contains("<h2>Of points</h2>") && h.contains("<p>give points</p>"));
        assert!(h.contains("see The feet give<"));
        assert!(h.contains("<li>the pile `p`: points</li>"));
        assert!(h.contains("<pre>`points`</pre>"));
        assert!(h.contains("<caption>points</caption>") && h.contains("<td>points</td>"));
        // Nothing marked: what was typed is not even asked for.
        d.blocks
            .retain(|b| matches!(b, Block::Para(_) | Block::Pre(_)));
        d.take_marks_out(|| panic!("asked"));
    }
}
