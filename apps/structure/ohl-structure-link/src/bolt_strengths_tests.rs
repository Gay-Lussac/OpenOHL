// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A bolt's strength that is not its grade's, said in the results; and the
//! old bolt's values never left with the new one.

use ohl_structures::bolts::BoltLibrary;
use ohl_structures::{LibraryItem, StructureType};
use toml_edit::DocumentMut;

use crate::bolt_strengths::notes;
use crate::sizing_bolts::{BoltPick, set_bolts};
use crate::sizing_tests::{TRUSS, library};

const PLAIN: &str = "bolts = { diameter = \"16 mm\", count = 2 }";

fn said(text: &str, bolts: &BoltLibrary) -> Vec<String> {
    let t = StructureType::parse(std::path::Path::new("t.ohls"), text).unwrap();
    let model = crate::model_of(&t, text, None, &library()).unwrap();
    notes(&t, &model, bolts)
}

/// Every member's bolts `with` in their design data.
fn truss(with: &str) -> String {
    TRUSS.replace(
        PLAIN,
        &format!("bolts = {{ diameter = \"16 mm\", count = 2, {with} }}"),
    )
}

#[test]
fn a_strength_that_is_not_its_grades_is_said() {
    let none = BoltLibrary::default();
    for right in [
        "grade = \"8.8\"",
        "ultimate = \"800 MPa\"",
        "ultimate = \"800 MPa\", grade = \"8.8\"",
        // Of no table here: known to its library only.
        "ultimate = \"770 MPa\", grade = \"7.7\"",
    ] {
        assert!(said(&truss(right), &none).is_empty(), "{right}");
    }
    let above = said(&truss("ultimate = \"800 MPa\", grade = \"5.6\""), &none);
    assert_eq!(above.len(), 1, "{above:?}");
    assert!(above[0].starts_with(
        "NOT ON THE SAFE SIDE: bolts of grade 5.6 written with an ultimate strength of 800 MPa, \
         the grade's is 500 MPa (SIA 263:2013"
    ));
    assert!(above[0].contains("6 member(s) (AC, CE, BD, CD, BC, DE)"));
    assert!(
        above[0].contains("OHL-Structure, Design › Bolt grade…"),
        "{above:?}"
    );
    let below = said(&truss("ultimate = \"20 MPa\", grade = \"5.6\""), &none);
    assert!(
        below.len() == 1 && below[0].starts_with("bolts of grade 5.6"),
        "{below:?}"
    );
    assert!(below[0].contains("on the safe side"), "{below:?}");
    // The Bolt grade command gives them its strength: what it says to do.
    let mut doc: DocumentMut = truss("ultimate = \"800 MPa\", grade = \"5.6\"")
        .parse()
        .unwrap();
    let ids: Vec<String> = (["AC", "CE", "BD", "CD", "BC", "DE"].iter())
        .map(|s| s.to_string())
        .collect();
    let g = (ohl_structures::bolts::StandardGrade::sia263("5.6").unwrap()).record();
    ohl_structure_edit::edits::set_bolt_grade(&mut doc, &ids, Some(&g)).unwrap();
    assert!(said(&doc.to_string(), &none).is_empty());
}

