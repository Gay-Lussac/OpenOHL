// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The library of foundation parts: a foundation that names its entries is
//! the one with their values typed.

use crate::foundation::FoundationType;
use crate::parts::{Entry, List, Parts, name_key, named, needs_version, read_file, state};

const LIBRARY: &str =
    include_str!("../../../../examples/foundations/FoundationParts/example-parts.ohlfparts");
const TYPED: &str = include_str!("../../../../examples/foundations/pad-on-micropiles.ohlfo");
const NAMED: &str = include_str!("../../../../examples/foundations/pad-on-named-micropiles.ohlfo");
const STUB: &str = include_str!("../../../../examples/foundations/pad-with-stub.ohlfo");
const BOLTS: &str = include_str!("../../../../examples/foundations/block-with-anchor-bolts.ohlfo");

fn library() -> Parts {
    let p = Parts::of_files([("a.ohlfparts", LIBRARY)]);
    assert_eq!(p.unread(), []);
    p
}

/// A footing with `more` in it.
fn footing(more: &str) -> String {
    format!(
        "version = 3\nid = \"f\"\n[footing]\nlength = \"2 m\"\nwidth = \"2 m\"\npad_height = \
         \"0.5 m\"\nchimney_width = \"0.6 m\"\ndepth = \"2 m\"\n{more}"
    )
}

/// One upright pile of an entry, with `more` in its row.
fn pile(more: &str) -> String {
    footing(&format!(
        "[[footing.pile]]\nat = [[\"0 m\", \"0 m\"]]\nlength = \"9 m\"\nbond_length = \"6 \
         m\"\n{more}"
    ))
}

#[test]
fn a_named_foundation_is_the_typed_one() {
    let named = FoundationType::parse_with(NAMED, &library()).unwrap();
    let typed = FoundationType::parse(TYPED).unwrap();
    assert_eq!(named.footing, typed.footing);
    // The entry says more of the concrete than the typed one had.
    let c = named.concrete.as_ref().unwrap();
    assert_eq!(c.density, typed.concrete.as_ref().unwrap().density);
    assert_eq!(c.class, "example 25");
    // What came from where is kept, and that the entry is invented.
    assert_eq!(named.taken.len(), 6);
    assert_eq!(named.taken[1].way, "footing.pile.0");
    assert_eq!(named.taken[1].file, "a.ohlfparts");
    let confirm = named.to_confirm();
    assert!(
        (confirm.iter()).any(|c| c.contains("example-pile-180") && c.contains("invented")),
        "{confirm:?}"
    );
    assert_eq!(
        confirm
            .iter()
            .filter(|c| c.contains("example-pile"))
            .count(),
        1
    );
}

#[test]
fn a_name_without_its_library_is_refused() {
    let e = FoundationType::parse(NAMED).unwrap_err();
    assert!(
        e.contains("example-concrete-25") && e.contains("nothing taken"),
        "{e}"
    );
    // An older version cannot say it: an older program would not know it.
    let e = FoundationType::parse_with(&NAMED.replace("version = 3", "version = 2"), &library())
        .unwrap_err();
    assert!(e.contains("needs version = 3"), "{e}");
    // The files of before have nothing of it.
    for text in [TYPED, STUB, BOLTS] {
        assert!(!needs_version(&toml::from_str(text).unwrap()));
        assert_eq!(FoundationType::parse(text).unwrap().taken, []);
    }
}

/// A program that reads up to version 1 or 2 refuses the header of a file
/// that names entries, in words; so does this one a file newer than itself,
/// whatever is in it.
#[test]
fn a_newer_file_is_refused_in_words() {
    use crate::foundation::{FOUNDATION_FILE_FORMAT, FOUNDATION_FILE_VERSION};
    let header: toml::Table = toml::from_str(NAMED).unwrap();
    let version = header["version"].as_integer().unwrap();
    let version = Some(u32::try_from(version).unwrap());
    let read_up_to = |supported: u32| {
        let format = header["format"].as_str();
        let expected = FOUNDATION_FILE_FORMAT;
        ohl_core::files::check_header(format, version, expected, supported, "foundation")
    };
    for old in [1, 2] {
        let e = read_up_to(old).unwrap_err();
        assert!(
            e.contains("version 3 newer than supported") && e.contains("newer OpenOHL"),
            "{e}"
        );
    }
    assert_eq!(read_up_to(FOUNDATION_FILE_VERSION), Ok(()));
    let newer = FOUNDATION_FILE_VERSION + 1;
    let next = NAMED.replace(
        "version = 3",
        &format!("version = {newer}\nnot_known_yet = 1"),
    );
    let e = FoundationType::parse_with(&next, &library()).unwrap_err();
    let says = format!("version {newer} newer than supported ({FOUNDATION_FILE_VERSION})");
    assert!(e.contains(&says), "{e}");
}

