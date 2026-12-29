// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is inside a foundation: read, written, and what cannot be of it.

use crate::foundation::{Anchorage, FoundationType};

const STUB: &str = include_str!("../../../../examples/foundations/pad-with-stub.ohlfo");
const BOLTS: &str = include_str!("../../../../examples/foundations/block-with-anchor-bolts.ohlfo");
const BEAMS: &str = r#"
    version = 2
    id = "t"
    [footing]
    length = "2 m"
    width = "2 m"
    pad_height = "0.5 m"
    chimney_diameter = "0.8 m"
    depth = "2.5 m"
    pile_head_bars = { number = 3, diameter = "12 mm", ring = "300 mm", first = "80 mm", spacing = "100 mm" }
    chimney_bars = { cover = "50 mm", number = 9, diameter = "20 mm" }
    base_plate = { length = "400 mm", width = "400 mm", thickness = "30 mm", bolts = { along = 3, across = 2, spacing_along = "150 mm", spacing_across = "300 mm", diameter = "24 mm" }, shear_key = { length = "100 mm", width = "100 mm", depth = "120 mm" } }
    [[footing.pile]]
    at = [["0 m", "0 m"]]
    length = "9 m"
    bond_length = "6 m"
    diameter = "180 mm"
    bar_diameter = "40 mm"
    [frame]
    width = "0.5 m"
    height = "0.6 m"
    underside = "2.5 m"
    on_ground = false
    origin = "assumed"
    [frame.bars]
    cover = "50 mm"
    into = "400 mm"
    above = { number = 4, diameter = "20 mm" }
    below = { number = 3, diameter = "16 mm" }
    links = { diameter = "10 mm", spacing = "150 mm" }
"#;

#[test]
fn it_is_read_and_written_again() {
    for text in [STUB, BOLTS, BEAMS] {
        let f = FoundationType::parse(text).unwrap();
        assert!(f.has_steel());
        let again = FoundationType::parse(&toml::to_string(&f).unwrap()).unwrap();
        assert_eq!(again, f);
    }
    let f = FoundationType::parse(STUB).unwrap();
    let footing = f.footing.as_ref().unwrap();
    // No word given: what is defined says it.
    assert_eq!(footing.anchorage, None);
    assert_eq!(footing.held_by(), Some(Anchorage::Stub));
    let cleat = &footing.stub.as_ref().unwrap().cleats[0];
    let depths = cleat.depths();
    assert_eq!(depths.len(), 3);
    assert!((depths[0] - 0.85).abs() < 1e-12 && (depths[2] - 1.38).abs() < 1e-12);
}

/// An older file cannot hold it: an older program would not read it.
#[test]
fn it_needs_the_new_version() {
    let e = FoundationType::parse(&STUB.replace("version = 2", "version = 1")).unwrap_err();
    assert!(e.contains("needs version = 2"), "{e}");
    let newer = format!(
        "version = {}",
        crate::foundation::FOUNDATION_FILE_VERSION + 1
    );
    let e = FoundationType::parse(&STUB.replace("version = 2", &newer)).unwrap_err();
    assert!(e.contains("newer than supported"), "{e}");
    // Files without it stay as they were: version 1.
    for text in [
        include_str!("../../../../examples/foundations/pad-footing.ohlfo"),
        include_str!("../../../../examples/foundations/pad-on-micropiles.ohlfo"),
    ] {
        let f = FoundationType::parse(text).unwrap();
        assert_eq!((f.version, f.has_steel()), (Some(1), false));
        let word = f.footing.as_ref().unwrap();
        assert_eq!(word.held_by(), word.anchorage);
    }
}

#[test]
fn half_defined_is_no_error() {
    for table in [
        "[footing.stub]\n[[footing.stub.cleat]]",
        "[footing.base_plate]\n[footing.base_plate.bolts]\n[footing.base_plate.shear_key]",
        "[footing.chimney_bars]\n[footing.chimney_bars.links]",
        "[footing.pad_bars]\n[footing.pad_bars.below_along]",
        "[steel]",
    ] {
        let text = include_str!("../../../../examples/foundations/pad-footing.ohlfo")
            .replace("version = 1", "version = 2")
            .replace("anchorage = \"stub\"\n", "");
        FoundationType::parse(&format!("{text}\n{table}\n")).unwrap_or_else(|e| panic!("{e}"));
    }
}

