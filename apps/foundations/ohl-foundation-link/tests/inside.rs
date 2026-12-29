// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is inside the concrete, judged by the example plugin (invented rules,
//! not a norm): with the situation's factors, part by part.

use std::path::Path;

use ohl_foundation_calc::result::InsideResult;
use ohl_foundation_calc::{Input, Results, calculate, calculate_with, within};
use ohl_foundation_link::check::{Checked, Inside, Judged, Norm, Outcome, lines};
use ohl_foundation_link::check_report::outcome;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::{Leg, Profile, Profiles};
use ohl_foundation_model::loads::{
    CaseLoads, Foot, FootLoad, LOADS_FILE_FORMAT, LOADS_FILE_VERSION, SupportLoads,
};

mod example_plugin;
use example_plugin::{NAME, folder, judged_by};

fn example(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// At each foot of 8 × 8 m: across, and up; 20 kN of the structure's weight
/// is in it.
fn case(solve: &str, feet: [[f64; 2]; 4]) -> CaseLoads {
    let of = |force: [f64; 3]| FootLoad {
        force,
        moment: [0.0; 3],
    };
    CaseLoads {
        stands: None,
        case: "wind".into(),
        solve: solve.into(),
        clause: "E 6".into(),
        own_factor: None,
        feet: feet.map(|[x, z]| of([x, 0.0, z])).to_vec(),
        of_weight: vec![of([0.0, 0.0, -20e3]); 4],
        incomplete: Vec::new(),
        notes: Vec::new(),
    }
}

fn loads(feet: [[f64; 2]; 4]) -> SupportLoads {
    let corners = [
        ("a", 0.0, 0.0),
        ("b", 8.0, 0.0),
        ("c", 0.0, 8.0),
        ("d", 8.0, 8.0),
    ];
    SupportLoads {
        format: LOADS_FILE_FORMAT.into(),
        version: LOADS_FILE_VERSION,
        software: "test".into(),
        structure: "T1".into(),
        feet: corners
            .map(|(id, x, y)| Foot {
                id: id.into(),
                position: [x, y, 0.3],
                diameter: None,
                bending_stiffness: None,
            })
            .to_vec(),
        cases: vec![case("", feet)],
        failed: Vec::new(),
        notes: Vec::new(),
    }
}

/// Upright legs of 130 × 130 × 12 and the cleats' profile.
fn profiles() -> Profiles {
    let angle = |name: &str| Profile::of_angle(name, 0.13, 0.13, 0.012);
    let leg = Leg {
        profile: Some(angle("leg")),
        axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        down: [0.0, 0.0, -1.0],
    };
    Profiles {
        legs: vec![Some(leg); 4],
        sections: [("EA-131x12".to_owned(), angle("EA-131x12"))].into(),
    }
}

struct Site {
    foundation: FoundationType,
    ground: GroundProfile,
}

/// A pole's block on its anchor bolts under a wind.
fn pole() -> SupportLoads {
    let mut l = loads(PULLED);
    l.feet.truncate(1);
    l.cases[0].feet = vec![FootLoad {
        force: [8e3, 0.0, -40e3],
        moment: [0.0, 90e3, 0.0],
    }];
    l.cases[0].of_weight.truncate(1);
    l
}

impl Site {
    fn new(foundation: &str) -> Self {
        Self {
            foundation: FoundationType::parse(foundation).unwrap(),
            ground: GroundProfile::parse(&example("gravel.ohlgr")).unwrap(),
        }
    }

    fn input<'a>(&'a self, loads: &'a SupportLoads) -> Input<'a> {
        Input {
            foundation: &self.foundation,
            ground: &self.ground,
            loads,
            rotation_limit: None,
            software: "test",
        }
    }

    /// The ground falls to the right of the line by 6°.
    fn on_a_slope(&mut self) {
        let given = example("gravel.ohlgr").replace(
            "slope = \"0 deg\"",
            "slope = \"6 deg\"\nslope_direction = \"90 deg\"",
        );
        self.ground = GroundProfile::parse(&given).unwrap();
        assert!(self.ground.slope_direction.is_some());
    }

    /// What is inside, under `loads` without a factor.
    fn inside(&self, loads: &SupportLoads) -> Vec<InsideResult> {
        let mut r = calculate(&self.input(loads)).unwrap();
        within::add(&mut r, &self.input(loads), &profiles(), &[]);
        r.inside
    }

    fn check(&self, dir: &Path, method: &str, l: &SupportLoads, at_limit: &[CaseLoads]) -> Checked {
        let norm = Norm::find(&format!("{NAME}/{method}"), dir).unwrap();
        let profiles = profiles();
        let inside = Inside {
            profiles: &profiles,
            at_limit,
            slope: None,
        };
        judged_by(&norm, &self.input(l), None, Some(inside))
    }
}

fn verdict<'a>(c: &'a Checked, place: &str, title: &str) -> &'a Judged {
    (c.verdicts.iter())
        .find(|v| v.place == place && v.title.contains(title))
        .unwrap_or_else(|| panic!("{place}, {title}: {:#?}", lines(c)))
}

