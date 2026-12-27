// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a plugin says of its method warns when it says that something is not
//! on the safe side or not checked; the counts of the members that are marked
//! themselves do not (2026-12-26).

use ohl_member_check::{NOT_CHECKED, method_warns};
use ohl_structures_fe::check::{MemberUsage, PLUGIN_NOT_RUN, marks_note};

#[test]
fn a_method_note_warns_of_what_the_plugin_says_not_of_the_counts() {
    let method = "member capacities: an invented method — method m of the plugin p";
    assert!(!method_warns(method));
    // The core's count, as the core words it.
    let member = |governs: &str| MemberUsage {
        member: 0,
        usage: Some(0.5),
        governs: governs.to_owned(),
    };
    let count = marks_note(&[member("compression [not on the safe side: no net section]")]);
    assert!(count.contains("NOT ON THE SAFE SIDE"), "{count}");
    assert!(!method_warns(&format!("{method}{count}")));
    let none = format!("; 1 member(s) {NOT_CHECKED}: the plugin returned nothing for them, so …");
    assert!(!method_warns(&format!("{method}{none}{count}")));
    // Each member says so itself.
    assert!(!method_warns(&format!(
        "member capacities: {PLUGIN_NOT_RUN} (m)"
    )));
    // The plugin's own words, alone or beside the counts.
    for own in [
        "tension only, buckling NOT CHECKED",
        "NOT ALL CHECKED: angles alone",
        "NOT ON THE SAFE SIDE: no buckling",
    ] {
        let note = format!("member capacities: {own} — method m of the plugin p");
        assert!(method_warns(&note), "{note}");
        assert!(method_warns(&format!("{note}{none}{count}")), "{note}");
    }
}
