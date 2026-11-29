// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The earlier layout at the joints a run leaves (O44 L34, decision 16):
//! listed always, kept by default, taken out only when asked — its plates
//! and the layout's values at the member ends, values given by hand kept —
//! and said in the run's notes.

use crate::earlier_layout::{KEPT_NOTE, TAKEN_OUT_NOTE, counts, take_out};
use crate::joint_layout::LayoutSettings;
use crate::joints_tests::library;
use crate::layout_run::{LayoutRecord, RunAsk};
use crate::layout_run_tests::{k_brace, parse, run, settings};

/// The K-brace's lower diagonal alone, with six bolts, the leg's upper
/// piece of another section (so that the run joins nothing there: a splice
/// is only proposed): D1 goes onto a plate, pulled back.
fn on_a_plate() -> String {
    let text = k_brace()
        .replace(
            "nodes = [\"N2\", \"N3\"]\nsection = \"EA-61x7\"",
            "nodes = [\"N2\", \"N3\"]\nsection = \"UA-83x52x6\"",
        )
        .replace(
            "[[member]]\nid = \"D2\"\nnodes = [\"N5\", \"N2\"]\nsection = \"EA-61x7\"\n\
             orientation = \"z-y-\"\ndesign = { class = \"bracing\" }\n",
            "",
        )
        .replace(
            "design = { class = \"bracing\" }",
            "design = { class = \"bracing\", bolts = { diameter = \"16 mm\", count = 6 } }",
        );
    assert!(!text.contains("\"D2\"") && text.matches("count = 6").count() == 1);
    assert!(text.contains("UA-83x52x6"));
    text
}

/// The settings of a run that leaves N2: no end may be pulled back (1 mm
/// at most), so D1's six bolts do not pass the leg's flange.
fn leaving() -> LayoutSettings {
    LayoutSettings {
        pull_back: 0.001,
        ..settings()
    }
}

/// A file laid out before (N2: D1 on a plate; D1's end said restrained
/// by hand since), run again with settings that leave N2. By default the
/// earlier layout stays in the file — the same plates, the same values —
/// and the run lists it (its plates, the member end) and says so in its
/// notes. Asked to take it out, the run removes the plates and the
/// layout's values at the end, keeps the value given by hand, keeps N2
/// listed for a hand detail with why, no longer names it among the joints
/// laid out, and says what went. A run again with the first settings lays
/// the joint out as the first run did.
#[test]
fn the_earlier_layout_is_kept_by_default_and_taken_out_only_when_asked() {
    let text = on_a_plate();
    let first = run(&text, &settings(), Some(&["N2"]), false);
    let n2 = first.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(n2.written, "{:?}", n2.hand);
    assert!(first.earlier.is_empty() && !first.earlier_out);
    let t1 = parse(&first.text);
    let plates: Vec<String> = t1.plates.iter().map(|p| p.id.clone()).collect();
    assert!(!plates.is_empty(), "{}", first.text);
    let onto = t1.connection("D1", "N2").unwrap().onto.clone();
    assert!(onto.as_ref().is_some_and(|o| plates.contains(o)));
    assert!(t1.connection("D1", "N2").unwrap().cut.is_some());
    // D1's end said restrained by hand since (the user's value: not one
    // of the layout's fields).
    let mut doc: toml_edit::DocumentMut = first.text.parse().unwrap();
    {
        let conns = doc["connection"].as_array_of_tables_mut().unwrap();
        let c = conns
            .iter_mut()
            .find(|c| c["member"].as_str() == Some("D1") && c["joint"].as_str() == Some("N2"))
            .unwrap();
        c["restrained"] = toml_edit::value(true);
    }
    let laid = doc.to_string();

    // Kept by default: the file's steel as it was, the list, the note.
    let kept = run(&laid, &leaving(), Some(&["N2"]), false);
    let n2 = kept.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(!n2.written, "{:?}", n2.plan);
    assert!(!kept.earlier_out);
    assert_eq!(kept.earlier.len(), 1, "{:?}", kept.earlier);
    let e = &kept.earlier[0];
    assert_eq!(e.joint, "N2");
    assert_eq!(e.plates, plates);
    assert_eq!(e.ends, ["D1"]);
    assert_eq!(counts(&kept.earlier), (plates.len(), 1));
    assert_eq!(
        e.words(),
        format!(
            "N2: plate{} {}; the end of D1",
            if plates.len() == 1 { "" } else { "s" },
            plates.join(", ")
        )
    );
    let tk = parse(&kept.text);
    assert_eq!(tk.plates.len(), plates.len());
    assert_eq!(tk.connection("D1", "N2").unwrap().onto, onto);
    let said = format!("{} plate(s)", plates.len());
    assert!(
        kept.notes.iter().any(|n| n.starts_with(KEPT_NOTE)
            && n.contains(&said)
            && n.contains("1 member end(s)")
            && n.contains("N2")),
        "{:?}",
        kept.notes
    );

    // Asked: taken out, said; the hand value kept.
    let ask_out = LayoutSettings {
        take_out_left: true,
        ..leaving()
    };
    let out = run(&laid, &ask_out, Some(&["N2"]), false);
    assert!(out.earlier_out);
    assert_eq!(out.earlier, kept.earlier);
    let to = parse(&out.text);
    assert!(to.plates.is_empty(), "{}", out.text);
    let d1 = to.connection("D1", "N2").expect("D1's hand value");
    assert_eq!(d1.restrained, Some(true));
    assert!(
        d1.onto.is_none() && d1.bolts.is_none() && d1.cut.is_none(),
        "{d1:?}"
    );
    let rec = LayoutRecord::of(&to);
    assert!(!rec.joints.contains("N2"));
    assert!(rec.hand.contains_key("N2"), "{:?}", rec.hand);
    assert!(rec.made.is_empty() && rec.ends.is_empty() && rec.provisional.is_empty());
    assert!(
        out.notes.iter().any(|n| n.starts_with(TAKEN_OUT_NOTE)
            && n.contains(&said)
            && n.contains("1 member end(s)")),
        "{:?}",
        out.notes
    );
    assert!(!out.notes.iter().any(|n| n.starts_with(KEPT_NOTE)));

    // The same from the kept run's result (the window's Apply), once.
    let lib = library();
    let bolts = Default::default();
    let s = leaving();
    let ask = RunAsk {
        library: &lib,
        bolts: &bolts,
        settings: &s,
        preset_fields: Default::default(),
        joints: Some(["N2".to_owned()].into()),
        replace_hand: false,
    };
    let after = take_out(kept.clone(), &ask).unwrap();
    assert_eq!(after.text, out.text);
    assert_eq!(take_out(after.clone(), &ask).unwrap(), after);

    // Nothing more to take out on a run again; the first settings lay the
    // joint out again.
    let again = run(&out.text, &ask_out, Some(&["N2"]), false);
    assert!(again.earlier.is_empty());
    assert_eq!(again.text, out.text);
    let back = run(&out.text, &settings(), Some(&["N2"]), false);
    let n2 = back.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(n2.written, "{:?}", n2.hand);
    assert_eq!(parse(&back.text).plates.len(), plates.len());
}

/// A joint the run writes is never in the list, whatever is left at it:
/// the run itself replaced the earlier layout there.
#[test]
fn a_joint_the_run_writes_is_not_listed() {
    let first = run(&on_a_plate(), &settings(), Some(&["N2"]), false);
    let s = LayoutSettings {
        take_out_left: true,
        ..settings()
    };
    let again = run(&first.text, &s, Some(&["N2"]), false);
    assert!(again.earlier.is_empty() && !again.earlier_out);
    assert_eq!(again.text, first.text);
}