/// What nobody has confirmed is known of each entry, once.
#[test]
fn entries_to_confirm_are_named_once() {
    let of = |origin: &str| {
        let text = LIBRARY.replace("origin = \"example\"", &format!("origin = \"{origin}\""));
        let parts = Parts::of_files([("a.ohlfparts", text.as_str())]);
        let f = FoundationType::parse_with(NAMED, &parts).unwrap();
        let all = f.entries_to_confirm();
        all.iter().map(|e| e.0.clone()).collect::<Vec<_>>()
    };
    for open in ["example", "typical", "assumed"] {
        let all = of(open);
        assert_eq!(all[0], "concrete example-concrete-25", "{open}");
        assert!(
            all.contains(&"micropile example-pile-180".to_owned()),
            "{open}"
        );
        let once: std::collections::BTreeSet<_> = all.iter().collect();
        assert_eq!(once.len(), all.len(), "{open}");
    }
    for known in ["standard", "maker", "test"] {
        assert_eq!(of(known), Vec::<String>::new(), "{known}");
    }
}

#[test]
fn none_two_and_the_wrong_list_take_nothing() {
    let twice = Parts::of_files([("a.ohlfparts", LIBRARY), ("b.ohlfparts", LIBRARY)]);
    let e = FoundationType::parse_with(NAMED, &twice).unwrap_err();
    assert!(
        e.contains("a.ohlfparts, b.ohlfparts") && e.contains("none taken"),
        "{e}"
    );
    let wrong = NAMED.replace("\"example-concrete-25\"", "\"example-steel-500\"");
    let e = FoundationType::parse_with(&wrong, &library()).unwrap_err();
    assert!(e.contains("is a reinforcing steel, not a concrete"), "{e}");
    let broken = Parts::of_files([("a.ohlfparts", "[[concrete]]\nid = \"x\"\n")]);
    let e = FoundationType::parse_with(NAMED, &broken).unwrap_err();
    assert!(e.contains("not readable: a.ohlfparts"), "{e}");
}

#[test]
fn an_own_value_wins_and_is_said() {
    let text = NAMED.replacen(
        "entry = \"example-pile-180\"",
        "entry = \"example-pile-180\"\ngrout_strength = \"20 MPa\"",
        1,
    );
    let f = FoundationType::parse_with(&text, &library()).unwrap();
    let rows = &f.footing.as_ref().unwrap().piles;
    let grout = |k: usize| rows[k].grout_strength.unwrap().si() / 1e6;
    assert!((grout(0) - 20.0).abs() < 1e-9 && (grout(1) - 25.0).abs() < 1e-9);
    let own = &f.taken[1].own;
    assert_eq!(own.len(), 1);
    assert_eq!(
        f.taken[1].otherwise(),
        ["grout strength 20 MPa, this foundation's own; the entry says 25 MPa"]
    );
    // The same value typed is no other one.
    let same = NAMED.replacen(
        "entry = \"example-pile-180\"",
        "entry = \"example-pile-180\"\ngrout_strength = \"25 MPa\"",
        1,
    );
    let f = FoundationType::parse_with(&same, &library()).unwrap();
    assert_eq!(f.taken[1].own, []);
}

