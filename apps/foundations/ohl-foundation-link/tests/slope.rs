// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The slope as a whole beside a design code's verdict: what a plugin that
//! does not ask for it leaves open, and one that does (invented rules, not a
//! norm).

use std::time::Duration;

use ohl_core::budget::Budget;
use ohl_foundation_calc::slope::{self, Slope};
use ohl_foundation_calc::{Input, Results, calculate, within};
use ohl_foundation_link::check::{Checked, Inside, Norm, Outcome, check};
use ohl_foundation_link::check_report::{outcome, report};
use ohl_foundation_link::open::{Lack, open};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{
    CaseLoads, Foot, FootLoad, LOADS_FILE_FORMAT, LOADS_FILE_VERSION, SupportLoads,
};

// (Its results have to have the slope before they are judged.)
#[allow(dead_code)]
mod example_plugin;
use example_plugin::{NAME, folder};

const BLOCK: &str = r#"
    id = "block"
    [block]
    width = "1.6 m"
    length = "1.6 m"
    depth = "2 m"
    [concrete]
    density = "2400 kg/m3"
"#;

/// All values invented. `angle`: of friction, `falls`: the slope, both deg.
fn ground(angle: f64, falls: f64) -> GroundProfile {
    GroundProfile::parse(&format!(
        r#"
        id = "bank"
        version = 2
        origin = "test"
        source = "invented"
        slope = "{falls} deg"
        slope_direction = "90 deg"
        surface = {{ downhill = "25 m", uphill = "25 m" }}
        water = {{ none_down_to = "30 m" }}
        [[layer]]
        name = "loam"
        weight = "19 kN/m3"
        weight_saturated = "20 kN/m3"
        friction_angle = "{angle} deg"
        cohesion = "4 kPa"
        undrained_strength = "70 kPa"
        subgrade_at_2m = "40 MN/m3"
        "#
    ))
    .unwrap()
}

