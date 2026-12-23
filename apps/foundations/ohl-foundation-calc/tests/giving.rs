// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a foundation gives under a structure: which states of its feet are
//! calculated.

use ohl_foundation_calc::giving::states;

/// The states: one foot soft; up to four feet every one; of more the ends
/// that are said.
#[test]
fn the_states_of_the_feet() {
    assert_eq!(states(1), [[true]]);
    for (feet, many) in [(2, 4), (3, 8), (4, 16), (6, 14)] {
        let all = states(feet);
        assert_eq!(all.len(), many);
        for (k, s) in all.iter().enumerate() {
            assert_eq!(s.len(), feet);
            assert!(!all[..k].contains(s));
        }
        assert!(all.contains(&vec![true; feet]) && all.contains(&vec![false; feet]));
    }
}