/// What belongs to a value of the entry goes with it: another bar has not the
/// area, the hole and the stated loads of the entry's, another strength is not
/// its class.
#[test]
fn what_belongs_to_a_value_goes_with_it() {
    let hollow = "entry = \"example-hollow-bar-52\"\n";
    let f = FoundationType::parse_with(&pile(hollow), &library()).unwrap();
    let row = &f.footing.as_ref().unwrap().piles[0];
    assert!((row.bar() - 1300e-6).abs() < 1e-12);
    assert_eq!(row.stated_load.len(), 2);
    for (own, area) in [
        ("bar_diameter = \"40 mm\"", 1256.637e-6),
        ("bar_area = \"1100 mm²\"", 1100e-6),
    ] {
        let f = FoundationType::parse_with(&pile(&format!("{hollow}{own}\n")), &library()).unwrap();
        let row = &f.footing.as_ref().unwrap().piles[0];
        assert!((row.bar() - area).abs() < 1e-9, "{own}");
        assert_eq!((row.bar_outside, row.bar_inside), (None, None));
        assert_eq!(row.stated_load, []);
        assert!(row.bar_yield.is_some());
        assert!(
            (f.taken[0].otherwise().iter()).any(|w| w.contains("stated load")),
            "{:?}",
            f.taken[0]
        );
    }
    let text = footing("[concrete]\nentry = \"example-concrete-25\"\nstrength = \"20 MPa\"\n");
    let f = FoundationType::parse_with(&text, &library()).unwrap();
    let c = f.concrete.as_ref().unwrap();
    assert_eq!((c.class.as_str(), c.strength.unwrap().si()), ("", 20e6));
    assert!(c.elasticity.is_some());
}

#[test]
fn a_casing_needs_its_length_here() {
    let e = FoundationType::parse_with(&pile("entry = \"example-pile-180\"\n"), &library())
        .unwrap_err();
    assert!(e.contains("how far down it goes"), "{e}");
    let own = "entry = \"example-pile-180\"\ncasing = { length = \"4 m\", wall = \"6 mm\" }\n";
    let f = FoundationType::parse_with(&pile(own), &library()).unwrap();
    let c = f.footing.as_ref().unwrap().piles[0].casing.unwrap();
    assert_eq!(
        (c.wall.si(), c.length.si(), c.threaded),
        (0.006, 4.0, Some(true))
    );
    assert_eq!(f.taken[0].own[0].key, "casing.wall");
}

#[test]
fn the_steels_stiffness_is_taken_where_all_say_the_same() {
    let bars = "[footing.pad_bars]\nentry = \"example-steel-500\"\ncover = \"50 mm\"\n\
                [footing.pad_bars.below_along]\ndiameter = \"18 mm\"\nnumber = 8\n";
    let f = FoundationType::parse_with(&footing(bars), &library()).unwrap();
    let steel = f.steel.as_ref().unwrap();
    assert_eq!(steel.elasticity.unwrap().si(), 200e9);
    let pad = f.footing.as_ref().unwrap().pad_bars.as_ref().unwrap();
    assert_eq!(pad.tensile_strength.unwrap().si(), 550e6);
    // 18 mm bars are none of that steel's: said, and calculated.
    assert!(f.taken[0].notes[0].contains("18 mm"), "{:?}", f.taken[0]);
    // Other bars of no entry: what holds for all steel is not known.
    let more = format!("{bars}[footing.chimney_bars]\nnumber = 8\n");
    let f = FoundationType::parse_with(&footing(&more), &library()).unwrap();
    assert_eq!(f.steel, None);
    // Two entries that say another stiffness: refused, both named.
    let other = LIBRARY
        .replace("example-", "other-")
        .replace("elasticity = \"200 GPa\"", "elasticity = \"190 GPa\"");
    let two = Parts::of_files([("a.ohlfparts", LIBRARY), ("b.ohlfparts", &other)]);
    let more = format!("{bars}[footing.chimney_bars]\nentry = \"other-steel-500\"\n");
    let e = FoundationType::parse_with(&footing(&more), &two).unwrap_err();
    assert!(
        e.contains("example-steel-500") && e.contains("other-steel-500"),
        "{e}"
    );
    let said = format!("{more}[steel]\nelasticity = \"195 GPa\"\n");
    let f = FoundationType::parse_with(&footing(&said), &two).unwrap();
    assert_eq!(f.steel.unwrap().elasticity.unwrap().si(), 195e9);
}

