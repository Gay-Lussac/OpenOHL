// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! From level 2 to level 4 in one run (O49 stage 4), on the invented joint
//! of the bent plate's tests.

use std::time::Duration;

use super::*;
use crate::bent_plate_tests::{OVER, library};
use crate::joint_layout::{BoltArea, LayoutSettings};

fn table() -> ohl_structure_loads::LoadTable {
    ohl_structure_loads::LoadTable::from_csv(
        "case,load,at,label,transverse,longitudinal,vertical,source,evaluated_transverse,\
         evaluated_longitudinal,evaluated_vertical,missing,note\n\
         pull,,joint,N2,2000.0,1000.0,0.0,typed,,,,,\n",
    )
    .unwrap()
}

/// The bent plate's joint, its horizontals' orientation given the way
/// round any angle of their family takes it (the sizer tries the example
/// library's angles, not all of which the model takes as symmetric).
fn over() -> String {
    OVER.replace("orientation = \"y+z-\"", "orientation = \"z-y+\"")
}

fn go(settings: &Settings) -> Result<LevelFour, String> {
    let lib = library();
    let bolts = Default::default();
    let table = table();
    let text = over();
    let t = StructureType::parse(std::path::Path::new("over.ohls"), &text).unwrap();
    let layout = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    let cases = crate::cases_to_run(&table, &[], None);
    run(
        &Input {
            structure: &t,
            text: &text,
            dir: None,
            sections: &lib,
            bolts: &bolts,
            table: &table,
            recipes: &[],
            cases: &cases,
            layout: &layout,
        },
        settings,
        &Budget::new(),
        &|_| {},
    )
}

/// A level 3 file: sized, laid out, the rounds each said with their counts;
/// the best round is the one with the most joints whole (then the least
/// steel), its file the answer; the report says why the loop ended.
#[test]
fn a_level_3_file_is_sized_and_laid_out_in_rounds() {
    let r = go(&Settings::default()).unwrap();
    assert!(!r.rounds.is_empty() && r.rounds.len() <= DEFAULT_ROUNDS + 1);
    let best = &r.rounds[r.best];
    assert!(r.rounds.iter().all(|x| x.whole <= best.whole), "{r:?}");
    assert!(
        r.text.contains("[[plate]]") || best.whole == 0,
        "{}",
        r.text
    );
    let lines = summary(&r);
    assert!(lines[0].starts_with("level 2 to 4:"), "{lines:?}");
    assert!(lines[0].contains("ended: "), "{lines:?}");
    assert!(
        lines.iter().any(|l| l.starts_with("round 1: ")),
        "{lines:?}"
    );
    assert!(steel_mass(&r.level3, &library()).unwrap() > 0.0);
}

/// (Question 20) On the invented joint no round makes a joint whole: the
/// loop stops after two rounds in a row that gain none (after one with
/// `stop_without_gain` 1), said; without the stop (0) it goes on to the
/// most rounds; the rounds run are the same in each, and so is the best.
#[test]
fn the_loop_stops_after_rounds_that_gain_no_joint() {
    let counts = |x: &Round| (x.whole, x.left, x.mass.to_bits(), x.changed, x.floors);
    let off = go(&Settings {
        stop_without_gain: 0,
        ..Settings::default()
    })
    .unwrap();
    for n in [1, STOP_WITHOUT_GAIN] {
        let r = go(&Settings {
            stop_without_gain: n,
            ..Settings::default()
        })
        .unwrap();
        assert!(r.rounds.len() <= off.rounds.len(), "{r:?}");
        let a: Vec<_> = r.rounds.iter().map(counts).collect();
        let b: Vec<_> = off.rounds.iter().take(a.len()).map(counts).collect();
        assert_eq!(a, b);
        if r.ended.contains("gained no joint whole") {
            // The last n rounds each gained none over the best before.
            let k = r.rounds.len();
            for j in k - n..k {
                let before = r.rounds[..j].iter().map(|x| x.whole).max().unwrap();
                assert!(r.rounds[j].whole <= before, "{r:?}");
            }
        }
        if off.rounds.iter().all(|x| x.whole == 0) && off.rounds.len() > n + 1 {
            assert_eq!(r.rounds.len(), n + 1, "{r:?}");
            assert_eq!(r.best, 0);
        }
    }
}