fn loads() -> SupportLoads {
    SupportLoads {
        format: LOADS_FILE_FORMAT.into(),
        version: LOADS_FILE_VERSION,
        software: "test".into(),
        structure: "P1".into(),
        feet: vec![Foot {
            id: "a".into(),
            position: [0.0; 3],
            diameter: None,
            bending_stiffness: None,
        }],
        cases: vec![CaseLoads {
            stands: None,
            case: "wind".into(),
            solve: String::new(),
            clause: "E 6".into(),
            own_factor: None,
            feet: vec![FootLoad {
                force: [3e3, 0.0, -30e3],
                moment: [0.0, 15e3, 0.0],
            }],
            of_weight: vec![FootLoad {
                force: [0.0, 0.0, -30e3],
                moment: [0.0; 3],
            }],
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    }
}

/// Judged by the example's `method`, the slope searched for so many seconds;
/// `told`: a plugin is told that the slope is asked for.
fn judged(
    ground: &GroundProfile,
    method: &str,
    seconds: u64,
) -> Option<(Results, Checked, String)> {
    let dir = folder(&format!(
        "slope-{method}-{seconds}-{}",
        ground.slope.as_ref()?.value
    ))?;
    let norm = Norm::find_in(&format!("{NAME}/{method}"), &[&dir]).unwrap();
    let foundation = FoundationType::parse(BLOCK).unwrap();
    let loads = loads();
    let input = Input {
        foundation: &foundation,
        ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let budget = Budget::new().time_limit(Duration::from_secs(seconds));
    let run = slope::Run {
        budget: &budget,
        progress: &|_, _| (),
    };
    let mut results = calculate(&input).unwrap();
    within::add(&mut results, &input, &Profiles::default(), &[]);
    let said = |r: &Results| {
        r.not_calculated
            .iter()
            .any(|n| n.contains("as a whole is not calc"))
    };
    assert!(said(&results));
    results
        .with_slope(slope::calculate(&input, run), &input)
        .unwrap();
    assert_eq!(said(&results), seconds == 0);
    let inside = Inside {
        profiles: &Profiles::default(),
        at_limit: &[],
        slope: Some(run),
    };
    let c = check(&norm, &input, &results, None, inside);
    let page = report(&input, &results, std::slice::from_ref(&c), "2026-12-25").html();
    Some((results, c, page))
}

fn lowest(s: &Slope) -> f64 {
    s.lowest().unwrap().2.factor
}

/// One that asks for it judges it with its own factors on ground and loads:
/// F with weaker ground is lower than the calculator's own.
#[test]
fn a_code_that_asks_for_it_judges_it() {
    let Some((r, c, page)) = judged(&ground(36.0, 12.0), "example-apart", 600) else {
        return;
    };
    let own = r.slope.as_ref().unwrap();
    assert!(own.finished(), "{:?}", own.stopped);
    let s = (c.situations.iter())
        .find(|s| s.name == "the slope as a whole")
        .unwrap();
    let with = s.results.as_ref().unwrap().slope.as_ref().unwrap();
    assert!(
        lowest(with) < 0.95 * lowest(own),
        "{} {}",
        lowest(with),
        lowest(own)
    );
    let v = c.verdicts.iter().find(|v| v.clause == "E 11").unwrap();
    assert_eq!(v.kept, Some(lowest(with) >= 1.07), "{v:?}");
    assert!((v.usage.unwrap() - 1.07 / lowest(with)).abs() < 1e-9);
    assert!(
        c.inside.iter().any(|p| p.contains("the slope as a whole")),
        "{:?}",
        c.inside
    );
    assert!(
        !outcome(&c).contains("the slope as a whole"),
        "{}",
        outcome(&c)
    );
    assert!(page.contains("The slope as a whole: F = ") && page.contains("<polyline"));
}

/// One that does not: F stands beside its verdict; a slope that slides is no
/// pass, whatever it says.
#[test]
fn a_code_that_does_not_ask_leaves_it_beside() {
    let Some((r, c, _)) = judged(&ground(36.0, 12.0), "example-whole", 600) else {
        return;
    };
    assert!(lowest(r.slope.as_ref().unwrap()) > 1.0);
    assert!(outcome(&c).contains("not judged by this code: the slope as a whole"));
    assert!(!outcome(&c).contains("for the ground"), "{}", outcome(&c));
    assert!(
        c.not_judged
            .iter()
            .all(|n| !n.contains("The slope as a whole")),
        "{:?}",
        c.not_judged
    );

    let (r, c, _) = judged(&ground(20.0, 32.0), "example-whole", 600).unwrap();
    let f = lowest(r.slope.as_ref().unwrap());
    assert!(f < 1.0, "{f}");
    assert_ne!(c.outcome, Outcome::Kept);
    let n = (c.not_judged.iter())
        .find(|n| n.contains("The slope as a whole"))
        .unwrap();
    assert_eq!(n.lack, Lack::Above);
    assert!(n.contains("no verdict of this code is on it"));
    assert!(
        (n.ratio.unwrap()
            - 1.0
                / r.slope.as_ref().unwrap().feet[0]
                    .counts(0)
                    .0
                    .factor()
                    .unwrap())
        .abs()
            < 1e-9
    );
}

/// Out of time: no F as a result, neither here nor for the code, and no pass.
#[test]
fn one_not_finished_is_no_result_and_no_pass() {
    for method in ["example-apart", "example-whole"] {
        let Some((r, c, page)) = judged(&ground(36.0, 12.0), method, 0) else {
            return;
        };
        assert!(r.slope.as_ref().unwrap().stopped.is_some());
        assert_ne!(c.outcome, Outcome::Kept);
        let said = (c.not_judged.iter().map(|n| n.to_string()))
            .chain(c.verdicts.iter().map(|v| v.words.clone()));
        let said: Vec<_> = said.filter(|w| w.contains("not finished")).collect();
        assert!(!said.is_empty(), "{method}: {:?}", c.verdicts);
        assert!(page.contains("NOT ON THE SAFE SIDE: the search for the worst body"));
    }
    // Without a code: something to settle, said once for all feet.
    let (r, ..) = judged(&ground(36.0, 12.0), "example-whole", 0).unwrap();
    let o = open(Some(&r), &loads(), None);
    let gaps: Vec<_> = o
        .gaps
        .iter()
        .filter(|p| p.text.contains("not finished"))
        .collect();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].lack, Some(Lack::NoAnswer));
}
