// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Ends a few degrees off their flange bolted flat (O44 L34,
//! decision 5, [`crate::LayoutSettings::pull_flat`]) on an invented joint: a
//! two-bolt bracing whose leg lies 4° off the leg's flange is bolted flat,
//! pulled in — no bent plate —, the pull-in said, recorded and drawn; more
//! than the angle, or more bolts than a light end's, or the setting off: a
//! plate bent by as much, as before. Since decision 19
//! (2026-11-29, [`crate::LayoutSettings::pull_flat_line`]) only a twist is
//! pulled in: the invented joint's leg is rolled, so the bracing's own
//! line runs 2.6° out of the flange's face — with the line's limit at
//! 2° (the default) the end goes onto the bent plate again, said; the
//! tests of the pull-in itself give the limit the pull-in's angle (as
//! before). A file laid out under a wider limit and run again under the
//! default is decided anew: its mark does not keep the end pulled in.

use crate::joint_layout::{LayoutSettings, NOT_PULLED_LINE, NOT_PULLED_WHY, PULLED_FLAT};
use crate::joints::joint_details;
use crate::joints_tests::library;
use crate::layout_run::{LayoutRecord, PULLED};
use crate::layout_run_tests::{d1_spoiled, parse, run};

/// The tests' settings with the line's own limit as wide as the pull-in
/// (the rule as before decision 19).
fn settings() -> LayoutSettings {
    LayoutSettings {
        pull_flat_line: crate::PULL_FLAT_START,
        ..crate::layout_run_tests::settings()
    }
}

/// Decision 19: the same end — its leg 4° off the flange, its
/// own line 2.6° out of the flange's face — is **not** pulled in with the
/// line's limit at the flatness (2°, the default): onto a plate bent by
/// as much, as before the pull-in, and the notes say why. A limit above
/// the line's angle: pulled in.
#[test]
fn an_end_whose_own_line_runs_out_of_the_face_gets_a_plate() {
    let text = d1_spoiled(4.0);
    // (On by default: the flatness.)
    assert!((LayoutSettings::default().pull_flat_line - crate::PULL_FLAT_LINE).abs() < 1e-12);
    assert!((crate::PULL_FLAT_LINE - crate::FLAT_OFF).abs() < 1e-12);
    let on = crate::layout_run_tests::settings();
    assert!((on.pull_flat_line - crate::PULL_FLAT_LINE).abs() < 1e-12);
    let r = run(&text, &on, Some(&["N2"]), false);
    let o = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(o.written, "{:?} {:?}", o.hand, r.notes);
    assert!(
        o.plan.ends.iter().all(|e| e.pulled.is_none()),
        "{:?}",
        o.plan
    );
    assert!(bent(&r.text) >= 1, "{:?}", r.notes);
    let note = o
        .plan
        .notes
        .iter()
        .find(|n| n.starts_with("D1: ") && n.contains(NOT_PULLED_LINE))
        .unwrap_or_else(|| panic!("no note: {:?}", o.plan.notes));
    assert!(note.contains("2.6° out of the face"), "{note}");
    assert!(note.contains("more than the 2.0°"), "{note}");
    let rec = LayoutRecord::of(&parse(&r.text));
    assert!(
        rec.ends
            .values()
            .all(|f| f.iter().all(|x| !x.starts_with(PULLED)))
    );
    // A run again: the same file.
    assert_eq!(run(&r.text, &on, Some(&["N2"]), false).text, r.text);
    // The limit at 3°: above the line's 2.6° — pulled in.
    let s = LayoutSettings {
        pull_flat_line: 3.0,
        ..crate::layout_run_tests::settings()
    };
    let r = run(&text, &s, Some(&["N2"]), false);
    let o = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(
        o.plan
            .ends
            .iter()
            .any(|e| e.member == "D1" && e.pulled.is_some()),
        "{:?}",
        o.plan
    );
}

/// Decision 19 reaches a file laid out before: an end a file
/// marks as pulled in under a wider limit (its line 2.6° out of the face)
/// is decided anew by a run under the default limit — the run's planning
/// copy has the mark taken out with the layout's other values, so the
/// joint details give the end as it lies —: onto a plate bent by as much,
/// the mark gone from the record, said in the notes.
#[test]
fn an_end_marked_as_pulled_in_under_a_wider_limit_is_decided_anew() {
    let text = d1_spoiled(4.0);
    let wide = run(&text, &settings(), Some(&["N2"]), false);
    let rec = LayoutRecord::of(&parse(&wide.text));
    assert!(
        rec.ends
            .iter()
            .any(|((m, _), f)| m == "D1" && f.iter().any(|x| x.starts_with(PULLED))),
        "{:?}",
        rec.ends
    );
    assert_eq!(bent(&wide.text), 0);
    let on = crate::layout_run_tests::settings();
    let r = run(&wide.text, &on, Some(&["N2"]), false);
    let o = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(o.written, "{:?} {:?}", o.hand, r.notes);
    assert!(
        o.plan.ends.iter().all(|e| e.pulled.is_none()),
        "{:?}",
        o.plan
    );
    assert!(
        o.plan
            .notes
            .iter()
            .any(|n| n.starts_with("D1: ") && n.contains(NOT_PULLED_LINE)),
        "{:?}",
        o.plan.notes
    );
    assert!(bent(&r.text) >= 1, "{:?}", r.notes);
    let rec = LayoutRecord::of(&parse(&r.text));
    assert!(
        rec.ends
            .values()
            .all(|f| f.iter().all(|x| !x.starts_with(PULLED)))
    );
    // The same file as the run from the file never laid out.
    assert_eq!(r.text, run(&text, &on, Some(&["N2"]), false).text);
}

