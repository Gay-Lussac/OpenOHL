// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A plate's thickness by the checks (O44 L34, decision 23), on the
//! invented joint of the bent plate's tests: a plan member on a plate bent
//! round a horizontal's other leg.

use std::collections::BTreeMap;

use ohl_structures::{LibraryItem, StructureType};

use crate::bent_plate_tests::{OVER, library};
use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::layout_run::{RunAsk, lay_out, lay_out_loads};
use crate::plate_by_checks::Asks;

fn settings() -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    }
}

fn parse(text: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap()
}

/// A run of the joint N2 with `s`; `force`: a load table with one case, a
/// force at N2 (N, transverse and longitudinal).
fn run(s: &LayoutSettings, force: Option<[f64; 2]>) -> crate::LayoutRun {
    run_of(OVER, s, force)
}

/// [`run`] of the structure file `text`.
fn run_of(text: &str, s: &LayoutSettings, force: Option<[f64; 2]>) -> crate::LayoutRun {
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
    lay_out_loads(text, &ask, loads.as_ref()).unwrap()
}

/// The thickest plate of a file, m (0: none).
fn thickest(text: &str) -> f64 {
    parse(text)
        .plates
        .iter()
        .map(|p| p.thickness.si())
        .fold(0.0, f64::max)
}

fn asce10_built() -> bool {
    let wasm = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/codes/asce10/target/wasm32-wasip2/release/asce10.wasm");
    if wasm.is_file() {
        return true;
    }
    assert!(
        std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugins/codes/asce10 not built"
    );
    false
}

/// Without load cases the checks do not choose: the file as with the
/// setting off, and the notes say so.
#[test]
fn without_load_cases_the_checks_do_not_choose() {
    let on = lay_out_run(&settings());
    let off = lay_out_run(&LayoutSettings {
        thickness_by_checks: false,
        ..settings()
    });
    assert_eq!(on.text, off.text);
    assert!(
        on.notes
            .iter()
            .any(|n| n.contains("not chosen by the checks") && n.contains("no load case")),
        "{:?}",
        on.notes
    );
    assert!(
        !off.notes.iter().any(|n| n.contains("by the checks")),
        "{:?}",
        off.notes
    );
}

fn lay_out_run(s: &LayoutSettings) -> crate::LayoutRun {
    let lib = library();
    let bolts = Default::default();
    lay_out(
        OVER,
        &RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: s,
            preset_fields: BTreeMap::new(),
            joints: Some(["N2".to_owned()].into()),
            replace_hand: false,
        },
    )
    .unwrap()
}

/// What the checks asked is the planner's input through the run: the
/// plate of an end asked 12 mm is 12 mm, said with the mark of every plate
/// thicker than its legs; the settings carrying it compare and read as
/// those without (the planner cannot read it there).
#[test]
fn a_plate_is_as_thick_as_the_checks_asked() {
    let plain = lay_out_run(&settings());
    let t0 = thickest(&plain.text);
    assert!(t0 > 0.0 && t0 < 0.012 - 1e-9, "{t0}");
    let s = LayoutSettings {
        by_checks: Asks::thicker("N2", "P1", 0.012),
        ..settings()
    };
    assert_eq!(s, settings());
    assert_eq!(format!("{s:?}"), format!("{:?}", settings()));
    let r = lay_out_run(&s);
    let t = parse(&r.text);
    assert!(!t.plates.is_empty(), "{}", r.text);
    assert!(
        t.plates
            .iter()
            .all(|p| (p.thickness.si() - 0.012).abs() < 1e-9),
        "{:?}",
        t.plates
            .iter()
            .map(|p| p.thickness.si())
            .collect::<Vec<_>>()
    );
    let notes: Vec<&String> = r.laid_out().flat_map(|o| &o.plan.notes).collect();
    assert!(
        notes
            .iter()
            .any(|n| n.contains(crate::RAISED_BY_CHECKS)
                && n.contains(crate::practice::THICKER_MARK)),
        "{notes:?}"
    );
}

/// With load cases (the bundled ASCE 10-97 plugin's rows): a small force
/// changes nothing; a larger one makes the bent plate thicker — a listed
/// thickness, its rows passing as written; a very large one no listed
/// thickness saves — no bent plate, the end left for a hand detail with
/// that reason.
#[test]
fn with_load_cases_a_plate_gets_thicker_and_one_no_thickness_saves() {
    if !asce10_built() {
        return;
    }
    let off = LayoutSettings {
        thickness_by_checks: false,
        ..settings()
    };
    let base = run(&off, Some([0.0, 1.0]));
    let t0 = thickest(&base.text);
    assert!(parse(&base.text).plates.iter().any(|p| p.bend.is_some()));
    let stock = settings().stock().to_vec();
    let (mut same, mut thicker, mut refused) = (0, 0, 0);
    let mut seen = Vec::new();
    for axis in 0..2 {
        for f in [1.0, 5e3, 20e3, 80e3] {
            for sign in [1.0, -1.0] {
                let mut force = [0.0; 2];
                force[axis] = sign * f;
                let r = run(&settings(), Some(force));
                let note = r
                    .notes
                    .iter()
                    .find(|n| n.contains("thickness by the checks"))
                    .unwrap_or_else(|| panic!("{:?}", r.notes))
                    .clone();
                let t = parse(&r.text);
                let now = thickest(&r.text);
                let hand: Vec<String> = r
                    .joints
                    .iter()
                    .flat_map(|j| j.hand.iter().map(|h| format!("{h:?}")))
                    .collect();
                let short: String = note.chars().skip(230).take(260).collect();
                seen.push(format!("{force:?}: {now} {} {short}", hand.len()));
                if hand.iter().any(|h| h.contains(crate::BEND_BY_CHECKS)) {
                    assert!(t.plates.iter().all(|p| p.bend.is_none()), "{}", r.text);
                    refused += 1;
                } else if now > t0 + 1e-9 {
                    assert!(
                        stock.iter().any(|x| (x - now).abs() < 1e-9),
                        "{now} {stock:?}"
                    );
                    assert!(note.contains("0 plate(s) still failing"), "{note}");
                    thicker += 1;
                } else if r.text == base.text {
                    same += 1;
                }
            }
        }
    }
    assert!(
        same > 0 && thicker > 0 && refused > 0,
        "{same} {thicker} {refused}: {seen:#?}"
    );
}

/// The checks choose with the forces of the structure on its own feet: of a
/// type with extensions both steps say so, once each (before, only their
/// code did); without one, nothing.
#[test]
fn a_type_with_extensions_is_said_to_be_chosen_on_its_own_feet() {
    if !asce10_built() {
        return;
    }
    let said = |text: &str| -> Vec<String> {
        let r = run_of(text, &settings(), Some([0.0, 1.0]));
        (r.notes.into_iter())
            .filter(|n| n.contains("on its own feet"))
            .collect()
    };
    assert_eq!(said(OVER), Vec::<String>::new());
    let two = "\n[[extension]]\nname = \"+1\"\ndz = \"1 m\"\n\n[[extension]]\nname = \"+2\"\ndz = \"2 m\"\n";
    let notes = said(&format!("{OVER}{two}"));
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].starts_with("the plates' thickness by the checks: chosen with"));
    assert!(notes[1].starts_with("two plates on one end (L33): chosen with"));
    for n in &notes {
        assert!(n.contains("on its 2 extension(s)"), "{n}");
        assert!(
            n.contains("NOT ON THE SAFE SIDE there until checked"),
            "{n}"
        );
    }
}
