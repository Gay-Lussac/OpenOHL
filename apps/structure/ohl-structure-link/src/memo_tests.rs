// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of [`crate::memo`]: a run that keeps its repeated work and plans
//! side by side writes what a run that works everything out one after
//! another writes.

use std::collections::BTreeMap;

use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::joints_tests::library;
use crate::layout_run::{RunAsk, lay_out};

fn run(text: &str, s: &LayoutSettings) -> crate::LayoutRun {
    let lib = library();
    let bolts = Default::default();
    let ask = RunAsk {
        library: &lib,
        bolts: &bolts,
        settings: s,
        preset_fields: BTreeMap::new(),
        joints: None,
        replace_hand: false,
    };
    lay_out(text, &ask).unwrap()
}

/// A note without its measured seconds ("12.3 s").
fn untimed(note: &str) -> String {
    let mut out = String::new();
    let mut rest = note;
    while let Some(k) = rest.find(" s") {
        let head = &rest[..k];
        let digits = head
            .rfind(|c: char| !(c.is_ascii_digit() || c == '.'))
            .map_or(0, |p| p + 1);
        out.push_str(&head[..digits]);
        // (Seconds: a number, then " s" and no letter after it.)
        let after = rest[k + 2..].chars().next();
        if digits < head.len() && !after.is_some_and(char::is_alphabetic) {
            out.push_str("T s");
        } else {
            out.push_str(&head[digits..]);
            out.push_str(" s");
        }
        rest = &rest[k + 2..];
    }
    out.push_str(rest);
    out
}

/// What a run leaves: the file, each joint's outcome and the notes.
fn left(r: &crate::LayoutRun) -> (String, String, Vec<String>) {
    (
        r.text.clone(),
        format!("{:?}", r.joints),
        r.notes.iter().map(|n| untimed(n)).collect(),
    )
}

/// The same run with nothing kept, kept on one thread and kept on several:
/// the same file, the same outcome at every joint, the same notes — on an
/// invented body whose turns are weighed (the tower laid out several times,
/// L28) and on the same run again (a tower laid out before: its plates and
/// values taken out first).
#[test]
fn a_run_keeping_its_repeated_work_is_the_run_without() {
    let text = crate::own_turns_tests::body();
    let weighed = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    let plain = LayoutSettings {
        own_turns_weighed: false,
        flange_half: false,
        flange_quarter: false,
        ..weighed.clone()
    };
    for s in [&weighed, &plain] {
        let before = crate::memo::without(|| run(&text, s));
        crate::memo::set_threads(1);
        let one = run(&text, s);
        crate::memo::set_threads(4);
        let four = run(&text, s);
        crate::memo::set_threads(0);
        assert!(before.laid_out().count() > 0);
        assert_eq!(left(&one), left(&before));
        assert_eq!(left(&four), left(&before));
        // Again, on the file laid out.
        let again_before = crate::memo::without(|| run(&before.text, s));
        let again = run(&before.text, s);
        assert_eq!(left(&again), left(&again_before));
    }
}

#[test]
fn a_note_is_compared_without_its_seconds() {
    assert_eq!(
        untimed("laid out 2 more times (12.5 s, measured); 3 s"),
        "laid out 2 more times (T s, measured); T s"
    );
    assert_eq!(untimed("no time here"), "no time here");
    assert_eq!(untimed("3 splices, the same"), "3 splices, the same");
}
