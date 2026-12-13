// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::path::{Path, PathBuf};

use ohl_line::Line;

use super::*;

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line")
}

fn typed_line() -> Line {
    let line = Line::load(&ex().join("synthetic-line-typed.ohl.json")).unwrap();
    let types = ohl_structures::StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    line.resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap()
}

fn example() -> PartsLibrary {
    PartsLibrary::load(&ex().join("parts.ohlparts")).unwrap()
}

fn total<'a>(bill: &'a PartsBill, part: &str) -> &'a PartTotal {
    bill.totals
        .iter()
        .find(|t| t.part == part)
        .unwrap_or_else(|| panic!("{part} not in {:?}", bill.totals))
}

fn lib(text: &str) -> Result<PartsLibrary, String> {
    PartsLibrary::from_texts(&[("a.ohlparts".into(), text.into())])
}

/// The example library on the synthetic typed line, by hand from the two
/// files: type-01 (T1), type-02 (T2, T4) and type-03 (T3) listed, types
/// 04–06 (T5–T7) not; every lattice type one structure kit (4 earth rods,
/// 32.5 m of tape, 16 anchor bolts, a danger sign and a number plate);
/// 7 suspension and 6 strain strings (the bill of materials' count), a
/// suspension set 1 shackle, a strain set 2.
#[test]
fn synthetic_line_by_hand() {
    let bill = parts_bill(&typed_line(), &example());
    assert_eq!(bill.scope, "line");
    assert_eq!(bill.library, vec!["parts.ohlparts".to_owned()]);
    // Bodies: one per structure of the type.
    let body = total(&bill, "EX-BODY-02");
    assert_eq!(body.quantity, 2.0);
    assert_eq!(body.structures, vec!["T2", "T4"]);
    assert_eq!(body.mass_kg, Some(8400.0));
    assert_eq!(body.keys["erp"], "900102");
    // The kit on T1–T4: 4 × 4 rods, 4 × 32.5 m of tape, 4 × 16 bolts.
    assert_eq!(total(&bill, "EX-EARTH-ROD").quantity, 16.0);
    assert_eq!(total(&bill, "EX-EARTH-TAPE").quantity, 130.0);
    assert_eq!(total(&bill, "EX-EARTH-TAPE").unit, "m");
    assert_eq!(total(&bill, "EX-ANCHOR-M30").quantity, 64.0);
    assert_eq!(total(&bill, "EX-ANTI-CLIMB").quantity, 8.0);
    // Strings: 13 insulators; shackles 7 × 1 + 6 × 2.
    assert_eq!(total(&bill, "EX-INSULATOR-LR").quantity, 13.0);
    assert_eq!(total(&bill, "EX-SHACKLE-120").quantity, 19.0);
    assert_eq!(total(&bill, "EX-SUSP-CLAMP").quantity, 7.0);
    assert_eq!(total(&bill, "EX-TENSION-CLAMP").quantity, 6.0);
    // Types 04–06 not listed: said, structure by structure.
    for (s, t) in [("T5", "type-04"), ("T6", "type-05"), ("T7", "type-06")] {
        assert!(
            bill.notes.iter().any(|n| n.structure.as_deref() == Some(s)
                && n.text
                    == format!(
                        "{s}: structure type {t} not in the parts library: its body not counted"
                    )),
            "{:?}",
            bill.notes
        );
    }
    assert_eq!(bill.notes.len(), 3, "{:?}", bill.notes);
    // Traceable: T1's rods through the kit and the earthing, from its type.
    let rods: Vec<&PartRow> = bill
        .rows
        .iter()
        .filter(|r| r.structure == "T1" && r.part == "EX-EARTH-ROD")
        .collect();
    assert_eq!(rods.len(), 1);
    assert_eq!(rods[0].source, "structure type type-01");
    assert_eq!(rods[0].via, vec!["EX-STRUCTURE-KIT", "EX-EARTHING"]);
    assert_eq!(rods[0].quantity, 4.0);
    assert!((rods[0].mass_kg.unwrap() - 11.6).abs() < 1e-9);
    // Every row's mass is its quantity × the part's mass per unit; the
    // totals add up the rows.
    for t in &bill.totals {
        let rows: f64 = bill
            .rows
            .iter()
            .filter(|r| r.part == t.part)
            .map(|r| r.quantity)
            .sum();
        assert!((rows - t.quantity).abs() < 1e-9, "{}", t.part);
    }
    let (kg, without) = bill.mass();
    assert!(without.is_empty());
    // By hand: bodies 9 800 + 2 × 4 200 + 12 500 = 30 700 kg.
    let bodies: f64 = ["EX-BODY-01", "EX-BODY-02", "EX-BODY-03"]
        .iter()
        .map(|p| total(&bill, p).mass_kg.unwrap())
        .sum();
    assert!((bodies - 30_700.0).abs() < 1e-6);
    assert!(kg > bodies);
}

