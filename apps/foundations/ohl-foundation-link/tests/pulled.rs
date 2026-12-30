// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A footing about as heavy as its leg pulls: a little lighter, and nothing
//! presses on its base; a little heavier, and the little that presses tips
//! and slides at once. Both have to be said, neither may look like a pass.

use ohl_foundation_calc::report::{HARDLY, hardly_presses, summary};
use ohl_foundation_calc::result::{MethodResult, Results};
use ohl_foundation_calc::{Input, calculate};
use ohl_foundation_link::open::{Lack, open};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const PAD: &str = include_str!("../../../../examples/foundations/pad-footing.ohlfo");
const GRAVEL: &str = include_str!("../../../../examples/foundations/gravel.ohlgr");
const CASE: &str = "Wind, from the right";
/// The leg's pull and its horizontal force, N.
const PULL: f64 = 260e3;
const SIDE: [f64; 2] = [-28e3, -47e3];

fn loads() -> SupportLoads {
    SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (["A", "B"].iter().zip([-3.0, 3.0]))
            .map(|(id, x)| Foot {
                id: (*id).into(),
                position: [x, 0.0, 0.3],
                diameter: None,
                bending_stiffness: None,
            })
            .collect(),
        cases: vec![CaseLoads {
            stands: None,
            case: CASE.into(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: [PULL, -350e3]
                .map(|up| FootLoad {
                    force: [SIDE[0], SIDE[1], up],
                    moment: [0.0; 3],
                })
                .to_vec(),
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    }
}

/// The pad 2.4 × 2.4 m, `height` m thick.
fn run(height: f64, loads: &SupportLoads) -> Results {
    let text = (PAD.replace("\"2.8 m\"", "\"2.4 m\"")).replace(
        "pad_height = \"0.8 m\"",
        &format!("pad_height = \"{height} m\""),
    );
    assert!(text.contains(&format!("\"{height} m\"")));
    let foundation = FoundationType::parse(&text).unwrap();
    let ground = GroundProfile::parse(GRAVEL).unwrap();
    calculate(&Input {
        foundation: &foundation,
        ground: &ground,
        loads,
        rotation_limit: None,
        software: "test",
    })
    .unwrap()
}

fn of<'a>(r: &'a Results, id: &str) -> &'a MethodResult {
    r.feet[0].methods.iter().find(|m| m.id == id).unwrap()
}

/// The footing with the fill on its pad, by hand, N: the
/// topsoil's 0.3 m are not counted.
fn weighs(height: f64) -> f64 {
    let concrete = 2.4 * 2.4 * height + 0.36 * (2.8 - height);
    concrete * 2400.0 * 9.806_65 + (2.4 * 2.4 - 0.36) * (2.2 - height) * 18e3
}

#[test]
fn neither_a_lighter_nor_a_heavier_footing_is_silent() {
    let loads = loads();
    let mut last: Option<f64> = None;
    let mut seen = [0, 0];
    for tenths in 5..=12 {
        let height = f64::from(tenths) / 10.0;
        let r = run(height, &loads);
        let left = weighs(height) - PULL;
        let ids = ["footing-sliding", "footing-tipping"];
        let gaps = open(Some(&r), &loads, None).gaps;
        for id in ids {
            let (m, c) = (of(&r, id), &of(&r, id).cases[0]);
            let named = gaps.iter().any(|p| {
                p.lack == Some(Lack::NoAnswer)
                    && p.text == format!("{}: no answer", m.title)
                    && p.feet.contains("A")
                    && p.cases.contains(CASE)
            });
            if left <= 0.0 {
                // Not answered: named with its foot and its load case.
                assert!(c.ratio.is_none() && named, "{height} {id}: {c:?}");
                assert!(c.open.as_ref().unwrap().contains("NOT ON THE SAFE SIDE"));
                assert!(!c.notes.iter().any(|n| n == HARDLY));
            } else {
                // Heavier: a number, and why it is so large.
                assert!(c.ratio.unwrap() > 1.0 && !named, "{height} {id}: {c:?}");
                assert!((c.value("N").unwrap() - left).abs() < 1.0, "{height} {id}");
                assert!(c.notes.iter().any(|n| n == HARDLY), "{height} {id}: {c:?}");
            }
        }
        let said = hardly_presses(&r);
        assert_eq!(said.is_some(), left > 0.0, "{height}");
        if let Some(said) = said {
            seen[1] += 1;
            let ratio = of(&r, "footing-tipping").cases[0].ratio.unwrap();
            for words in [
                "leaves too little to press on the base: ",
                "foot A",
                CASE,
                &format!("Tipping over of the single footing {ratio:.2}"),
                &format!("{:.1} kN press", left / 1e3),
                "What helps: ",
            ] {
                assert!(said.contains(words), "{words}: {said}");
            }
            assert!(!said.contains("foot B"), "{said}");
            assert!(said.split_once(": ").unwrap().0.chars().count() <= 110);
            assert_eq!(summary(&r).iter().filter(|l| **l == said).count(), 1);
            // The heavier, the better from there on.
            assert!(last.is_none_or(|l| ratio < l), "{height}: {ratio} {last:?}");
            last = Some(ratio);
        } else {
            seen[0] += 1;
        }
    }
    assert!(
        seen[0] > 0 && seen[1] > 0,
        "{seen:?}: both sides are looked at"
    );
}