#[test]
fn bolts_and_plates_name_their_own_libraries() {
    let mut parts = library();
    let of = |text: &str| toml::from_str::<toml::Table>(text).unwrap();
    for (list, id, values) in [
        (
            List::Bolt,
            "M20",
            "diameter = \"20 mm\"\ngrade = \"x\"\nyield_strength = \"640 MPa\"",
        ),
        (List::Material, "S", "yield_strength = \"355 MPa\""),
    ] {
        parts.put(
            "other",
            Entry {
                list,
                id: id.into(),
                name: String::new(),
                origin: None,
                source: String::new(),
                note: String::new(),
                values: of(values),
            },
        );
    }
    let text = footing(
        "[footing.stub]\nlength = \"1 m\"\n[footing.stub.end_plate]\nmaterial = \
         \"S\"\n[[footing.stub.cleat]]\nbolt = \"M20\"\n",
    );
    let f = FoundationType::parse_with(&text, &parts).unwrap();
    let stub = f.footing.as_ref().unwrap().stub.as_ref().unwrap();
    assert_eq!(stub.cleats[0].bolt_diameter.unwrap().si(), 0.02);
    assert_eq!(stub.cleats[0].bolt_grade, "x");
    let plate = stub.end_plate.as_ref().unwrap();
    assert_eq!(plate.yield_strength.unwrap().si(), 355e6);
}

#[test]
fn an_entry_that_cannot_be_is_refused() {
    let head = "id = \"x\"\norigin = \"maker\"\nsource = \"a sheet\"\n";
    for (list, text, says) in [
        ("concrete", "id = \"x\"\nsource = \"a\"\n", "origin"),
        ("concrete", "id = \"x\"\norigin = \"maker\"\n", "source"),
        (
            "concrete",
            "id = \"x\"\norigin = \"me\"\nsource = \"a\"\n",
            "none of standard",
        ),
        (
            "concrete",
            &format!("{head}strenght = \"25 MPa\"\n"),
            "strenght",
        ),
        (
            "concrete",
            &format!("{head}strength = \"0 MPa\"\n"),
            "not above 0",
        ),
        (
            "micropile",
            &format!("{head}bar_outside = \"52 mm\"\nbar_inside = \"26 mm\"\n"),
            "too large",
        ),
        (
            "micropile",
            &format!("{head}bar_outside = \"52 mm\"\nbar_area = \"2500 mm²\"\n"),
            "more than its outside diameter",
        ),
        (
            "micropile",
            &format!("{head}stated_load = [{{ what = \"yield\" }}]\n"),
            "pull, push",
        ),
        (
            "anchor_bolt",
            &format!("{head}diameter = \"30 mm\"\nthread_area = \"800 mm²\"\n"),
            "more than the whole",
        ),
        (
            "reinforcement",
            &format!("{head}yield_strength = \"500 MPa\"\ntensile_strength = \"450 MPa\"\n"),
            "before it yields",
        ),
    ] {
        let e = read_file(&format!("[[{list}]]\n{text}")).unwrap_err();
        assert!(e.contains(says), "{text}: {e}");
    }
    let twice = "[[concrete]]\nid = \"x\"\norigin = \"test\"\nsource = \"a\"\n[[micropile]]\nid = \
                 \"x\"\norigin = \"test\"\nsource = \"a\"\n";
    assert!(read_file(twice).unwrap_err().contains("two entries"));
    assert!(read_file("[[pile]]\n").unwrap_err().contains("not known"));
    assert!(read_file("version = 2\n").unwrap_err().contains("newer"));
}

/// The order of the keys is no other entry, a value is.
#[test]
fn an_entry_is_known_by_all_it_says() {
    let one = |more: &str| {
        let text = format!("[[concrete]]\nid = \"x\"\norigin = \"test\"\nsource = \"a\"\n{more}");
        read_file(&text).unwrap().remove(0).canonical()
    };
    let a = one("strength = \"25 MPa\"\ndensity = \"2400 kg/m3\"\n");
    assert_eq!(a, one("density = \"2400 kg/m3\"\nstrength = \"25 MPa\"\n"));
    assert_ne!(a, one("strength = \"26 MPa\"\ndensity = \"2400 kg/m3\"\n"));
}

