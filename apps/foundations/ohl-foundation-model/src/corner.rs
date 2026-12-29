// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What stands under a leg, in words: a pad, or where wide beams from foot to
//! foot are the foundation, their *corner*. The files, the results and the
//! plugins know the pad alone, by its keys and ids; what is shown of them says
//! corner there ([`Corners::said`]).

use std::collections::BTreeSet;
use std::fmt::Debug;

use crate::foundation::FoundationType;

impl FoundationType {
    /// Whether its beams are its footings: on the ground, as deep and as high
    /// as the corners, and wider than the chimneys.
    pub fn by_its_beams(&self) -> bool {
        let (Some(beam), Some(foot)) = (&self.frame, &self.footing) else {
            return false;
        };
        let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let chimney = foot.chimney_width.or(foot.chimney_diameter);
        beam.on_ground
            && same(beam.underside.si(), foot.depth.si())
            && same(beam.height.si(), foot.pad_height.si())
            && chimney.is_some_and(|c| beam.width.si() > c.si() + 1e-6)
    }
}

/// How the words about a foundation are shown: as they are, or with its pads
/// called corners.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Corners {
    on: bool,
    /// What somebody typed with a pad in it, or a design code says: it stays.
    kept: BTreeSet<String>,
}

const PAD: &str = "pad";

impl Corners {
    /// Those of `f`.
    pub fn of(f: &FoundationType) -> Self {
        Self::when(f.by_its_beams()).keeping(f)
    }

    /// Pads called corners where `on`.
    pub fn when(on: bool) -> Self {
        Self {
            on,
            kept: BTreeSet::new(),
        }
    }

    /// Whether it changes anything.
    pub fn any(&self) -> bool {
        self.on
    }

    /// The texts within `value` (a name, a whole ground) stay as they are.
    ///
    /// Expected cost: `value` written once as text, where there are corners.
    #[must_use]
    pub fn keeping(mut self, value: &(impl Debug + ?Sized)) -> Self {
        if !self.on {
            return self;
        }
        let all = format!("{value:?}");
        let mut text = String::new();
        let mut inside = false;
        let mut chars = all.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' if inside => {
                    if places(&text).next().is_some() {
                        self.kept.insert(std::mem::take(&mut text));
                    }
                    text.clear();
                    inside = false;
                }
                '"' => inside = true,
                '\\' if inside => text.extend(match chars.next() {
                    Some('n') => Some('\n'),
                    Some('t') => Some('\t'),
                    other => other,
                }),
                c if inside => text.push(c),
                _ => {}
            }
        }
        self
    }

    /// `text` with a corner for each pad in it: "the pad's lower bars" are the
    /// corner's. Not within a key, an id or a file's name.
    pub fn said(&self, text: &str) -> String {
        if !self.on || places(text).next().is_none() {
            return text.to_owned();
        }
        let kept: Vec<(usize, usize)> = (self.kept.iter())
            .flat_map(|k| text.match_indices(k.as_str()))
            .map(|(at, k)| (at, at + k.len()))
            .collect();
        let mut out = String::with_capacity(text.len() + 16);
        let mut to = 0;
        for at in places(text) {
            if kept.iter().any(|(a, b)| (*a..*b).contains(&at)) {
                continue;
            }
            out += &text[to..at];
            out += if text[at..].starts_with('P') {
                "Corner"
            } else {
                "corner"
            };
            to = at + PAD.len();
        }
        out + &text[to..]
    }
}

/// Where `text` has the word pad, or pads.
fn places(text: &str) -> impl Iterator<Item = usize> + '_ {
    (text.match_indices("ad")).filter_map(|(k, _)| {
        let at = k.checked_sub(1)?;
        let starts = matches!(text.as_bytes()[at], b'p' | b'P');
        let before = starts.then(|| text[..at].chars().next_back())?;
        let of_a_name = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '/');
        if before.is_some_and(|c| of_a_name(c) || c == '.') {
            return None;
        }
        let after = &text[at + PAD.len()..];
        let mut after = after.strip_prefix('s').unwrap_or(after).chars();
        let next = after.next();
        let ends = match next {
            Some('.') => !after.next().is_some_and(char::is_alphanumeric),
            next => !next.is_some_and(of_a_name),
        };
        ends.then_some(at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_between_beams_is_a_corner() {
        let c = Corners::when(true);
        for (text, with) in [
            ("Pad: its lower bars", "Corner: its lower bars"),
            ("the pad's bars, pads.", "the corner's bars, corners."),
            ("größe, pad", "größe, corner"),
            ("(page Measures, *Into the pad*: `into_pad`)", {
                "(page Measures, *Into the corner*: `into_pad`)"
            }),
        ] {
            assert_eq!(c.said(text), with);
            assert_eq!(c.said(with), with, "said twice");
            assert_eq!(Corners::when(false).said(text), text);
        }
        for text in [
            "section-pad-below",
            "`pad_bars`, [footing.pad_bars]",
            "pad-footing.ohlfo, Types/pad.ohlfo, S12-pad",
            "padding, a notepad, ad",
        ] {
            assert_eq!(c.said(text), text);
        }
    }

    #[test]
    fn what_somebody_typed_stays() {
        let c = Corners::when(true).keeping(&("Ice on the \"old\" pad", 3));
        assert_eq!(
            c.said("pad, Ice on the \"old\" pad: the pad"),
            "corner, Ice on the \"old\" pad: the corner"
        );
    }

    #[test]
    fn a_foundation_by_its_beams_and_one_on_pads() {
        let read = |name: &str| {
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../examples/foundations")
                .join(name);
            FoundationType::parse(&std::fs::read_to_string(file).unwrap()).unwrap()
        };
        for (name, by) in [
            ("closed-frame.ohlfo", true),
            ("closed-frame-with-bars.ohlfo", true),
            ("paired-feet.ohlfo", true),
            ("pad-footing.ohlfo", false),
            ("pad-with-tie-beams.ohlfo", false),
            ("tie-beams-with-bars.ohlfo", false),
        ] {
            assert_eq!(read(name).by_its_beams(), by, "{name}");
            assert_eq!(Corners::of(&read(name)).any(), by, "{name}");
        }
    }
}