fn near(a: f64, b: f64) {
    assert!((a / b - 1.0).abs() < 1e-9, "{a} is not {b}");
}

/// A pad that the ground holds with much to spare.
fn wide() -> String {
    example("pad-with-stub.ohlfo").replace("2.8 m", "4 m")
}

const PULLED: [[f64; 2]; 4] = [[5e3, 80e3], [5e3, -120e3], [5e3, -120e3], [5e3, -120e3]];

/// The factors reach the parts inside as they reach the ground: what each of
/// them takes is that of the same numbers written into the loads by hand.
/// 1.23 · 100 − 20 = 103 kN of pull and 1.23 · 5 = 6.15 kN across.
#[test]
fn the_factors_reach_what_is_inside() {
    let Some(dir) = folder("inside-factors") else {
        return;
    };
    let site = Site::new(&wide());
    let c = site.check(&dir, "example-apart", &loads(PULLED), &[]);
    let by_hand = loads([
        [6.15e3, 103e3],
        [6.15e3, -143e3],
        [6.15e3, -143e3],
        [6.15e3, -143e3],
    ]);
    let hand = site.inside(&by_hand);
    let s = c.situations.last().unwrap();
    assert_eq!(s.name, "inside the concrete");
    let theirs = &s.results.as_ref().unwrap().inside;
    assert_eq!(theirs.len(), 4);
    let mut compared = 0;
    for (a, b) in theirs.iter().zip(&hand) {
        assert_eq!(a.foot, b.foot);
        for m in &a.methods {
            let n = b.methods.iter().find(|n| n.id == m.id).unwrap();
            for (v, w) in m.cases[0].values.iter().zip(&n.cases[0].values) {
                assert!(
                    (v.value - w.value).abs() <= 1e-9 * w.value.abs(),
                    "{} {}",
                    m.id,
                    v.name
                );
                compared += 1;
            }
        }
    }
    assert!(compared > 100, "{compared}");
    // And so do the verdicts: the stub across, of 61.3 kN.
    let v = verdict(&c, "foot a", "the stub at its top");
    assert_eq!((v.clause.as_str(), v.unit.as_str()), ("E 7", "N"));
    near(v.demand.unwrap(), 6.15e3);
    near(v.usage.unwrap(), 6.15 / 61.3);
    // Six cleats: 103 kN / 6 each.
    let pull = theirs[0]
        .methods
        .iter()
        .find(|m| m.id == "hold-pull")
        .unwrap();
    near(pull.cases[0].value("Fc").unwrap(), 103e3 / 6.0);
    // That the factors are put on reactions is said here too.
    assert!(s.notes.iter().any(|n| n.contains("in proportion")));
    // The calculation without factors is not touched.
    let plain = site.inside(&loads(PULLED));
    near(
        plain[0].methods[0].cases[0].value("Fc").unwrap(),
        80e3 / 6.0,
    );
}

