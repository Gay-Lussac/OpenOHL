// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A joint's detail copied as text and pasted: the same as from the
//! structure itself, in another structure too; other text, and a copy of a
//! newer program, refused by name.

use std::collections::BTreeSet;

use ohl_structure_edit::clip::{Clip, What};
use ohl_structures::{LibraryItem, StructureType};

use crate::apply_detail_tests::mirror_body;
use crate::clip_joint::copy_joint;
use crate::joints_tests::library;
use crate::use_detail::{UseAsk, use_detail, use_detail_plan};

const LEVELS: [(f64, f64); 4] = [(0.0, 2.2), (3.0, 1.9), (6.0, 1.6), (8.5, 1.35)];

fn parse(text: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap()
}

fn copied(text: &str, joint: &str) -> Clip {
    copy_joint(&text.parse().unwrap(), &parse(text), joint).unwrap()
}

/// J10 with two braces bolted by hand, a plate given with its thickness.
fn by_hand() -> String {
    let mut s = mirror_body(&LEVELS);
    for (m, along) in [("D10", 90.0), ("E13", 90.0)] {
        s.push_str(&format!(
            "\n[[connection]]\nmember = \"{m}\"\njoint = \"J10\"\nonto = \"L10\"\n\
             bolts = {{ count = 1, diameter = \"16 mm\" }}\n\
             bolt_points = [[\"{along} mm\", \"30 mm\"]]\ncut = \"58 mm\"\n"
        ));
    }
    s
}

#[test]
fn a_copy_as_text_is_pasted_as_from_the_structure_itself() {
    let (lib, bolts) = (library(), Default::default());
    let ask = UseAsk {
        sections: &lib,
        bolts: &bolts,
        dir: None,
        limit_deg: 10.0,
        sizes: false,
        only: None,
    };
    let text = by_hand();
    let clip = copied(&text, "J10");
    // Through the clipboard: the same copy, said small.
    let sent = clip.text();
    assert!(
        sent.starts_with("format = \"ohl-structure-clip\""),
        "{sent}"
    );
    assert!(sent.len() < text.len());
    let read = Clip::read(&sent).unwrap();
    assert_eq!((read.what, read.of.as_str()), (What::Joint, "J10"));
    assert_eq!(read.text(), sent);
    let (from, _) = read.structure().unwrap();
    // Onto the bare body and as from the whole structure.
    let bare = mirror_body(&LEVELS);
    let after = |from: &str| {
        let p = use_detail_plan(&bare, (from, "J10"), &ask).unwrap();
        let at: BTreeSet<String> = p.uses.iter().map(|u| u.joint.clone()).collect();
        assert_eq!(at.len(), 8, "{:?}", p.left);
        let words: Vec<String> = p.uses.iter().map(|u| u.fit_words()).collect();
        (
            words,
            use_detail(&bare, (from, "J10"), &ask, &p, &at).unwrap(),
        )
    };
    assert_eq!(after(&from), after(&text));
}

#[test]
fn what_is_not_a_copy_is_refused_by_name() {
    let sent = copied(&by_hand(), "J10").text();
    for (text, why) in [
        ("L10\tJ10".to_owned(), "holds no OHL-Structure copy"),
        (by_hand(), "holds no OHL-Structure copy"),
        (
            sent.replacen("version = 1\n", "version = 9\n", 1),
            "copy format 9",
        ),
        (
            sent.replacen("what = \"joint\"", "what = \"face\"", 1),
            "a copy of \"face\"",
        ),
        (
            {
                let k = sent.find("structure_version = ").unwrap() + 20;
                let end = k + sent[k..].find('\n').unwrap();
                format!("{}999{}", &sent[..k], &sent[end..])
            },
            "structure file version 999",
        ),
    ] {
        let e = Clip::read(&text).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    let bare = mirror_body(&LEVELS);
    let e = copy_joint(&bare.parse().unwrap(), &parse(&bare), "J10").unwrap_err();
    assert!(e.contains("no detail to copy yet"), "{e}");
}