/// The bent plates of a written file.
fn bent(text: &str) -> usize {
    parse(text)
        .plates
        .iter()
        .filter(|p| p.bend.is_some())
        .count()
}

#[test]
fn an_end_four_degrees_off_is_bolted_flat_pulled_in() {
    let text = d1_spoiled(4.0);
    let r = run(&text, &settings(), Some(&["N2"]), false);
    let o = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(o.written, "{:?} {:?}", o.hand, r.notes);
    let e = o
        .plan
        .ends
        .iter()
        .find(|e| e.member == "D1")
        .unwrap_or_else(|| panic!("D1 not laid out: {:?} {:?}", o.plan, r.notes));
    // Planned as an end lying flat, the angle kept: more than the
    // flatness, at most the pull-in's.
    let deg = e.pulled.expect("pulled in");
    assert!(
        deg > crate::FLAT_OFF && deg <= crate::PULL_FLAT_START,
        "{deg}"
    );
    // No plate bent or in its own plane for it.
    assert!(
        o.plan.plates.iter().all(|p| p.own.is_none()),
        "{:?}",
        o.plan
    );
    assert_eq!(bent(&r.text), 0, "{}", r.text);
    // Said, with the three parts of NOT ON THE SAFE SIDE.
    let note = r
        .notes
        .iter()
        .chain(o.plan.notes.iter())
        .find(|n| n.starts_with("D1: ") && n.contains(PULLED_FLAT))
        .unwrap_or_else(|| panic!("no note: {:?} {:?}", r.notes, o.plan.notes));
    for part in [
        "NOT ON THE SAFE SIDE",
        "is in no check",
        "can reach yield",
        "safe where",
    ] {
        assert!(note.contains(part), "{note}");
    }
    // Recorded with its angle.
    let t = parse(&r.text);
    let rec = LayoutRecord::of(&t);
    let fields = &rec.ends[&("D1".to_owned(), "N2".to_owned())];
    let mark = fields
        .iter()
        .find_map(|f| f.strip_prefix(PULLED))
        .unwrap_or_else(|| panic!("{fields:?}"));
    assert!((mark.parse::<f64>().unwrap() - deg).abs() < 0.06, "{mark}");
    // Drawn lying flat: its leg on the face, its direction in the flange's
    // plane, nothing clashing; the pull-in said at the end.
    let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let d1 = j.arrivals.iter().find(|a| a.member == "D1").unwrap();
    assert!(
        d1.pulled.is_some_and(|p| (p - deg).abs() < 0.06),
        "{deg} {:?}",
        d1.pulled
    );
    assert!(d1.flat.is_some_and(|f| f.off < 0.01), "{:?}", d1.flat);
    assert!(
        d1.notes.iter().any(|n| n.contains("pulled in")),
        "{:?}",
        d1.notes
    );
    assert!(
        !d1.problems
            .iter()
            .any(|p| matches!(p.0, crate::Problem::NotFlat { .. })),
        "{:?}",
        d1.problems
    );
    assert!(!d1.misfit, "{:?}", d1.notes);
    assert!(j.clashes.is_empty(), "{:?}", j.clashes);
    // Before the run the same end is drawn as it lies: off, said.
    let d0 = joint_details(&text, &library(), &Default::default()).unwrap();
    let a0 = d0
        .joint("N2")
        .unwrap()
        .arrivals
        .iter()
        .find(|a| a.member == "D1")
        .unwrap();
    assert!(a0.pulled.is_none());
    // The member's own line is not changed: only the end as drawn here.
    let cos: f64 = (0..3).map(|i| a0.direction[i] * d1.direction[i]).sum();
    assert!(cos.acos().to_degrees() <= deg + 0.05, "{cos}");
    // A run again: the same file.
    assert_eq!(run(&r.text, &settings(), Some(&["N2"]), false).text, r.text);
    let all = run(&text, &settings(), None, false);
    assert_eq!(run(&all.text, &settings(), None, false).text, all.text);
}

