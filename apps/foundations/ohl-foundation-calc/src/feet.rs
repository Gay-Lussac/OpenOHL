// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a foot stands, in words, the same wherever a foot is named: an id
//! such as "body-L0-2" says it to nobody.

use std::collections::BTreeMap;

use ohl_foundation_model::corner::Corners;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{Foot, SupportLoads};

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

/// The names of the feet in the words of a state of theirs ("soft: L0-2"):
/// without the part before the first dash where all have the same and are still
/// told apart by two parts.
pub fn short_names(feet: &[Foot]) -> Vec<&str> {
    let cut: Option<Vec<(&str, &str)>> = (feet.iter()).map(|f| f.id.split_once('-')).collect();
    cut.filter(|c| c.iter().all(|(a, rest)| *a == c[0].0 && rest.contains('-')))
        .map_or_else(
            || feet.iter().map(|f| f.id.as_str()).collect(),
            |c| c.into_iter().map(|(_, rest)| rest).collect(),
        )
}

/// The places of a structure's feet by their ids; none of a single foot, which
/// is told apart from no other.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Places {
    of: BTreeMap<String, String>,
    /// The same by [`short_names`].
    short: BTreeMap<String, String>,
    /// How what stands under them is called.
    under: Corners,
}

/// The words the names of feet stand after.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum After {
    /// "foot A".
    One,
    /// "feet A, B and C".
    Several,
    /// "beam A–B": both ends, or it names none.
    Beam,
    /// A state of the feet, by their short names: "soft: L0-1, L0-2".
    Soft,
    /// The same with the beams of tied footings apart: "tilt L0-1 L0-2".
    Apart,
}

const WORDS: [(&str, After); 9] = [
    ("foot ", After::One),
    ("feet ", After::Several),
    ("feet, ", After::Several),
    ("beam ", After::Beam),
    ("soft: ", After::Soft),
    ("soft to settle ", After::Apart),
    ("; tilt ", After::Apart),
    ("; shift ", After::Apart),
    ("; under the beams ", After::Apart),
];

impl After {
    /// What can stand between two of them, and how it is written.
    fn between(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::One => &[],
            Self::Several => &[(", ", ", "), (" and ", " and ")],
            Self::Beam => &[("–", "–")],
            Self::Soft => &[(", ", ", ")],
            // (With their places a blank alone tells no two apart.)
            Self::Apart => &[(" ", ", ")],
        }
    }
}

impl Places {
    /// Those of `feet`.
    pub fn of(feet: &[Foot]) -> Self {
        if let [_] = feet {
            return Self::default();
        }
        let by = |names: Vec<&str>| {
            (names.into_iter().zip(feet))
                .map(|(n, f)| (n.to_owned(), place(f.position)))
                .collect()
        };
        Self {
            of: by(feet.iter().map(|f| f.id.as_str()).collect()),
            short: by(short_names(feet)),
            under: Corners::default(),
        }
    }

    /// Those of the feet of `loads` on `foundation`, whose pads are called
    /// corners where beams are the foundation. What somebody typed stays.
    pub fn on(foundation: &FoundationType, ground: &GroundProfile, loads: &SupportLoads) -> Self {
        let mut under = Corners::of(foundation);
        if under.any() {
            under = under.keeping(ground).keeping(&loads.structure);
            for c in &loads.cases {
                under = under.keeping(&(&c.case, &c.solve, &c.clause));
            }
        }
        Self {
            under,
            ..Self::of(&loads.feet)
        }
    }

    /// The same with the words within `value` (a design code's) as they are.
    #[must_use]
    pub fn keeping(mut self, value: &(impl std::fmt::Debug + ?Sized)) -> Self {
        self.under = self.under.keeping(value);
        self
    }

    /// Of no feet, for words of `foundation` alone.
    pub fn of_foundation(foundation: &FoundationType) -> Self {
        Self {
            under: Corners::of(foundation),
            ..Self::default()
        }
    }

