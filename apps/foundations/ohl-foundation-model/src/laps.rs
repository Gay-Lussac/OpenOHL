// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Laps along the bars** (file version 4): bars come in limited lengths,
//! and a longer one is made of pieces that lie beside each other for a way.
//!
//! ```toml
//! [footing.pad_bars]           # or slab.pad_bars, block.bars, frame.bars
//! piece = "12 m"               # the longest a bar is in one piece
//! piece_lap = "700 mm"         # how far two pieces lie beside each other
//! ```
//!
//! Both may be left out, and none is filled in: how long a lap must be, a
//! design code says. The uprights of a chimney have none: they lap beside
//! starter bars (`lap`, [`crate::steel::Cage`]). Laps are counted in what a
//! foundation takes ([`crate::quantities`]) and not drawn.

use ohl_core::units::Length;

use crate::foundation::FoundationType;
use crate::inside::What;
use crate::problem::Problems;

/// The first version of a foundation's file with the values here.
pub const LAPS_SINCE_VERSION: u32 = 4;

/// Their keys.
const KEYS: [&str; 2] = ["piece", "piece_lap"];

/// The tables that can hold them.
const TABLES: [&str; 6] = [
    "footing.pad_bars",
    "slab.pad_bars",
    "block.bars",
    "frame.bars",
    // (Refused there, by its place and not as a word nobody knows.)
    "footing.chimney_bars",
    "slab.chimney_bars",
];

/// What is given of the pieces some bars come in, m.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Laps {
    /// The longest a bar is in one piece.
    pub piece: Option<f64>,
    /// How far two pieces lie beside each other.
    pub lap: Option<f64>,
}

impl Laps {
    pub(crate) fn new(piece: Option<Length>, lap: Option<Length>) -> Self {
        Self {
            piece: piece.map(Length::si),
            lap: lap.map(Length::si),
        }
    }

    /// Whether anything is said of them.
    pub fn given(&self) -> bool {
        self.piece.is_some() || self.lap.is_some()
    }

    /// Whether a bar `long` m has to be lapped; one of which the longest piece
    /// is not given can be.
    pub fn needed(&self, long: f64) -> bool {
        self.piece.is_none_or(|p| long > p + 1e-9)
    }

    /// How many laps a bar `long` m has (none: not known).
    pub fn count(&self, long: f64) -> Option<usize> {
        let piece = self.piece?;
        if !self.needed(long) {
            return Some(0);
        }
        let lap = self.lap.filter(|l| *l < piece)?;
        // n pieces reach n·piece − (n − 1)·lap.
        Some(((long - lap) / (piece - lap) - 1e-9).ceil() as usize - 1)
    }

    /// Whether the two go together.
    pub(crate) fn check(&self, out: &mut Problems) {
        for (at, what, v) in [
            (KEYS[0], "the longest piece", self.piece),
            (KEYS[1], "the lap of two pieces", self.lap),
        ] {
            if let Some(v) = v {
                out.positive(at, what, v);
            }
        }
        if let (Some(piece), Some(lap)) = (self.piece, self.lap)
            && lap >= piece
        {
            out.say_with(KEYS[1], &[KEYS[0]], "the lap is as long as the piece");
        }
    }
}

impl FoundationType {
    /// What is said of the pieces of its bars `what`.
    pub fn laps(&self, what: What) -> Laps {
        let p = self.inside_parts();
        match what {
            What::Upright => p.cage.map(|c| Laps::new(c.piece, c.piece_lap)),
            What::BelowAlong | What::BelowAcross | What::AboveAlong | What::AboveAcross => {
                p.pad.map(|b| Laps::new(b.piece, b.piece_lap))
            }
            What::BeamAbove | What::BeamBelow => p.beams.map(|b| Laps::new(b.piece, b.piece_lap)),
            _ => None,
        }
        .unwrap_or_default()
    }
}