/// Every part has verdicts, none is left on the list; with more load one part
/// is not kept and the others still are; a code that does not ask lists them.
#[test]
fn every_part_is_kept_or_not_by_itself() {
    let Some(dir) = folder("inside-parts") else {
        return;
    };
    let site = Site::new(&wide());
    let c = site.check(&dir, "example-apart", &loads(PULLED), &[]);
    assert_eq!(c.outcome, Outcome::Kept, "{:#?}", lines(&c));
    assert!(c.beside.is_empty(), "{:?}", c.beside);
    assert_eq!(c.inside.len(), 3, "{:?}", c.inside);
    assert_eq!(outcome(&c), "KEPT, every clause judged");
    // Four ways the leg is held, eleven ways in chimney and pad, the ends of
    // their bars in it, at four feet.
    let of = |clause: &str| c.verdicts.iter().filter(|v| v.clause == clause).count();
    assert_eq!((of("E 7"), of("E 8"), of("E 10")), (4 * 4, 11 * 4, 1));

    let mut more = loads(PULLED);
    more.cases[0].feet[0].force[2] = 330e3;
    let c = site.check(&dir, "example-apart", &more, &[]);
    assert_eq!(c.outcome, Outcome::NotKept);
    let broken: Vec<_> = (c.verdicts.iter())
        .filter(|v| v.kept == Some(false) && v.clause != "E 3")
        .map(|v| (v.place.as_str(), v.title.as_str()))
        .collect();
    assert_eq!(
        broken,
        [(
            "foot a",
            "Hold in the concrete, pulled: the concrete over it"
        )],
        "{:#?}",
        lines(&c)
    );

    let c = site.check(&dir, "example-whole", &loads(PULLED), &[]);
    assert_eq!(c.outcome, Outcome::Kept);
    assert_eq!(c.beside.len(), 3);
    assert!(c.inside.is_empty() && outcome(&c).starts_with("KEPT for the ground"));
}

/// A code for the concrete alone keeps all its clauses and is no pass: nobody
/// judged the ground, nor the piles where there are some.
#[test]
fn a_code_for_the_concrete_alone_is_no_pass() {
    let Some(dir) = folder("inside-alone") else {
        return;
    };
    let ground = "the ground under and beside the foundation";
    let c = Site::new(&wide()).check(&dir, "example-concrete", &loads(PULLED), &[]);
    assert!(c.verdicts.iter().all(|v| v.kept == Some(true)));
    assert_eq!((c.inside.len(), c.outcome), (3, Outcome::NotJudged));
    assert_eq!(c.beside, [ground]);
    assert_eq!(c.not_judged.len(), 1, "{:?}", c.not_judged);
    let said = "NOT JUDGED: something is open, no pass; not judged by this code: the ground under";
    assert!(outcome(&c).starts_with(said), "{}", outcome(&c));
    // A pole's block, whose methods are several answers to one question.
    let block = Site::new(&example("block-with-anchor-bolts.ohlfo"));
    let c = block.check(&dir, "example-concrete", &pole(), &[]);
    assert_ne!(c.outcome, Outcome::Kept);
    assert_eq!(c.beside[0], ground);
    let c = block.check(&dir, "example-apart", &pole(), &[]);
    assert!(!c.beside.iter().any(|b| b.contains("the ground")));
}

/// The rest of a foundation that is judged stays judged where a value a part
/// needs is missing; the part stands open, with why.
#[test]
fn a_part_without_an_answer_is_open() {
    let Some(dir) = folder("inside-open") else {
        return;
    };
    let site = Site::new(&wide().replace("elasticity = \"200 GPa\"", ""));
    let c = site.check(&dir, "example-apart", &loads(PULLED), &[]);
    assert_eq!(c.outcome, Outcome::NotJudged);
    let v = verdict(&c, "foot a", "its upright bars");
    assert!(v.kept.is_none() && v.usage.is_none(), "{v:?}");
    assert_eq!(
        verdict(&c, "foot a", "the stub at its top").kept,
        Some(true)
    );
}