/// Bolts at a member's end without a strength of their own take the
/// member's, but not where their grade is another (2026-12-26): their shear
/// not checked, said. Taken where the member's bolts name no grade: said
/// where such a bolt holds less.
#[test]
fn an_end_taking_the_strength_of_another_grade_is_said() {
    let mut lib = BoltLibrary::parse(
        "format = \"ohl-bolts\"\nversion = 1\n[[bolt]]\nid = \"B\"\ndiameter = \"20 mm\"\n\
         grade = \"5.6\"\n",
    )
    .unwrap();
    let text = |bolts: &str| {
        format!(
            "{}\n[[connection]]\nmember = \"BD\"\njoint = \"B\"\nbolts = {{ {bolts} }}\n",
            truss("ultimate = \"800 MPa\", grade = \"8.8\"").replacen(
                "kind = \"lattice\"",
                "kind = \"lattice\"\njoint_details = true",
                1
            )
        )
    };
    for bolts in [
        "count = 2, bolt = \"B\"",
        "count = 2, diameter = \"20 mm\", grade = \"5.6\"",
    ] {
        let s = said(&text(bolts), &lib);
        assert_eq!(s.len(), 1, "{s:?}");
        assert!(s[0].starts_with(
            "NOT ON THE SAFE SIDE: bolts of grade 5.6 at 1 member end(s) (BD at B) without a \
             strength of their own, on members whose bolts are 8.8: that strength is not theirs, \
             and their shear is not checked."
        ));
        let ungraded = text(bolts).replace(
            "ultimate = \"800 MPa\", grade = \"8.8\"",
            "ultimate = \"800 MPa\"",
        );
        let s = said(&ungraded, &lib);
        assert_eq!(s.len(), 1, "{s:?}");
        assert!(s[0].starts_with(
            "NOT ON THE SAFE SIDE: bolts of grade 5.6 at 1 member end(s) (BD at B) without a \
             strength of their own: the check takes that of the member's own bolts, 800 MPa"
        ));
    }
    // A grade whose strength is not below the member's: the member's kept as
    // a lower bound, by both codes, so not said as not checked.
    let s = said(
        &text("count = 2, diameter = \"20 mm\", grade = \"10.9\""),
        &lib,
    );
    assert!(
        s.len() == 1
            && s[0].starts_with("bolts of grade 10.9 at 1 member end(s) (BD at B)")
            && s[0].contains("the check keeps the f_ub of these as a lower bound"),
        "{s:?}"
    );
    // The member's shear capacity alone: whether it is one, the code says.
    let capacity = text("count = 2, diameter = \"20 mm\", grade = \"10.9\"")
        .replace("ultimate = \"800 MPa\"", "shear_capacity = \"60 kN\"");
    let s = said(&capacity, &lib);
    assert!(
        s.len() == 1 && s[0].contains("where by its code one of the end's bolts carries"),
        "{s:?}"
    );
    for right in [
        "count = 2, diameter = \"20 mm\", grade = \"8.8\"",
        "count = 2, diameter = \"20 mm\"",
    ] {
        assert!(said(&text(right), &lib).is_empty(), "{right}");
    }
    lib.bolts[0].ultimate = Some(ohl_core::units::Stress::from_si(500e6));
    assert!(said(&text("count = 2, bolt = \"B\""), &lib).is_empty());
    // A library bolt of 1000 MPa without a grade, 8.8 typed: said.
    lib.bolts[0].grade = None;
    lib.bolts[0].ultimate = Some(ohl_core::units::Stress::from_si(1000e6));
    let s = said(&text("count = 2, bolt = \"B\", grade = \"8.8\""), &lib);
    assert_eq!(s.len(), 1, "{s:?}");
    assert!(
        s[0].starts_with("NOT ON THE SAFE SIDE: grade 8.8 typed for bolt B of the library")
            && s[0].contains("gives it 1000 MPa and no grade, the grade's strength is 800 MPa"),
        "{s:?}"
    );
    assert!(said(&text("count = 2, bolt = \"B\", grade = \"10.9\""), &lib).is_empty());
}

/// A larger bolt written: its own values, the old bolt's removed where it
/// gives none, the connection's kept; a grade set on the old bolt gone
/// unless it is the new one's too.
#[test]
fn nothing_of_the_old_bolt_stays() {
    let old = "ultimate = \"800 MPa\", grade = \"8.8\", hole = \"17 mm\", \
               shear_capacity = \"60 kN\", shear_planes = 2, holes = 2";
    let text = format!(
        "{}\n[[bolt_grade]]\ngrade = \"8.8\"\nultimate = \"800 MPa\"\n",
        truss(old).replace("group = \"top\"", "group = \"top\"\nbolt_grade = \"8.8\"")
    );
    let pick = BoltPick {
        count: 3,
        diameter: 0.020,
        hole: None,
        shear_capacity: None,
        ultimate: Some(500e6),
        bolt: Some("M20-5.6".into()),
        grade: Some("5.6".into()),
    };
    let after = |pick: &BoltPick| {
        let mut doc: DocumentMut = text.parse().unwrap();
        assert!(set_bolts(&mut doc, "BD", pick, None));
        let text = doc.to_string();
        let t = StructureType::parse(std::path::Path::new("t.ohls"), &text).unwrap();
        let m = crate::model_of(&t, &text, None, &library()).unwrap();
        let d = &m.members.iter().find(|m| m.id == "BD").unwrap().design;
        (d.bolts.unwrap(), d.bolt_grade.is_some())
    };
    let (b, set) = after(&pick);
    assert!(!set);
    assert_eq!((b.count, b.hole, b.shear_capacity), (3, None, None));
    assert_eq!(b.ultimate, Some(500e6));
    assert_eq!(b.grade.unwrap().name(), "5.6");
    assert_eq!((b.shear_planes, b.holes), (2, Some(2)));
    // The library gives no strength: none is left.
    let bare = BoltPick {
        ultimate: None,
        shear_capacity: Some(90e3),
        ..pick.clone()
    };
    let (b, _) = after(&bare);
    assert_eq!((b.ultimate, b.shear_capacity), (None, Some(90e3)));
    // Of the grade set: it stays; of the same name and another strength: not.
    let same = BoltPick {
        ultimate: Some(800e6),
        grade: Some("8.8".into()),
        ..pick.clone()
    };
    assert!(after(&same).1);
    let weaker = BoltPick {
        ultimate: Some(780e6),
        ..same
    };
    let (b, set) = after(&weaker);
    assert!(!set && b.ultimate == Some(780e6), "{b:?}");
}