/// Whether the values of a foundation's file say anything of laps: file
/// version 4.
pub fn needs_version(values: &toml::Table) -> bool {
    TABLES.iter().any(|way| {
        let mut t = Some(values);
        for key in way.split('.') {
            t = t.and_then(|t| t.get(key)).and_then(toml::Value::as_table);
        }
        t.is_some_and(|t| KEYS.iter().any(|k| t.contains_key(*k)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::FOUNDATION_FILE_VERSION;
    use crate::inside::Profiles;

    fn laps(piece: f64, lap: f64) -> Laps {
        Laps {
            piece: Some(piece),
            lap: Some(lap),
        }
    }

    /// Pieces of 6 m, 1 m beside each other: two reach 11 m, three 16 m.
    #[test]
    fn how_many_laps_a_bar_has() {
        let of = |long| laps(6.0, 1.0).count(long);
        assert_eq!(of(6.0), Some(0));
        assert_eq!(of(6.1), Some(1));
        assert_eq!(of(11.0), Some(1));
        assert_eq!(of(11.1), Some(2));
        assert_eq!(of(16.0), Some(2));
        let one = Laps {
            piece: Some(6.0),
            lap: None,
        };
        assert_eq!((one.count(5.0), one.count(7.0)), (Some(0), None));
        let one = Laps {
            piece: None,
            lap: Some(1.0),
        };
        assert_eq!(one.count(5.0), None);
        assert!(one.needed(5.0) && !Laps::default().given());
    }

    const PAD: &str = r#"
version = 4
id = "F"
[footing]
length = "8 m"
width = "8 m"
pad_height = "0.8 m"
chimney_width = "1 m"
depth = "2 m"
[footing.chimney_bars]
cover = "50 mm"
number = 8
diameter = "20 mm"
[footing.pad_bars]
cover = "50 mm"
piece = "6 m"
piece_lap = "1 m"
below_along = { diameter = "20 mm", number = 10 }
[concrete]
density = "2400 kg/m3"
"#;

    /// Ten bars of 7.9 m in two pieces each: 1 m more of each.
    #[test]
    fn laps_are_counted_in_what_it_takes() {
        let takes = |text: &str| {
            let f = FoundationType::parse(text).unwrap();
            let q = f.quantities(&[[0.0; 3]], &Profiles::default());
            let b = (q.bars.iter().find(|b| b.what == What::BelowAlong)).unwrap();
            (b.number, b.each, b.laps, q.not_counted)
        };
        let (number, each, laps, not) = takes(PAD);
        assert_eq!((number, laps), (10, 1));
        assert!((each - 8.9).abs() < 1e-9, "{each}");
        assert!(!not.iter().any(|n| n.contains("laps")), "{not:#?}");
        // One of the two not given: not counted, and said.
        for (key, words) in [
            ("piece = \"6 m\"\n", "the longest piece is not given"),
            ("piece_lap = \"1 m\"\n", "how far two pieces"),
        ] {
            let (_, each, laps, not) = takes(&PAD.replace(key, ""));
            assert!((each - 7.9).abs() < 1e-9 && laps == 0);
            assert!(not.iter().any(|n| n.contains(words)), "{not:#?}");
        }
        // Long enough pieces: nothing to say.
        let (_, each, laps, not) = takes(&PAD.replace("6 m", "12 m"));
        assert!((each - 7.9).abs() < 1e-9 && laps == 0);
        assert!(!not.iter().any(|n| n.contains("laps")));
    }

    #[test]
    fn they_need_their_version_and_fit_each_other() {
        const { assert!(FOUNDATION_FILE_VERSION >= LAPS_SINCE_VERSION) };
        let why = |text: &str| FoundationType::parse(text).unwrap_err();
        assert!(why(&PAD.replace("version = 4", "version = 3")).contains("need version = 4"));
        // An older file stays as it is.
        let old = PAD.replace("version = 4", "version = 2");
        let old = old.replace("piece = \"6 m\"\npiece_lap = \"1 m\"\n", "");
        let f = FoundationType::parse(&old).unwrap();
        assert!(!f.laps(What::BelowAlong).given());
        assert!(why(&PAD.replace("\"1 m\"\nbelow", "\"6 m\"\nbelow")).contains("as long as"));
        assert!(why(&PAD.replace("\"1 m\"\nbelow", "\"0 m\"\nbelow")).contains("the lap of two"));
        // A chimney's uprights lap beside starter bars.
        let chimney = PAD.replace("number = 8", "number = 8\npiece = \"2 m\"");
        assert!(why(&chimney).contains("starter bars"));
    }
}
