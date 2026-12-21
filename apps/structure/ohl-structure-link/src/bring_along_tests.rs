// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a copy names of the libraries, in another structure's: the same used
//! as it is, another of the name kept there and the copy's under a new name,
//! a missing one brought once; only what the paste names in the end.

use std::collections::BTreeSet;

use ohl_sections::SectionLibrary;
use ohl_structure_edit::clip::Clip;
use ohl_structures::bolts::BoltLibrary;
use ohl_structures::{LibraryItem, StructureType};

use crate::bring_along::{Brought, bring_along, with_used};
use crate::paste_part::copy_part;

const SECTIONS: &str = "format = \"ohl-sections\"\nversion = 1\nname = \"x\"\n\
    default_material = \"steel\"\n\
    [[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\nyield = \"235 MPa\"\n\
    [[section]]\nid = \"A\"\nshape = \"equal_angle\"\nh = \"50 mm\"\nt = \"5 mm\"\n\
    [[section]]\nid = \"B\"\nshape = \"equal_angle\"\nh = \"60 mm\"\nt = \"6 mm\"\n";

const BODY: &str = "id = \"S\"\nname = \"s\"\nkind = \"lattice\"\nversion = 39\n\
    [[node]]\nid = \"J1\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n\
    [[node]]\nid = \"J2\"\npoint = [\"0 m\", \"0 m\", \"2 m\"]\n\
    [[node]]\nid = \"J3\"\npoint = [\"1 m\", \"0 m\", \"2 m\"]\n\
    [[member]]\nid = \"M1\"\nnodes = [\"J1\", \"J2\"]\nsection = \"A\"\n\
    [[member]]\nid = \"M2\"\nnodes = [\"J2\", \"J3\"]\nsection = \"B\"\n\
    [[connection]]\nmember = \"M2\"\njoint = \"J2\"\nonto = \"M1\"\n\
    bolts = { count = 1, bolt = \"M16\" }\n";

fn parse(text: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap()
}

fn bolts(d: u32) -> BoltLibrary {
    BoltLibrary::parse(&format!(
        "format = \"ohl-bolts\"\nversion = 1\n[[bolt]]\nid = \"M16\"\ndiameter = \"{d} mm\"\n\
         hole = \"{} mm\"\ngrade = \"5.6\"\n",
        d + 2
    ))
    .unwrap()
}

/// Both members copied, as the text on the clipboard reads again.
fn copied() -> Clip {
    let members: BTreeSet<String> = ["M1", "M2"].map(str::to_owned).into();
    let mut c = copy_part(
        &BODY.parse().unwrap(),
        &parse(BODY),
        &members,
        &BTreeSet::new(),
    )
    .unwrap();
    let doc = SECTIONS.parse().unwrap();
    let lib = SectionLibrary::parse(SECTIONS).unwrap();
    with_used(&mut c, &[&doc], &lib, &bolts(16));
    Clip::read(&c.text()).unwrap()
}

fn bring(sections: &str, b: &BoltLibrary) -> Brought {
    let lib = SectionLibrary::parse(sections).unwrap();
    bring_along(&copied(), &parse(BODY), &lib, b).unwrap()
}

#[test]
fn the_same_libraries_bring_nothing() {
    let b = bring(SECTIONS, &bolts(16));
    let (text, t) = b.clip.structure().unwrap();
    assert_eq!(b.words(&t, false), Vec::<String>::new());
    assert_eq!(b.library_text(None, &text), Ok(None));
    assert!(b.notes.is_empty(), "{:?}", b.notes);
    assert!(text.contains("bolt = \"M16\""));
}

#[test]
fn a_missing_section_and_another_of_the_name_come_along_once() {
    // A with another thickness, B missing, the steel weaker.
    let there = SECTIONS
        .replace("t = \"5 mm\"", "t = \"4 mm\"")
        .replace("id = \"B\"", "id = \"C\"")
        .replace("235 MPa", "220 MPa");
    let b = bring(&there, &bolts(20));
    let (text, t) = b.clip.structure().unwrap();
    let section = |k: usize| t.members[k].section.clone().unwrap();
    assert_eq!((section(0).as_str(), section(1).as_str()), ("A-copy", "B"));
    assert_eq!(b.words(&t, false).len(), 3);
    let file = b.library_text(None, &text).unwrap().unwrap();
    let lib = SectionLibrary::parse(&file).unwrap();
    assert_eq!((lib.sections.len(), lib.materials.len()), (2, 1));
    assert_eq!(
        lib.section("B").unwrap().material.as_deref(),
        Some("steel-copy")
    );
    assert_eq!(
        lib.section("A-copy").unwrap().description,
        "Copied from structure S"
    );
    // The bolt is another there: its own values at the connection.
    assert_eq!(b.notes.len(), 1, "{:?}", b.notes);
    let c = &t.connections[0].bolts.as_ref().unwrap();
    assert_eq!(c.bolt, None);
    assert_eq!(c.diameter.unwrap().si(), 0.016);
    assert_eq!(c.grade.as_deref(), Some("5.6"));
    // With that file beside the first, a second paste finds them.
    let mut both = SectionLibrary::parse(&there).unwrap();
    both.sections.extend(lib.sections);
    both.materials.extend(lib.materials);
    let again = bring_along(&copied(), &parse(BODY), &both, &bolts(20)).unwrap();
    let (text, t) = again.clip.structure().unwrap();
    assert_eq!(t.members[0].section.as_deref(), Some("A-copy"));
    assert_eq!(again.library_text(Some(&file), &text), Ok(None));
    // Only what the pasted parts name is written.
    let less = text.replace("section = \"A-copy\"", "section = \"A\"");
    let file = b.library_text(None, &less).unwrap().unwrap();
    assert_eq!(SectionLibrary::parse(&file).unwrap().sections.len(), 1);
}