#[test]
fn the_angle_at_nought_gives_the_bent_plate_of_before() {
    let text = d1_spoiled(4.0);
    let s = LayoutSettings {
        pull_flat: 0.0,
        ..settings()
    };
    let r = run(&text, &s, Some(&["N2"]), false);
    let o = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(
        o.plan.ends.iter().all(|e| e.pulled.is_none()),
        "{:?}",
        o.plan
    );
    assert!(
        !r.notes.iter().any(|n| n.contains(PULLED_FLAT)),
        "{:?}",
        r.notes
    );
    assert!(bent(&r.text) >= 1, "{:?} {}", r.notes, r.text);
    let rec = LayoutRecord::of(&parse(&r.text));
    assert!(
        rec.ends
            .values()
            .all(|f| f.iter().all(|x| !x.starts_with(PULLED)))
    );
}

#[test]
fn farther_off_than_the_angle_or_with_more_bolts_it_is_not_pulled_in() {
    // 8° off: beyond the 5° — the plate bent by as much, as before.
    let r = run(&d1_spoiled(8.0), &settings(), Some(&["N2"]), false);
    let o = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(
        o.plan.ends.iter().all(|e| e.pulled.is_none()),
        "{:?}",
        o.plan
    );
    assert!(bent(&r.text) >= 1, "{:?}", r.notes);
    // 4° off, but a light end is one of at most one bolt here: not pulled in.
    let s = LayoutSettings {
        pull_flat_bolts: 1,
        ..settings()
    };
    let r = run(&d1_spoiled(4.0), &s, Some(&["N2"]), false);
    let o = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(
        o.plan.ends.iter().all(|e| e.pulled.is_none()),
        "{:?}",
        o.plan
    );
    assert!(bent(&r.text) >= 1, "{:?}", r.notes);
}

/// A mark gone stale — the member turned by hand since, its end now far
/// off — is not drawn flat: the end as it lies, said.
#[test]
fn a_stale_mark_draws_the_end_as_it_lies() {
    let r = run(&d1_spoiled(4.0), &settings(), Some(&["N2"]), false);
    // (The run turned D1 and D2 by about 3° each way; ten degrees more.)
    let turned = r
        .text
        .replace("roll = \"3.07 deg\"", "roll = \"13.07 deg\"")
        .replace("roll = \"-3.07 deg\"", "roll = \"-13.07 deg\"");
    assert_ne!(turned, r.text);
    let d = joint_details(&turned, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    for m in ["D1", "D2"] {
        let a = j.arrivals.iter().find(|a| a.member == m).unwrap();
        assert!(a.pulled.is_none(), "{:?} {:?}", a.pulled, a.flat);
        assert!(a.flat.is_some_and(|f| f.off > 5.0), "{:?}", a.flat);
        assert!(
            a.notes.iter().any(|n| n.contains("drawn as it lies")),
            "{:?}",
            a.notes
        );
    }
}

/// An end left with its leg at most the pull-in's angle off its flange
/// says at the end of its row which of the pull-in's rules refused it
/// ([`LayoutSettings::pull_refused_said`], on by default): here its own
/// line, 2.6° out of the flange's face against the 2° of decision 19 —
/// and with a light end taken as one of at most one bolt, its bolts. Off:
/// the row as before. Words only: the same ends laid out either way.
#[test]
fn an_end_left_a_few_degrees_off_says_which_rule_refused_the_pull_in() {
    let text = d1_spoiled(4.0);
    // (No bent plates and none welded: the end refused the pull-in is left
    // for a hand detail.)
    assert!(LayoutSettings::default().pull_refused_said, "on by default");
    let on = LayoutSettings {
        bent_plates: false,
        small_bends: false,
        own_plane_welded: false,
        pull_refused_said: true,
        ..crate::layout_run_tests::settings()
    };
    let row = |s: &LayoutSettings| {
        let r = run(&text, s, Some(&["N2"]), false);
        let o = r.joints.iter().find(|j| j.joint == "N2").unwrap();
        let h = o
            .hand
            .iter()
            .chain(&o.plan.hand)
            .find(|h| h.starts_with("D1: its bolted leg lies"))
            .unwrap_or_else(|| panic!("no row: {:?} {:?}", o.hand, o.plan.hand))
            .clone();
        (h, o.plan.ends.len())
    };
    let (h, n) = row(&on);
    assert!(
        h.ends_with(
            " (not bolted flat, pulled in, though at most 5° off: its own line runs 2.6° out \
             of the flange's face, more than the 2.0° an end's line may (the detailing \
             practice's `limits.pull_in_line_deg`))"
        ),
        "{h}"
    );
    assert!(h.contains(NOT_PULLED_WHY));
    let (h1, n1) = row(&LayoutSettings {
        pull_flat_bolts: 1,
        ..on.clone()
    });
    assert!(
        h1.ends_with(": its 2 bolts are more than the 1 an end pulled in may have)"),
        "{h1}"
    );
    let (h0, n0) = row(&LayoutSettings {
        pull_refused_said: false,
        ..on.clone()
    });
    assert!(!h0.contains(NOT_PULLED_WHY), "{h0}");
    assert_eq!(format!("{h0}{}", &h[h0.len()..]), h);
    assert_eq!((n, n1), (n0, n0));
}