#[test]
fn what_cannot_be_is_said_where_it_is_given() {
    for (text, from, to, at, says) in [
        // 2.5 + 0.3 m of concrete.
        (STUB, "1500 mm", "2900 mm", "footing.stub.length", "2800 mm"),
        (
            STUB,
            "= \"850 mm\"",
            "= \"1200 mm\"",
            "footing.stub.cleat.0.depth",
            "below the stub",
        ),
        (
            STUB,
            "130 mm",
            "800 mm",
            "footing.stub.cleat.0.length",
            "chimney is wide, 700 mm",
        ),
        (
            STUB,
            "bolts = 2",
            "bolts = 8",
            "footing.stub.cleat.0.bolts",
            "do not fit",
        ),
        (
            STUB,
            "number = 12",
            "number = 10",
            "footing.chimney_bars.number",
            "round a square",
        ),
        // Between the corners 700 − 2 × (50 + 10 + 10) = 560 mm: 40 a side
        // are 14 mm apart.
        (
            STUB,
            "number = 12",
            "number = 160",
            "footing.chimney_bars.number",
            "14 mm from one",
        ),
        (
            STUB,
            "cover = \"50 mm\"",
            "cover = \"340 mm\"",
            "footing.chimney_bars.cover",
            "no room",
        ),
        (
            STUB,
            "bent = \"250 mm\"",
            "bent = \"450 mm\"",
            "footing.pad_bars.below_along.bent",
            "400 mm",
        ),
        (
            STUB,
            "\"150 mm\"",
            "\"12 mm\"",
            "footing.pad_bars.below_along.spacing",
            "thick",
        ),
        (
            STUB,
            "[concrete]",
            "anchorage = 1\n[concrete]",
            "",
            "unknown field",
        ),
        (
            BOLTS,
            "\"760 mm\"",
            "\"880 mm\"",
            "block.base_plate.bolts.circle",
            "within the plate",
        ),
        (
            BOLTS,
            "\"1200 mm\"",
            "\"2500 mm\"",
            "block.base_plate.bolts.length",
            "2400 mm",
        ),
        (
            BOLTS,
            "\"900 mm\"",
            "\"1900 mm\"",
            "block.base_plate.diameter",
            "wider than the block",
        ),
        (
            BOLTS,
            "number = 12",
            "number = 80",
            "block.base_plate.bolts.circle",
            "same place",
        ),
        (
            BOLTS,
            "circle = \"760 mm\"",
            "circle = \"760 mm\"\nalong = 2",
            "block.base_plate.bolts",
            "in rows",
        ),
        (
            BOLTS,
            "[block.bars]",
            "[block.socket]\ndepth = \"1 m\"\ndiameter = \"0.5 m\"\n[block.bars]",
            "block.base_plate",
            "in a hole or",
        ),
        (
            BEAMS,
            "ring = \"300 mm\", first = \"80 mm\"",
            "ring = \"300 mm\", first = \"300 mm\"",
            "footing.pile_head_bars.number",
            "500 mm",
        ),
        // 500 − 2 × 60 = 380 mm for 20 of 20 mm.
        (
            BEAMS,
            "number = 4",
            "number = 20",
            "frame.bars.above.number",
            "400 mm side by side: 380 mm",
        ),
        (
            BEAMS,
            "number = 9",
            "number = 2",
            "footing.chimney_bars.number",
            "three at least",
        ),
        (
            BEAMS,
            "chimney_diameter = \"0.8 m\"",
            "chimney_diameter = \"0.5 m\"",
            "footing.base_plate.width",
            "wider than the chimney",
        ),
    ] {
        assert!(text.contains(from), "{from}");
        let text = text.replacen(from, to, 1);
        let f: FoundationType = match toml::from_str(&text) {
            Ok(f) => f,
            Err(e) => {
                assert!(e.to_string().contains(says), "{from} \u{2192} {to}: {e}");
                continue;
            }
        };
        let all = f.problems();
        assert!(
            all.iter().any(|p| p.at == at && p.text.contains(says)),
            "{from} \u{2192} {to}: {all:?}"
        );
    }
    for text in [STUB, BOLTS, BEAMS] {
        assert_eq!(FoundationType::parse(text).unwrap().problems(), []);
    }
}

#[test]
fn both_ways_to_hold_a_leg_are_refused() {
    let both = STUB.replace(
        "[concrete]",
        "[footing.base_plate]\nthickness = \"20 mm\"\n[concrete]",
    );
    let e = FoundationType::parse(&both).unwrap_err();
    assert!(e.contains("by a stub or by a base plate"), "{e}");
    let word = STUB.replace(
        "contact = \"backfilled\"",
        "contact = \"backfilled\"\nanchorage = \"base_plate\"",
    );
    let e = FoundationType::parse(&word).unwrap_err();
    assert!(e.contains("the other one"), "{e}");
}

#[test]
fn anchor_bolts_by_their_pattern() {
    let bolts = |text: &str| {
        let f = FoundationType::parse(text).unwrap();
        let plate = f.inside_parts().base_plate.unwrap();
        plate.bolts.as_ref().unwrap().places()
    };
    // Twelve on a circle of 760 mm: 380 mm from the middle, the first 15°
    // from the line.
    let round = bolts(BOLTS);
    assert_eq!(round.len(), 12);
    assert!(
        round
            .iter()
            .all(|p| (p[0].hypot(p[1]) - 0.38).abs() < 1e-12)
    );
    assert!((round[0][0] - 0.38 * 15f64.to_radians().sin()).abs() < 1e-12);
    // Three along and two across: six; four and four: twelve round the edge.
    let rows = bolts(BEAMS);
    assert_eq!(rows.len(), 6);
    assert!(rows.iter().all(|p| (p[0].abs() - 0.15).abs() < 1e-12));
    let four = BEAMS
        .replace("along = 3, across = 2", "along = 4, across = 4")
        .replace("spacing_across = \"300 mm\"", "spacing_across = \"100 mm\"")
        .replace("spacing_along = \"150 mm\"", "spacing_along = \"100 mm\"");
    assert_eq!(bolts(&four).len(), 12);
    let own = BOLTS.replace(
        "number = 12\ncircle = \"760 mm\"",
        "at = [[\"0.2 m\", \"-300 mm\"]]",
    );
    assert_eq!(bolts(&own), [[0.2, -0.3]]);
}