/// Results are out of date when an entry they are of changed, and only then.
#[test]
fn a_foundation_changes_with_its_own_entries_only() {
    let with = |text: &str| state(NAMED, &Parts::of_files([("a", text)]));
    let now = with(LIBRARY);
    assert!(now.contains("example-pile-180") && !now.contains("example-anchor-30"));
    let other = LIBRARY.replace("name = \"Anchor bolt 30", "name = \"Anchor 30");
    assert_eq!(now, with(&other));
    let other = LIBRARY.replace("wall = \"8 mm\"", "wall = \"7 mm\"");
    assert_ne!(now, with(&other));
    assert_eq!(state(TYPED, &library()), "");
    assert_eq!(named(NAMED), [List::Concrete, List::Micropile]);
    assert_eq!(name_key("footing.pile.3"), Some(("entry", List::Micropile)));
    assert_eq!(name_key("slab.stub.cleat.0"), Some(("bolt", List::Bolt)));
    assert_eq!(
        name_key("block.base_plate"),
        Some(("material", List::Material))
    );
    assert_eq!(name_key("footing.fill"), None);
}

/// The libraries to start with (`libraries/start/foundation-parts`): each
/// reads, no id twice, every entry says where it is from and what it is;
/// areas and strengths by their own formulas.
#[test]
fn the_parts_to_start_with() {
    const FILES: [(&str, usize, &str); 4] = [
        (
            "concretes",
            9,
            include_str!(
                "../../../../libraries/start/foundation-parts/european-concretes.ohlfparts"
            ),
        ),
        (
            "reinforcing steels",
            8,
            include_str!(
                "../../../../libraries/start/foundation-parts/european-reinforcing-steels.ohlfparts"
            ),
        ),
        (
            "micropiles",
            16,
            include_str!(
                "../../../../libraries/start/foundation-parts/fhwa-micropile-parts.ohlfparts"
            ),
        ),
        (
            "anchor bolts",
            8,
            include_str!(
                "../../../../libraries/start/foundation-parts/metric-anchor-bolts.ohlfparts"
            ),
        ),
    ];
    let number = |v: Option<&toml::Value>| -> f64 {
        let text = v.and_then(toml::Value::as_str).unwrap();
        text.split(' ').next().unwrap().parse().unwrap()
    };
    let examples = library();
    let mut ids = std::collections::BTreeSet::new();
    for (what, n, text) in FILES {
        assert!(text.contains("supplier") && text.contains("no design code's factor"));
        let all = read_file(text).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(all.len(), n, "{what}");
        for e in all {
            assert!(ids.insert(e.id.clone()), "{} twice", e.id);
            assert!(examples.all().all(|(_, x)| x.id != e.id), "{}", e.id);
            assert!(e.source.contains("one source only"), "{}", e.id);
            let value = |k: &str| number(e.values.get(k));
            match e.list {
                List::Concrete => {
                    assert!(e.name.starts_with(&format!("C{}/", value("strength"))));
                    assert!(!e.values.contains_key("elasticity"), "{}", e.id);
                }
                List::Reinforcement => {
                    let fy = value("yield_strength");
                    assert!(e.name.starts_with(&format!("B{fy}")), "{}", e.id);
                    assert!(!e.values.contains_key("tensile_strength"), "{}", e.id);
                }
                List::Micropile => match e.values.get("casing").and_then(toml::Value::as_table) {
                    Some(c) => assert!([551.0, 241.0].contains(&number(c.get("yield")))),
                    // (The strengths are the table's loads over its areas,
                    // rounded down: never above the grade's.)
                    None => {
                        let grade: f64 = e.id.rsplit_once("-g").unwrap().1.parse().unwrap();
                        assert!(value("bar_yield") <= grade, "{}", e.id);
                        assert!(value("bar_yield") < value("bar_tensile"), "{}", e.id);
                    }
                },
                List::AnchorBolt => {
                    let d = value("diameter");
                    let pitch = match d as u32 {
                        20 => 2.5,
                        24 => 3.0,
                        30 => 3.5,
                        36 => 4.0,
                        _ => panic!("{}", e.id),
                    };
                    let area = std::f64::consts::FRAC_PI_4 * (d - 0.9382f64 * pitch).powi(2);
                    let off = value("thread_area") / area - 1.0;
                    assert!(off.abs() < 0.002, "{}: {off}", e.id);
                    let (fy, fu) = (value("yield_strength"), value("tensile_strength"));
                    let class = [("5.6", 300.0, 500.0), ("8.8", 640.0, 800.0)];
                    let grade = e.values["grade"].as_str().unwrap();
                    assert!(class.contains(&(grade, fy, fu)), "{}", e.id);
                }
                l => panic!("{}: {l:?}", e.id),
            }
        }
    }
}