/// A route's bill holds the rows of its structures only; the line's
/// holds each structure once.
#[test]
fn route_and_structures() {
    let line = typed_line();
    let bill = parts_bill(&line, &example());
    let routes = line.structure_routes();
    for route in ["main", "branch"] {
        let r = bill.for_route(&line, route);
        assert_eq!(r.scope, format!("route {route}"));
        assert!(!r.rows.is_empty(), "{route}");
        for row in &r.rows {
            assert!(routes[&row.structure].iter().any(|x| x == route));
        }
        let expected = bill
            .rows
            .iter()
            .filter(|row| routes[&row.structure].iter().any(|x| x == route))
            .count();
        assert_eq!(r.rows.len(), expected);
        for n in &r.notes {
            if let Some(s) = &n.structure {
                assert!(routes[s].iter().any(|x| x == route), "{n:?}");
            }
        }
    }
    let one = bill.for_structures(&["T2".to_owned()]);
    assert_eq!(total(&one, "EX-BODY-02").quantity, 1.0);
    assert!(one.notes.is_empty(), "{:?}", one.notes);
    // Per structure: T1 holds its body once.
    let per = bill.per_structure();
    assert!(
        per.iter()
            .any(|(s, t)| s == "T1" && t.part == "EX-BODY-01" && t.quantity == 1.0)
    );
    let t1: Vec<_> = per.iter().filter(|(s, _)| s == "T1").collect();
    assert!(t1.iter().all(|(_, t)| t.structures == vec!["T1"]));
}