/// The loads with a foot at its resistance get the factors of their load case
/// and are judged with it: 1.23 · (200 + 20) − 20 = 250.6 kN on six cleats.
#[test]
fn a_foot_at_its_resistance_counts_inside() {
    let Some(dir) = folder("inside-limit") else {
        return;
    };
    let site = Site::new(&wide());
    let limit = case(
        "foot a at its resistance",
        [[5e3, 200e3], [5e3, -160e3], [5e3, -160e3], [5e3, -160e3]],
    );
    let c = site.check(&dir, "example-apart", &loads(PULLED), &[limit]);
    let r = c.situations.last().unwrap().results.as_ref().unwrap();
    let pull = &r.inside[0]
        .methods
        .iter()
        .find(|m| m.id == "hold-pull")
        .unwrap()
        .cases;
    assert_eq!(pull.len(), 2);
    near(pull[1].value("Fc").unwrap(), 250.6e3 / 6.0);
    let v = verdict(&c, "foot a", "pulled: the stub's cleats");
    assert_eq!(v.case.as_deref(), Some("wind"));
    assert!(v.words.contains("foot a at its resistance"), "{}", v.words);
    near(v.demand.unwrap(), pull[1].value("σ").unwrap());
    // The ground is not judged by them.
    let ground = c.situations[0].results.as_ref().unwrap();
    assert_eq!(ground.feet[0].methods[0].cases.len(), 1);
}

/// On a slope the ground uphill pushes the foundation too, and that push is no
/// load of the structure's: it gets the code's factor as well, in chimney and
/// pad and with a foot at its resistance, and the outcome's list names it.
#[test]
fn the_push_from_uphill_reaches_the_inside_with_its_factor() {
    let Some(dir) = folder("inside-uphill") else {
        return;
    };
    let mut site = Site::new(&wide());
    site.on_a_slope();
    let limit = case(
        "foot a at its resistance",
        [[5e3, 90e3], [5e3, -160e3], [5e3, -160e3], [5e3, -160e3]],
    );
    let c = site.check(&dir, "example-apart", &loads(PULLED), &[limit]);
    let s = c.situations.last().unwrap();
    assert!(s.notes.iter().any(|n| n.contains("the push of the ground")));
    assert!(c.not_safe.iter().any(|n| n.contains("the ground uphill")));
    assert!(c.beside.is_empty(), "{:?}", c.beside);
    // By hand: the loads with their factors in them, the push 1.23 times.
    let mut by_hand = loads([
        [6.15e3, 103e3],
        [6.15e3, -143e3],
        [6.15e3, -143e3],
        [6.15e3, -143e3],
    ]);
    // 1.23 · 110 − 20 and −(1.23 · 140 + 20).
    by_hand.cases.push(case(
        "at its resistance",
        [
            [6.15e3, 115.3e3],
            [6.15e3, -192.2e3],
            [6.15e3, -192.2e3],
            [6.15e3, -192.2e3],
        ],
    ));
    let with_push = |times: f64| {
        let input = site.input(&by_hand);
        let mut r = calculate_with(&input, &[times; 2]).unwrap();
        within::add(&mut r, &input, &profiles(), &[]);
        r.inside
    };
    let (hand, once) = (with_push(1.23), with_push(1.0));
    let theirs = &s.results.as_ref().unwrap().inside;
    let mut more = 0;
    for id in ["section-chimney", "section-pad-below", "section-pad-above"] {
        for foot in 0..4 {
            let of = |all: &[InsideResult], case: usize| {
                let m = all[foot].methods.iter().find(|m| m.id == id).unwrap();
                assert_eq!(m.cases.len(), 2);
                (m.cases.iter().find(|c| c.case == case))
                    .and_then(|c| c.values.first().map(|v| v.value))
            };
            for case in [0, 1] {
                let [a, b, c] = [&theirs[..], &hand, &once].map(|r| of(r, case));
                let (Some(a), Some(b), Some(c)) = (a, b, c) else {
                    assert_eq!((a, b), (None, None), "{id}, foot {foot}, case {case}");
                    continue;
                };
                assert!(
                    (a - b).abs() <= 1e-9 * b.abs(),
                    "{id}, foot {foot}: {a} {b}"
                );
                // (A foot pressed down pulls no upper bar.)
                more += usize::from(a > c * 1.001);
                assert!(a >= c, "{id}, foot {foot}, case {case}: {a} {c}");
            }
        }
    }
    assert!(more > 8, "{more}");
}

