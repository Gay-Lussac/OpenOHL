// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a foot stands, in words, the same wherever a foot is named: an id
//! such as "body-L0-2" says it to nobody.

use std::collections::BTreeMap;

use ohl_foundation_model::loads::Foot;

/// Nearer than this to the structure's middle is neither side, m.
const MIDDLE: f64 = 0.001;

/// Where a foot at `position` (right across the line, ahead along it, up)
/// stands under its structure: "behind, right".
pub fn place([x, y, _]: [f64; 3]) -> String {
    let side = |v: f64, [below, above]: [&'static str; 2]| match v {
        v if v < -MIDDLE => Some(below),
        v if v > MIDDLE => Some(above),
        _ => None,
    };
    let words: Vec<&str> = [side(y, ["behind", "ahead"]), side(x, ["left", "right"])]
        .into_iter()
        .flatten()
        .collect();
    match words.is_empty() {
        true => "in the middle".into(),
        false => words.join(", "),
    }
}

/// The places of a structure's feet by their ids; none of a single foot, which
/// is told apart from no other.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Places(BTreeMap<String, String>);

impl Places {
    /// Those of `feet`.
    pub fn of(feet: &[Foot]) -> Self {
        match feet {
            [_] => Self::default(),
            _ => Self(
                (feet.iter())
                    .map(|f| (f.id.clone(), place(f.position)))
                    .collect(),
            ),
        }
    }

    /// Where the foot `id` stands: "ahead, left" (none: a single foot).
    pub fn of_foot(&self, id: &str) -> Option<&str> {
        self.0.get(id).map(String::as_str)
    }

    /// The foot `id` with where it stands: "body-L0-2 (ahead, left)".
    pub fn named(&self, id: &str) -> String {
        match self.of_foot(id) {
            Some(place) => format!("{id} ({place})"),
            None => id.to_owned(),
        }
    }

    /// `text` with where it stands after each foot it names: "foot body-L0-2
    /// (ahead, left): pulled up", "feet A (…), B (…) too", "between two feet, A
    /// (…) and B (…)".
    ///
    /// Expected cost: the length of `text` times the number of feet.
    pub fn said(&self, text: &str) -> String {
        const WORDS: [&str; 3] = ["foot ", "feet ", "feet, "];
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        loop {
            let low = rest.to_ascii_lowercase();
            let first = WORDS.iter().filter_map(|w| Some((low.find(w)?, *w))).min();
            let Some((at, of)) = first else {
                return out + rest;
            };
            let several = of != WORDS[0];
            let (before, after) = rest.split_at(at + of.len());
            // (Not of "a barefoot …".)
            let word = !before[..at].ends_with(char::is_alphanumeric);
            out += before;
            rest = after;
            while let Some(id) = self.first(rest).filter(|_| word) {
                out += &self.named(id);
                rest = &rest[id.len()..];
                // (The next of several.)
                let next = [", ", " and "].into_iter().filter(|_| several);
                let mut next = next.filter_map(|w| Some((w, rest.strip_prefix(w)?)));
                match next.find(|(_, next)| self.first(next).is_some()) {
                    Some((between, next)) => {
                        out += between;
                        rest = next;
                    }
                    None => break,
                }
            }
        }
    }

    /// The foot in a cell that has its id alone, and the two of a beam between
    /// them ("A–B").
    pub fn cell(&self, text: &str) -> String {
        match self.0.contains_key(text) {
            true => self.named(text),
            false => {
                let ends: Vec<String> = text.split('–').map(|id| self.named(id)).collect();
                ends.join("–")
            }
        }
    }

    /// The foot whose whole id `text` begins with, its place not said yet: the
    /// longest, as one id can begin as another does.
    fn first(&self, text: &str) -> Option<&str> {
        (self.0.keys())
            .filter(|id| names(text, id))
            .max_by_key(|id| id.len())
            .map(String::as_str)
    }

    /// All of them in one line (none: a single foot).
    pub fn line(&self) -> Option<String> {
        let all: Vec<String> = self.0.keys().map(|id| self.named(id)).collect();
        (!all.is_empty()).then(|| {
            format!(
                "The feet, seen with the line going ahead: {}.",
                all.join("; ")
            )
        })
    }
}

