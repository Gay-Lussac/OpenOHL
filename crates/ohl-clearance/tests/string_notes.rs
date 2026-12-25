// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A string without a weight or a wind area is said with the internal
//! clearances: the notes of the wires' solve
//! ([`ohl_clearance::solve_notes::of`]) come with the report.

use ohl_clearance::internal::{InternalRule, check};
use ohl_clearance::solve_notes::{NO_WEIGHT_PREFIX, NO_WIND_AREA_PREFIX};
use ohl_line::Line;

#[test]
fn the_internal_clearances_say_strings_without_values() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let file = root.join("examples/synthetic-line/synthetic-line.ohl.json");
    let mut line = Line::load(&file).unwrap();
    for s in line.structures.iter_mut().flat_map(|s| &mut s.strings) {
        (s.weight, s.wind_area) = (900.0, 0.9);
    }
    let said = |line: &Line| {
        let notes = check(
            line,
            &[],
            &[],
            &[],
            &[InternalRule::blank("invented")],
            &Default::default(),
            &ohl_core::budget::Budget::new().max_iterations(100),
        )
        .unwrap()
        .notes;
        [NO_WEIGHT_PREFIX, NO_WIND_AREA_PREFIX].map(|p| notes.iter().any(|n| n.starts_with(p)))
    };
    assert_eq!(said(&line), [false, false]);
    line.structures[1].strings[0].weight = 0.0;
    assert_eq!(said(&line), [true, false]);
    line.structures[1].strings[0].wind_area = 0.0;
    assert_eq!(said(&line), [true, true]);
}
