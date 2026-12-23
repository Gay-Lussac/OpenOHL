// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! OHL XML carries what a structure stands on (decided 2026-12-23), there
//! and back; a line without it is written as before. Every name and number
//! here is INVENTED (the synthetic example line).

use ohl_io::ohlxml::{from_xml, to_xml};
use ohl_line::{GroundConfirmed, Line, StructureFoundation};

fn line() -> Line {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/synthetic-line/synthetic-line.ohl.json"
    ))
    .unwrap();
    Line::from_json(&text).unwrap()
}

#[test]
fn there_and_back() {
    let mut l = line();
    assert!(!to_xml(&l).contains("foundation"));
    let at = l.structures[2].position;
    let said = [
        StructureFoundation {
            foundation_type: Some("pad \"2.8\" & more".into()),
            ..Default::default()
        },
        StructureFoundation {
            ground: Some("BH-3".into()),
            ..Default::default()
        },
        StructureFoundation {
            foundation_type: Some("pad-3.4".into()),
            ground: Some("BH-4".into()),
            confirmed: Some(GroundConfirmed {
                ground: "BH-4".into(),
                at,
            }),
        },
    ];
    for (s, f) in l.structures.iter_mut().zip(said) {
        s.foundation = Some(Box::new(f));
    }
    let xml = to_xml(&l);
    let back = from_xml(&xml).unwrap();
    for (a, b) in l.structures.iter().zip(&back.structures) {
        assert_eq!(a.foundation, b.foundation, "{}", a.id);
    }
    assert_eq!(to_xml(&back), xml);
    let schema = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/schema/ohl-line.xsd"
    );
    let schema = std::fs::read_to_string(schema).unwrap();
    for name in ["foundation", "confirmed"] {
        let element = format!("<xs:element name=\"{name}\"");
        assert!(schema.contains(&element), "{name}");
    }
}

/// A structure that says nothing else: its foundation is not dropped.
#[test]
fn of_a_structure_with_nothing_else() {
    let mut l = line();
    let mut s = ohl_line::Structure::new("alone", [1.0, 2.0, 3.0]);
    s.foundation = Some(Box::new(StructureFoundation {
        ground: Some("BH-3".into()),
        ..Default::default()
    }));
    l.structures.push(s.clone());
    let back = from_xml(&to_xml(&l)).unwrap();
    let read = back.structures.iter().find(|x| x.id == "alone").unwrap();
    assert_eq!(read.foundation, s.foundation);
}

#[test]
fn what_cannot_be_kept_is_refused() {
    let mut l = line();
    l.structures[0].foundation = Some(Box::new(StructureFoundation {
        ground: Some("BH-3".into()),
        ..Default::default()
    }));
    let xml = to_xml(&l);
    for (from, to) in [
        ("ground=\"BH-3\"", "ground=\" \""),
        ("ground=\"BH-3\"", "soil=\"BH-3\""),
    ] {
        assert!(from_xml(&xml.replace(from, to)).is_err(), "{to}");
    }
}