/// What that push does to the beams between the footings has the factor too, and
/// nothing is said to be left out of them.
#[test]
fn the_push_on_the_beams_has_its_factor() {
    let Some(dir) = folder("inside-uphill-beams") else {
        return;
    };
    let mut site = Site::new(&example("tie-beams-with-bars.ohlfo").replace("2.4 m", "4 m"));
    site.on_a_slope();
    // (Pressed alike, no beam is bent level by the legs.)
    let pressed = loads([[0.0, -300e3]; 4]);
    let c = site.check(&dir, "example-apart", &pressed, &[]);
    assert!(!c.not_safe.iter().any(|n| n.contains("pushes the beams")));
    let level = |r: &Results| {
        let m = r.frame.iter().find(|m| m.id == "section-beam").unwrap();
        m.cases[0].value("M_h").unwrap()
    };
    let input = site.input(&pressed);
    let mut once = calculate_with(&input, &[1.0]).unwrap();
    within::add(&mut once, &input, &profiles(), &[]);
    let once = level(&once);
    let theirs = level(c.situations.last().unwrap().results.as_ref().unwrap());
    assert!((theirs / once - 1.23).abs() < 0.01, "{theirs} {once}");
}

/// The beams of a frame: once for the structure, by the forces the frame's own
/// calculation has under the factors.
#[test]
fn the_beams_of_a_frame_are_judged_like_the_rest() {
    let Some(dir) = folder("inside-beams") else {
        return;
    };
    let site = Site::new(&example("tie-beams-with-bars.ohlfo").replace("2.4 m", "4 m"));
    let c = site.check(&dir, "example-apart", &loads(PULLED), &[]);
    assert!(c.beside.is_empty(), "{:?}", c.beside);
    assert!(
        c.inside
            .iter()
            .any(|p| p == "the beams between the footings")
    );
    assert!(!c.not_safe.iter().any(|n| n.contains("shares of the loads")));
    let of: Vec<_> = c.verdicts.iter().filter(|v| v.clause == "E 9").collect();
    // Its bars, its links, the bars' ends.
    assert_eq!(of.len(), 3);
    assert!(
        of.iter()
            .all(|v| v.place == "the whole structure" && v.usage.is_some())
    );
    // What uses the most of its limit, in the worst of the situations: a bar,
    // or the concrete that is pressed.
    let used = |symbol: &str, limit: f64| {
        (c.situations.iter().filter_map(|s| s.results.as_ref()))
            .flat_map(|r| r.frame.iter().filter(|m| m.id == "section-beam"))
            .flat_map(|m| m.cases.iter().flat_map(|c| &c.values))
            .filter(|v| v.symbol == symbol)
            .fold(0.0, |most: f64, v| most.max(v.value / limit))
    };
    let (bar, concrete) = (used("\u{3c3}_s", 391e6), used("\u{3c3}_c", 17.9e6));
    assert!(bar > 0.0 && concrete > 0.0);
    let bars = of.iter().find(|v| v.title.ends_with("their bars")).unwrap();
    near(bars.usage.unwrap(), bar.max(concrete));
}

/// A pole's block on anchor bolts: the plate opens on one side, and bolts,
/// concrete and bars are judged beside the ground.
#[test]
fn a_block_on_anchor_bolts_is_judged_inside() {
    let Some(dir) = folder("inside-block") else {
        return;
    };
    let text = (example("block-with-anchor-bolts.ohlfo"))
        .replace("[concrete]", "[concrete]\nelasticity = \"30 GPa\"")
        .replace("[steel]", "[steel]\nelasticity = \"200 GPa\"");
    let c = Site::new(&text).check(&dir, "example-apart", &pole(), &[]);
    assert!(c.not_judged.is_empty(), "{:?}", c.not_judged);
    assert!(c.beside.is_empty(), "{:?}", c.beside);
    assert_eq!(
        c.inside,
        ["the pole's hold in the concrete", "the bars of the block"]
    );
    let v = verdict(&c, "foot a", "pulled: the anchor bolts");
    assert!(v.kept == Some(true) && v.usage.unwrap() > 0.0, "{v:?}");
    assert_eq!(
        verdict(&c, "foot a", "block: its upright bars").kept,
        Some(true)
    );
    // Without the moduli both stand open.
    let c = Site::new(&example("block-with-anchor-bolts.ohlfo")).check(
        &dir,
        "example-apart",
        &pole(),
        &[],
    );
    assert_eq!(c.outcome, Outcome::NotJudged);
    assert_eq!(verdict(&c, "foot a", "pulled: the anchor bolts").kept, None);
}