/// A part or an assembly referred to and not in the library is a row and
/// a total marked missing, and a note — never dropped.
#[test]
fn missing_reference_is_shown() {
    let library = lib(r#"
[[part]]
id = "P1"
description = "a part"
unit = "pcs"
[[assembly]]
id = "A1"
description = "an assembly"
items = [{ part = "P1", quantity = 2 }, { part = "GONE" }, { assembly = "ALSO-GONE", quantity = 3 }]
[[structure_type]]
type = "type-02"
items = [{ assembly = "A1" }]
"#)
    .unwrap();
    assert_eq!(
        library.missing_references(),
        vec![
            "assembly A1: part GONE not in the library",
            "assembly A1: assembly ALSO-GONE not in the library",
        ]
    );
    let bill = parts_bill(&typed_line(), &library);
    let gone = total(&bill, "GONE");
    assert!(gone.missing);
    assert_eq!(gone.description, NOT_IN_LIBRARY);
    assert_eq!(gone.quantity, 2.0);
    assert_eq!(total(&bill, "ALSO-GONE").quantity, 6.0);
    assert_eq!(total(&bill, "P1").quantity, 4.0);
    // No mass given: none, and said.
    assert_eq!(total(&bill, "P1").mass_kg, None);
    assert!(bill.mass().1.contains(&"P1".to_owned()));
    assert!(bill.notes.iter().any(
        |n| n.text == "T2: structure type type-02 (through A1): GONE not in the parts library"
    ));
    let csv = bill.totals_csv();
    assert!(
        csv.contains("GONE,NOT IN THE PARTS LIBRARY,,2,,2,T2;T4,yes\n"),
        "{csv}"
    );
}

#[test]
fn extension_adds_its_own() {
    let mut line = typed_line();
    line.structures
        .iter_mut()
        .find(|s| s.id == "T4")
        .unwrap()
        .extension = Some("+3".into());
    let library = lib(r#"
[[part]]
id = "B"
description = "body"
unit = "set"
mass = 100
[[part]]
id = "X"
description = "extension"
unit = "set"
mass = "500 g"
[[structure_type]]
type = "type-02"
items = [{ part = "B" }]
[[structure_type]]
type = "type-02"
extension = "+3"
items = [{ part = "X" }]
[[structure_type]]
type = "type-03"
extension = "+6"
items = [{ part = "X" }]
"#)
    .unwrap();
    let bill = parts_bill(&line, &library);
    assert_eq!(total(&bill, "B").quantity, 2.0);
    assert_eq!(total(&bill, "X").structures, vec!["T4"]);
    assert_eq!(total(&bill, "X").mass_kg, Some(0.5));
    let row = bill.rows.iter().find(|r| r.part == "X").unwrap();
    assert_eq!(row.source, "structure type type-02 extension +3");
    assert_eq!(row.extension.as_deref(), Some("+3"));
}

#[test]
fn refused_files() {
    let refused = |text: &str, words: &str| {
        let e = lib(text).unwrap_err();
        assert!(e.contains(words), "{e}");
    };
    refused("format = \"ohl-wire\"\n", "not a parts library");
    refused("version = 2\n", "newer than this program reads");
    refused(
        "[[part]]\nid = \"a b\"\ndescription = \"\"\nunit = \"pcs\"\n",
        "an id of letters",
    );
    refused(
        "[[part]]\nid = \"P\"\ndescription = \"\"\nunit = \" \"\n",
        "give its unit",
    );
    refused(
        "[[part]]\nid = \"P\"\ndescription = \"\"\nunit = \"pcs\"\nmass = \"3 lb\"\n",
        "unit lb",
    );
    refused(
        "[[part]]\nid = \"P\"\ndescription = \"\"\nunit = \"pcs\"\nmass = -1\n",
        "0 or more",
    );
    refused(
        "[[part]]\nid = \"P\"\ndescription = \"\"\nunit = \"pcs\"\n[[assembly]]\nid = \"P\"\ndescription = \"\"\n",
        "given twice",
    );
    refused(
        "[[assembly]]\nid = \"A\"\ndescription = \"\"\nitems = [{ part = \"P\", quantity = 0 }]\n",
        "above 0",
    );
    refused(
        "[[assembly]]\nid = \"A\"\ndescription = \"\"\nitems = [{ part = \"P\", assembly = \"B\" }]\n",
        "either part or assembly",
    );
    refused(
        "[[insulator]]\nid = \"I\"\n[[insulator]]\nid = \"I\"\n",
        "insulator I: given twice",
    );
    refused(
        "[[part]]\nid = \"P\"\ndescription = \"\"\nunit = \"pcs\"\ncolour = \"red\"\n",
        "unknown field",
    );
    refused(
        "[[part]]\nid = \"P\"\ndescription = \"\"\nunit = \"pcs\"\nkeys = { a = [1] }\n",
        "give a text or a number",
    );
    // A cycle, through another assembly.
    refused(
        "[[assembly]]\nid = \"A\"\ndescription = \"\"\nitems = [{ assembly = \"B\" }]\n\
         [[assembly]]\nid = \"B\"\ndescription = \"\"\nitems = [{ assembly = \"A\" }]\n",
        "holds itself: A → B → A",
    );
    // An id in two files.
    let e = PartsLibrary::from_texts(&[
        (
            "one.ohlparts".into(),
            "[[part]]\nid = \"P\"\ndescription = \"\"\nunit = \"pcs\"\n".into(),
        ),
        (
            "two.ohlparts".into(),
            "[[assembly]]\nid = \"P\"\ndescription = \"\"\n".into(),
        ),
    ])
    .unwrap_err();
    assert_eq!(e, "two.ohlparts: assembly P: given also in one.ohlparts");
}

#[test]
fn keys_and_masses() {
    assert_eq!(parse_mass("0.16 kg").unwrap(), 0.16);
    assert_eq!(parse_mass("160 g").unwrap(), 0.16);
    assert_eq!(parse_mass("1.2 t").unwrap(), 1200.0);
    assert_eq!(parse_mass("3").unwrap(), 3.0);
    let l = lib(
        "[[part]]\nid = \"P\"\ndescription = \"d\"\nunit = \"pcs\"\nkeys = { erp = 100234, ok = true, s = \"S-1\" }\n",
    )
    .unwrap();
    let p = &l.parts["P"].0;
    assert_eq!(p.keys["erp"], "100234");
    assert_eq!(p.keys["ok"], "true");
    assert_eq!(l.key_names(), vec!["erp", "ok", "s"]);
    assert_eq!(quantity_text(4.0), "4");
    assert_eq!(quantity_text(0.1 + 0.2), "0.3");
    assert_eq!(quantity_text(32.5), "32.5");
}

/// The exports: CSV columns and the exchange file's shape.
#[test]
fn exports() {
    let bill = parts_bill(&typed_line(), &example());
    let rows = bill.rows_csv();
    let header = rows.lines().next().unwrap();
    assert_eq!(
        header,
        format!(
            "{},key:drawing,key:erp,key:supplier",
            PartsBill::ROWS_HEADER
        )
    );
    let line = rows
        .lines()
        .find(|l| l.starts_with("T1,") && l.contains(",EX-EARTH-ROD,"))
        .unwrap();
    assert_eq!(
        line,
        "T1,main,type-01,,structure type type-01,EX-STRUCTURE-KIT;EX-EARTHING,EX-EARTH-ROD,\
         \"Earth rod, copper-bonded steel, 1.5 m\",pcs,4,11.600,,,900301,"
    );
    assert!(rows.contains(
        "\n# T5: structure type type-04 not in the parts library: its body not counted\n"
    ));
    let totals = bill.totals_csv();
    assert!(totals.lines().any(|l| l
        == "EX-BODY-02,\"Lattice body of a suspension structure, type 02, galvanised steel\",set,2,8400.000,2,T2;T4,,EX-D-0102,900102,"));
    let json = serde_json::to_value(bill.exchange()).unwrap();
    assert_eq!(json["format"], "ohl-parts-bill");
    assert_eq!(json["version"], 2);
    assert_eq!(json["scope"], "line");
    assert_eq!(json["totals"][0]["part"], "EX-ANCHOR-M30");
    assert_eq!(json["totals"][0]["keys"]["erp"], "900210");
    assert!(json["rows"][0]["via"].is_array());
    assert_eq!(json["notes"].as_array().unwrap().len(), 3);
    let text = bill.text();
    assert!(text.starts_with("Bill of parts of "), "{text}");
    assert!(text.contains("note: T7: structure type type-06"), "{text}");
}
