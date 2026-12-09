// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A bigger member where a joint needs room (O49 stage 3), on the invented
//! joint of the bent plate's tests.

use std::collections::BTreeMap;

use crate::bent_plate_tests::{OVER, library};
use crate::bigger_members::BIGGER_MARK;
use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::layout_run::{RunAsk, lay_out_loads};

fn settings(on: bool) -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        bigger_members: on,
        ..Default::default()
    }
}

/// A run of the joint N2; `force`: a load table with one case, a force at
/// N2 (N, transverse and longitudinal).
fn run(s: &LayoutSettings, force: Option<[f64; 2]>) -> crate::LayoutRun {
    let lib = library();
    let bolts = Default::default();
    let ask = RunAsk {
        library: &lib,
        bolts: &bolts,
        settings: s,
        preset_fields: BTreeMap::new(),
        joints: Some(["N2".to_owned()].into()),
        replace_hand: false,
    };
    let table = force.map(|f| {
        ohl_structure_loads::LoadTable::from_csv(&format!(
            "case,load,at,label,transverse,longitudinal,vertical,source,evaluated_transverse,\
             evaluated_longitudinal,evaluated_vertical,missing,note\n\
             pull,,joint,N2,{},{},0.0,typed,,,,,\n",
            f[0], f[1]
        ))
        .unwrap()
    });
    let loads = table.as_ref().map(|table| crate::two_plates::Loads {
        table,
        recipes: &[],
    });
    lay_out_loads(OVER, &ask, loads.as_ref()).unwrap()
}

fn said(r: &crate::LayoutRun) -> Vec<&String> {
    r.notes.iter().filter(|n| n.contains(BIGGER_MARK)).collect()
}

/// Off (the default): nothing said, the run as before. On without load
/// cases: never a change (a bigger member must pass the member checks at
/// the cases' forces), said. On with a load: said, and every group kept
/// is said with the joints it lays out better.
#[test]
fn off_by_default_said_when_on_and_never_without_forces() {
    assert!(!LayoutSettings::default().bigger_members);
    let off = run(&settings(false), None);
    assert!(said(&off).is_empty(), "{:?}", off.notes);
    let on = run(&settings(true), None);
    assert_eq!(on.text, off.text);
    let w = said(&on);
    assert!(
        w.iter()
            .any(|n| n.contains("no load case") || n.contains("nothing to try")),
        "{w:?}"
    );
    let off = run(&settings(false), Some([2e4, 0.0]));
    let on = run(&settings(true), Some([2e4, 0.0]));
    let w = said(&on);
    assert!(!w.is_empty(), "{:?}", on.notes);
    if on.text == off.text {
        assert!(
            !w.iter().any(|n| n.contains("lay out better, none worse")),
            "{w:?}"
        );
    } else {
        assert!(
            w.iter().any(|n| n.contains("lay out better, none worse")),
            "{w:?}"
        );
    }
}
