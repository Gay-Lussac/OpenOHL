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
