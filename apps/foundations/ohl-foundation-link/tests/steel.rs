// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The steel inside a foundation under a structure of the examples.

use std::path::{Path, PathBuf};

use ohl_foundation_link::profiles::{library_yields, profiles};
use ohl_foundation_link::steel::SteelInside;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::{Bar, Profiles, What};
use ohl_sections::SectionLibrary;
use ohl_structures::LegChoice;

/// The tutorial's tower stands on these, m.
const FEET: [[f64; 3]; 4] = [
    [1.75, 1.75, 0.0],
    [1.75, -1.75, 0.0],
    [-1.75, -1.75, 0.0],
    [-1.75, 1.75, 0.0],
];

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples")
}

fn stub() -> String {
    std::fs::read_to_string(examples().join("foundations/pad-with-stub.ohlfo")).unwrap()
}

/// The legs of the tutorial's tower, its sections in `library`.
fn legs(library: &SectionLibrary) -> Profiles {
    let file = examples().join("tutorial-structures/tutorial-pylon.ohls");
    let text = std::fs::read_to_string(file).unwrap();
    profiles(&text, library, None, &LegChoice::default(), &FEET)
}

fn library() -> SectionLibrary {
    SectionLibrary::load(&examples().join("tutorial-structures/Sections")).unwrap()
}

#[test]
fn each_stub_is_its_leg_gone_on() {
    let p = legs(&library());
    for (foot, leg) in FEET.iter().zip(&p.legs) {
        let leg = leg.as_ref().unwrap();
        assert_eq!(leg.profile.as_ref().unwrap().name, "EA-131x12");
        // Down and away from the middle, alike on both sides.
        assert!(leg.down[2] < -0.99, "{:?}", leg.down);
        assert!(leg.down[0] * foot[0] > 0.0 && leg.down[1] * foot[1] > 0.0);
        assert!((leg.down[0].abs() - leg.down[1].abs()).abs() < 1e-9);
    }
    let f = FoundationType::parse(&stub()).unwrap();
    let s = SteelInside::of(&f, &FEET, None, &p).unwrap();
    assert!(s.said.is_empty(), "{:?}", s.said);
    assert!(s.inside.open.is_empty(), "{:?}", s.inside.open);
    // Four stubs, 1.5 m each; by hand 4 × 6 cleats.
    let of = |what| s.quantities.pieces.iter().find(|q| q.what == what).unwrap();
    assert_eq!(of(What::Stub).number, 4);
    assert!((of(What::Stub).each.unwrap() - 1.5).abs() < 1e-9);
    assert_eq!(of(What::Cleat).number, 24);
    // 4 · (2.8² · 0.5 + 0.7² · 2.3) m³, to the centimetre as it is written.
    let csv = s.csv();
    assert!(
        csv.lines()
            .any(|l| l.starts_with("all") && l.contains("20.19")),
        "{csv}"
    );
}

/// What the library says of a stub's and a cleat's steel, only where the
/// foundation gives nothing itself: the leg's 355 and the cleat's 300 MPa here.
#[test]
fn the_librarys_yield_strength_stands_in_for_one_not_given() {
    let mut library = library();
    let leg = library
        .sections
        .iter()
        .find(|s| s.id == "EA-131x12")
        .unwrap();
    let (mut cleat, id) = (leg.clone(), leg.material.clone().unwrap());
    let mut steel = library
        .materials
        .iter()
        .find(|m| m.id == id)
        .unwrap()
        .clone();
    cleat.id = "cleat".into();
    cleat.material = Some("other".into());
    steel.id = "other".into();
    steel.yield_strength = Some(300e6);
    library.sections.push(cleat);
    library.materials.push(steel);
    for m in library.materials.iter_mut().filter(|m| m.id == id) {
        m.yield_strength = Some(355e6);
    }
    let text = stub().replace("section = \"EA-131x12\"", "section = \"cleat\"");
    let of = |text: &str, p: &Profiles| library_yields(&FoundationType::parse(text).unwrap(), p);
    let p = legs(&library);
    let cleat = ("stub.cleat.1".to_owned(), 300e6);
    let both = [("stub".to_owned(), 355e6), cleat.clone()];
    assert_eq!(of(&text, &p), both);
    // One of its own: the library's is not sent beside it.
    let own = text.replace(
        "[footing.stub]",
        "[footing.stub]\nyield_strength = \"235 MPa\"",
    );
    assert_eq!(of(&own, &p), std::slice::from_ref(&cleat));
    // One leg not known: none for the stub of all four.
    let mut some = p.clone();
    some.legs[2] = None;
    assert_eq!(of(&text, &some), [cleat]);
}

/// A leg whose section has no shape in the library: its slope is known, its
/// profile is asked for.
#[test]
fn a_leg_without_a_shape_is_not_drawn_as_another() {
    let mut library = library();
    library.sections.retain(|s| s.id != "EA-131x12");
    let p = legs(&library);
    let f = FoundationType::parse(&stub()).unwrap();
    let s = SteelInside::of(&f, &FEET, None, &p).unwrap();
    assert!(s.inside.pieces.iter().all(|q| q.what != What::Stub));
    let open: Vec<&str> = s.inside.open.iter().map(|o| o.text.as_str()).collect();
    assert!(
        open.iter().any(|o| o.contains("profile is not known")),
        "{open:?}"
    );
}

/// Down a slope of 1 in 10 to the right the feet there stand 0.35 m higher
/// above their ground: their uprights are so much longer, those of the feet up
/// the slope and all stubs as before.
#[test]
fn a_chimney_down_the_slope_has_longer_bars() {
    let p = legs(&library());
    let f = FoundationType::parse(&stub()).unwrap();
    let ground = format!(
        "id = \"g\"\norigin = \"report\"\nslope = \"{} deg\"\nslope_direction = \"90 deg\"\n\
         [[layer]]\nname = \"a\"\n",
        0.1f64.atan().to_degrees()
    );
    let ground = GroundProfile::parse(&ground).unwrap();
    let level = SteelInside::of(&f, &FEET, None, &p).unwrap();
    let falls = SteelInside::of(&f, &FEET, Some(&ground), &p).unwrap();
    let long = |s: &SteelInside, k: usize| {
        let of = |b: &&Bar| b.foot == Some(k) && b.what == What::Upright;
        s.inside.bars.iter().find(of).unwrap().length
    };
    for (k, foot) in FEET.iter().enumerate() {
        let more = if foot[0] > 0.0 { 0.35 } else { 0.0 };
        assert!((long(&falls, k) - long(&level, k) - more).abs() < 1e-9);
    }
    let stubs = |s: &SteelInside| -> Vec<_> {
        (s.inside.pieces.iter())
            .filter(|q| q.what == What::Stub)
            .cloned()
            .collect()
    };
    assert_eq!(stubs(&falls), stubs(&level));
    assert!(
        falls.clashes.is_empty() && falls.said.is_empty(),
        "{:?}",
        falls.said
    );
}

/// How long all of it takes, for `cargo test --release -- --ignored
/// --nocapture`.
#[test]
#[ignore = "measures time"]
fn time_of_a_dense_footing() {
    let p = legs(&library());
    let dense = (stub().replace("\"150 mm\"", "\"60 mm\"")).replace("number = 15", "number = 46");
    for (what, text) in [("the example", stub()), ("dense", dense)] {
        let f = FoundationType::parse(&text).unwrap();
        let start = std::time::Instant::now();
        let s = SteelInside::of(&f, &FEET, None, &p).unwrap();
        println!(
            "{what}: {} bars, {:?}",
            s.inside.bars.len(),
            start.elapsed()
        );
    }
}