    /// Where the foot `id` stands: "ahead, left" (none: a single foot).
    pub fn of_foot(&self, id: &str) -> Option<&str> {
        self.of.get(id).map(String::as_str)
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
    /// (…) and B (…)", "beam A (…)–B (…), 2.10 m from A", "soft: L0-2 (…)"; and
    /// with corners for pads where the feet stand on such ([`Self::on`]).
    ///
    /// Expected cost: the length of `text` times the number of feet.
    pub fn said(&self, text: &str) -> String {
        self.with_places(&self.called(text))
    }

    /// `text` with corners for pads where the feet stand on such, no more.
    pub fn called(&self, text: &str) -> String {
        self.under.said(text)
    }

    fn with_places(&self, text: &str) -> String {
        if self.of.is_empty() {
            return text.to_owned();
        }
        let low = text.to_ascii_lowercase();
        let mut out = String::with_capacity(text.len());
        // (As far as `text` is in `out`.)
        let mut at = 0;
        loop {
            let first = WORDS
                .iter()
                .filter_map(|(w, of)| Some((at + low[at..].find(w)?, w.len(), *of)))
                .min();
            let Some((k, long, of)) = first else {
                return out + &text[at..];
            };
            out += &text[at..k + long];
            at = k + long;
            // (Not of "a barefoot …"; a state's go on after a sign.)
            let inside = text[..k].ends_with(char::is_alphanumeric) && !low[k..].starts_with(';');
            if inside || (of == After::Beam && !self.both_ends(&text[at..])) {
                continue;
            }
            let mut sep = "";
            while let Some((id, place)) = self.first(&text[at..], of) {
                out += &format!("{sep}{id} ({place})");
                at += id.len();
                // (The next of several.)
                let next = (of.between().iter()).find(|(b, _)| {
                    (text[at..].strip_prefix(b)).is_some_and(|t| self.first(t, of).is_some())
                });
                let Some((b, written)) = next else {
                    break;
                };
                (at, sep) = (at + b.len(), *written);
            }
        }
    }

    /// Whether `text` begins with the two feet of a beam.
    fn both_ends(&self, text: &str) -> bool {
        (self.first(text, After::Beam))
            .and_then(|(id, _)| text[id.len()..].strip_prefix('–'))
            .is_some_and(|t| self.first(t, After::Beam).is_some())
    }

    /// The foot in a cell that has its id alone, and the two of a beam between
    /// them ("A–B").
    pub fn cell(&self, text: &str) -> String {
        match self.of.contains_key(text) {
            true => self.named(text),
            false => {
                let ends: Vec<String> = text.split('–').map(|id| self.named(id)).collect();
                ends.join("–")
            }
        }
    }

    /// The foot whose whole name `text` begins with, its place not said yet, and
    /// where it stands: the longest, as one can begin as another does.
    fn first(&self, text: &str, of: After) -> Option<(&str, &str)> {
        let all = match of {
            After::Soft | After::Apart => &self.short,
            _ => &self.of,
        };
        (all.iter())
            .filter(|(id, _)| names(text, id, of))
            .max_by_key(|(id, _)| id.len())
            .map(|(id, place)| (id.as_str(), place.as_str()))
    }

    /// All of them in one line (none: a single foot).
    pub fn line(&self) -> Option<String> {
        let all: Vec<String> = self.of.keys().map(|id| self.named(id)).collect();
        (!all.is_empty()).then(|| {
            format!(
                "The feet, seen with the line going ahead: {}.",
                all.join("; ")
            )
        })
    }
}

/// Whether `text` begins with the whole name `id`, its place not said yet.
fn names(text: &str, id: &str, of: After) -> bool {
    let Some(rest) = text.strip_prefix(id) else {
        return false;
    };
    let mut next = rest.chars();
    match next.next() {
        None => true,
        Some(' ') if rest.starts_with(" (") => false,
        // (An id such as "a" is a word of the sentence too, but not in a list
        // of names alone; "soft: A clay" is of no foot.)
        Some(' ') => match of {
            After::Apart => true,
            After::Soft => false,
            _ => !id.chars().all(char::is_lowercase),
        },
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
            (
                "axial force (beam L-1–B2, 2.10 m from L-1): beam L-1 alone",
                "axial force (beam L-1 (behind, left)–B2 (ahead, right), 2.10 m from L-1): beam \
                 L-1 alone",
            ),
            (
                "wind (on giving feet, soft: a, L-10, bases held sideways)",
                "wind (on giving feet, soft: a (ahead, left), L-10 (behind, right), bases held \
                 sideways)",
            ),
            (
                "soft to settle a B2; tilt all; shift none; under the beams L-1, beams cracked",
                "soft to settle a (ahead, left), B2 (ahead, right); tilt all; shift none; under \
                 the beams L-1 (behind, left), beams cracked",
            ),
            ("größe, foot B2", "größe, foot B2 (ahead, right)"),
        ] {
            assert_eq!(p.said(text), with);
            assert_eq!(p.said(with), with, "said twice");
        }
        assert!(p.line().unwrap().contains("L-1 (behind, left); L-10 ("));
        // (A cell of a table.)
        for (cell, with) in [
            ("L-1", "L-1 (behind, left)"),
            ("L-1–B2", "L-1 (behind, left)–B2 (ahead, right)"),
            ("", ""),
        ] {
            assert_eq!(p.cell(cell), with);
        }
        // A state names them short, and only a state does.
        let long = feet(&[("body-L0-1", -3.0, -3.0), ("body-L0-2", 3.0, -3.0)]);
        assert_eq!(
            long.said("soft: L0-2; foot body-L0-2, foot L0-2"),
            "soft: L0-2 (behind, right); foot body-L0-2 (behind, right), foot L0-2"
        );
        // A single foot needs no place.
        let one = feet(&[("pole", 0.0, 0.0)]);
        assert_eq!(one.said("foot pole: down"), "foot pole: down");
        assert_eq!((one.named("pole").as_str(), one.line()), ("pole", None));
    }
}