/// (Question 22) Wider legs help only an end left for a fit, a clash or no
/// room; with the floors only there, a floor that did not pay is dropped
/// (said) and the run still ends with its best round; with them off the
/// rounds are the rule before's, the same each time.
#[test]
fn floors_only_where_wider_legs_help() {
    use crate::left_reasons::LeftReason as R;
    for r in [
        R::NotFitAfter,
        R::BoltsOffFlange,
        R::Clash,
        R::ClashLeft,
        R::PlateRunsInto,
        R::PullBack,
    ] {
        assert!(widening_helps(r), "{r:?}");
    }
    for r in [
        R::LegOffFlange,
        R::AxisOutOfFace,
        R::LegIntoFlange,
        R::InnerFace,
        R::TooShort,
        R::PartnerLeft,
        R::BoltsJoinNothing,
        R::GivenByHand,
        R::Form,
        R::PlateNotHeld,
        R::Other,
    ] {
        assert!(!widening_helps(r), "{r:?}");
    }
    let before = Settings {
        floors_where_helps: false,
        ..Settings::default()
    };
    let a = go(&before).unwrap();
    let b = go(&before).unwrap();
    assert_eq!(a.text, b.text);
    let helps = go(&Settings {
        floors_where_helps: true,
        ..before
    })
    .unwrap();
    assert!(helps.rounds.len() <= a.rounds.len() + 1, "{helps:?}");
    assert!(
        helps
            .rounds
            .iter()
            .all(|x| x.whole <= helps.rounds[helps.best].whole)
    );
    if helps.rounds.len() > 2 {
        assert!(
            helps
                .notes
                .iter()
                .any(|n| n.contains("floor(s) raised for it kept")),
            "{:?}",
            helps.notes
        );
    }
}

/// (Question 21) Orient angles before each layout: each round says the
/// angles it turned, and the run ends with its best round as before; off
/// (the default), no round turns an angle.
#[test]
fn orient_angles_before_each_layout() {
    let off = go(&Settings::default()).unwrap();
    assert!(!off.notes.iter().any(|n| n.contains("Orient angles")));
    let on = go(&Settings {
        orient: true,
        ..Settings::default()
    })
    .unwrap();
    assert!(
        on.notes
            .iter()
            .any(|n| n.starts_with("round 1: Orient angles")),
        "{:?}",
        on.notes
    );
    assert!(
        on.rounds
            .iter()
            .all(|x| x.whole <= on.rounds[on.best].whole)
    );
}

/// The estimate in words: under a minute in seconds, else minutes and
/// seconds.
#[test]
fn the_estimate_in_words() {
    assert_eq!(duration_words(22.4), "22 s");
    assert_eq!(duration_words(180.0), "3 min (180 s)");
}

/// No round after the first layout: one round, ended by the most rounds
/// (or every joint whole).
#[test]
fn no_more_rounds_than_asked() {
    let r = go(&Settings {
        rounds: 0,
        ..Settings::default()
    })
    .unwrap();
    assert_eq!(r.rounds.len(), 1, "{r:?}");
    assert!(
        r.ended.contains("most rounds") || r.ended.contains("whole"),
        "{}",
        r.ended
    );
}

/// A time limit of nothing: level 3 is not made, said (nothing to lay
/// out); the estimate grows with the rounds.
#[test]
fn the_time_limit_and_the_estimate() {
    let e = go(&Settings {
        time_limit: Duration::ZERO,
        ..Settings::default()
    })
    .unwrap_err();
    assert!(e.contains("time limit"), "{e}");
    let t = StructureType::parse(std::path::Path::new("over.ohls"), OVER).unwrap();
    assert!(estimate(&t, 3) > estimate(&t, 0));
    assert!(estimate(&t, 0) > 0.0);
}