/// Whether `text` begins with the whole id `id`, its place not said yet.
fn names(text: &str, id: &str) -> bool {
    let Some(rest) = text.strip_prefix(id) else {
        return false;
    };
    let mut next = rest.chars();
    match next.next() {
        None => true,
        // (An id such as "a" is a word of the sentence too.)
        Some(' ') => !rest.starts_with(" (") && !id.chars().all(char::is_lowercase),
        Some('.') => !next.next().is_some_and(char::is_alphanumeric),
        Some(c) => !c.is_alphanumeric() && !matches!(c, '-' | '_' | '/'),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feet(all: &[(&str, f64, f64)]) -> Places {
        let all: Vec<Foot> = (all.iter())
            .map(|(id, x, y)| Foot {
                id: (*id).into(),
                position: [*x, *y, 0.0],
                diameter: None,
                bending_stiffness: None,
            })
            .collect();
        Places::of(&all)
    }

    #[test]
    fn a_foot_stands_ahead_or_behind_left_or_right() {
        for (at, words) in [
            ([-3.0, -2.0, 0.0], "behind, left"),
            ([3.0, -2.0, -1.0], "behind, right"),
            ([-3.0, 2.0, 0.0], "ahead, left"),
            ([3.0, 2.0, 0.0], "ahead, right"),
            // A portal's two.
            ([-3.0, 1e-9, 0.0], "left"),
            ([3.0, 0.0, 0.0], "right"),
            ([0.0, 4.0, 0.0], "ahead"),
            ([0.0, 0.0, 5.0], "in the middle"),
        ] {
            assert_eq!(place(at), words);
        }
    }

    #[test]
    fn a_text_says_where_the_feet_it_names_are() {
        let p = feet(&[
            ("L-1", -3.0, -3.0),
            ("L-10", 3.0, -3.0),
            ("a", -3.0, 3.0),
            ("B2", 3.0, 3.0),
        ]);
        for (text, with) in [
            ("foot L-1: down", "foot L-1 (behind, left): down"),
            ("Foot L-10", "Foot L-10 (behind, right)"),
            (
                "foot B2 is pulled, foot L-1, wind; foot L-10, ice: open",
                "foot B2 (ahead, right) is pulled, foot L-1 (behind, left), wind; foot L-10 \
                 (behind, right), ice: open",
            ),
            ("under foot a, wind", "under foot a (ahead, left), wind"),
            // Said once, and only of a foot there is.
            (
                "foot L-1 (behind, left): down",
                "foot L-1 (behind, left): down",
            ),
            ("foot L-100: down", "foot L-100: down"),
            ("foot L-1.5: down", "foot L-1.5: down"),
            ("each foot a pad", "each foot a pad"),
            (
                "in some state feet a, L-10, B2 too; feet that give",
                "in some state feet a (ahead, left), L-10 (behind, right), B2 (ahead, right) \
                 too; feet that give",
            ),
            ("Feet at their resistance: 2", "Feet at their resistance: 2"),
            (
                "between two feet, L-1 and L-10, and at both feet, a wind",
                "between two feet, L-1 (behind, left) and L-10 (behind, right), and at both \
                 feet, a wind",
            ),
            (
                "the line through feet L-1 and B2",
                "the line through feet L-1 (behind, left) and B2 (ahead, right)",
            ),
            ("a barefoot B2", "a barefoot B2"),
            ("größe, foot B2", "größe, foot B2 (ahead, right)"),
        ] {
            assert_eq!(p.said(text), with);
        }
        assert_eq!(p.said(&p.said("foot L-1: x")), p.said("foot L-1: x"));
        assert!(p.line().unwrap().contains("L-1 (behind, left); L-10 ("));
        // (A cell of a table.)
        for (cell, with) in [
            ("L-1", "L-1 (behind, left)"),
            ("L-1–B2", "L-1 (behind, left)–B2 (ahead, right)"),
            ("", ""),
        ] {
            assert_eq!(p.cell(cell), with);
        }
        // A single foot needs no place.
        let one = feet(&[("pole", 0.0, 0.0)]);
        assert_eq!(one.said("foot pole: down"), "foot pole: down");
        assert_eq!((one.named("pole").as_str(), one.line()), ("pole", None));
    }
}
