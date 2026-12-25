// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Room to tighten the nuts** of a row of bolts (2026-12-25; built, in
//! active development, not approved yet).
//!
//! A code's minimum spacing by the force one bolt passes (ASCE 10-97 4.5.2,
//! s = 1.2 P/(f_u t) + 0.6 d) is one of strength: with little force it is
//! smaller than the nuts themselves. The commentary C4.5.2 says so, and what
//! to add: 3/8 in. to the width across the points of the nut. The spacing
//! taken here is the larger of the two, whatever the code (a wrench needs
//! its room by every one); where the nut's width is not known, of the code's
//! and the structure's default minimum (3 d where it gives none).
//!
//! Taken by the member sizer's joint fit ([`crate::joint_fit`]) and by the
//! bolt tools ([`crate::bolt_rules_in`]). The joint layout takes no spacing
//! of the code but for a second plate's own bolts ([`crate::two_plates`]),
//! which is as before.

use ohl_structures::bolts::{BoltLibrary, DefaultBoltMinimums};
use ohl_structures_fe::bolt_rules::BoltRules;

/// What is added to a nut's width across its points, m: 3/8 in. (ASCE
/// 10-97, commentary C4.5.2).
pub const TIGHTENING: f64 = 0.375 * 0.0254;

/// Metric hexagon nuts, mm: the bolt's diameter and the width across the
/// flats. Source: BOLTS, © 2013 Johannes Reinhardt, LGPL-2.1-or-later
/// (github.com/boltsparts/BOLTS_archive), nut.blt (ISO 4032); the widths of
/// `libraries/start/bolts/metric-bolts.ohlb` (a test compares them).
const METRIC: [(f64, f64); 7] = [
    (12.0, 18.0),
    (16.0, 24.0),
    (20.0, 30.0),
    (22.0, 34.0),
    (24.0, 36.0),
    (27.0, 41.0),
    (30.0, 46.0),
];

/// Inch hexagon nuts, in: the bolts' diameters; all 1.5 d across the flats.
/// Source: FreeCAD Fasteners, LGPL-2.1
/// (github.com/shaise/FreeCAD_FastenersWB). The 3/4 in. one across its points
/// is the 1.3 in. of ASCE 10-97's Table C4.1 (tested).
const INCH: [f64; 5] = [0.5, 0.625, 0.75, 0.875, 1.0];

/// The nuts' widths known: the tables', and a bolt library's (a head's
/// width across the flats, its nut's too) where wider.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Nuts {
    /// Diameter and width across the flats, m.
    library: Vec<(f64, f64)>,
}

impl Nuts {
    /// With the widths of the bolts of `lib`.
    pub fn of(lib: &BoltLibrary) -> Self {
        let width = |b: &ohl_structures::bolts::BoltType| {
            Some((b.diameter.si(), b.head_across_flats?.si()))
        };
        Self {
            library: lib.bolts.iter().filter_map(width).collect(),
        }
    }

    /// The width across the points of the nut of a bolt of diameter `d`, m:
    /// that across the flats times 2/√3 (a hexagon's; a nut's corners are
    /// chamfered, so never wider). None: not known.
    pub fn across_points(&self, d: f64) -> Option<f64> {
        let metric = METRIC.iter().map(|(d, s)| (d * 1e-3, s * 1e-3));
        let inch = INCH.iter().map(|d| (d * 0.0254, 1.5 * d * 0.0254));
        (metric.chain(inch).chain(self.library.iter().copied()))
            .filter(|(of, _)| (of - d).abs() < 1e-5)
            .map(|(_, s)| s * 2.0 / 3f64.sqrt())
            .reduce(f64::max)
    }

    /// The least spacing for installation of bolts of diameter `d`, m, and
    /// what it is, in words.
    pub fn least(&self, d: f64, defaults: &DefaultBoltMinimums) -> (f64, String) {
        match self.across_points(d) {
            Some(w) => (
                w + TIGHTENING,
                format!(
                    "room to tighten the nuts, {:.1} mm across their points + {:.1} mm",
                    w * 1e3,
                    TIGHTENING * 1e3
                ),
            ),
            None => (
                defaults.spacing * d,
                format!(
                    "the default minimum {} d, the nut's width not known",
                    defaults.spacing
                ),
            ),
        }
    }

    /// `r` with its spacing at least [`Nuts::least`]; its clause then says
    /// so, with the code's own.
    pub fn raise(&self, r: &mut BoltRules, defaults: &DefaultBoltMinimums) {
        let (least, words) = self.least(r.diameter, defaults);
        if r.spacing < least - 1e-9 {
            r.clauses[1] = format!(
                "{words}; for strength {:.0} mm, {}",
                r.spacing * 1e3,
                r.clauses[1]
            );
            r.spacing = least;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The widths by hand and against their sources: M16's 24 mm across the
    /// flats, 27.7 mm across the points; 3/4 in.: the 1.3 in. of ASCE
    /// 10-97's Table C4.1; the shipped metric library's heads.
    #[test]
    fn widths() {
        let none = Nuts::default();
        let mm = |x: f64| (x * 1e4).round() / 10.0;
        assert_eq!(mm(none.across_points(0.016).unwrap()), 27.7);
        let inch = none.across_points(0.75 * 0.0254).unwrap() / 0.0254;
        assert!((inch - 1.3).abs() < 0.005, "{inch}");
        let shipped = ohl_core::files::shipped_library("start/bolts").join("metric-bolts.ohlb");
        let lib = BoltLibrary::load(&shipped).unwrap();
        assert_eq!(lib.bolts.len(), 3 * METRIC.len());
        for b in &lib.bolts {
            let w = none.across_points(b.diameter.si()).unwrap();
            let s = b.head_across_flats.unwrap().si();
            assert!((w - s * 2.0 / 3f64.sqrt()).abs() < 1e-9, "{}", b.id);
        }
    }

    /// The least spacing: M16 27.7 + 9.5 = 37.2 mm; a size of no table the
    /// default minimum 3 d, with a library's width (20 mm: 23.1 + 9.5) that;
    /// a wider nut of the library counts, a narrower not.
    #[test]
    fn least_spacing() {
        let defaults = DefaultBoltMinimums::default();
        let mm = |n: &Nuts, d: f64| (n.least(d, &defaults).0 * 1e4).round() / 10.0;
        let none = Nuts::default();
        assert_eq!((mm(&none, 0.016), mm(&none, 0.013)), (37.2, 39.0));
        let lib = |d: &str, s: &str| {
            let text = format!(
                "format = \"ohl-bolts\"\nversion = 1\n[[bolt]]\nid = \"a\"\n\
                 diameter = \"{d} mm\"\nhead_across_flats = \"{s} mm\"\n"
            );
            Nuts::of(&BoltLibrary::parse(&text).unwrap())
        };
        assert_eq!(mm(&lib("13", "20"), 0.013), 32.6);
        assert_eq!(mm(&lib("16", "27"), 0.016), 40.7);
        assert_eq!(mm(&lib("16", "22"), 0.016), 37.2);
        assert!(none.least(0.013, &defaults).1.contains("not known"));
    }
}
