// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Beams that are the footing, across their width, by hand (invented numbers):
//! the example of a closed frame with its bars, 2.4 m wide and 1 m high, the
//! chimneys 1 m wide, the legs 6 m apart, on gravel.

use ohl_foundation_calc::framed::FORCES;
use ohl_foundation_calc::report::document;
use ohl_foundation_calc::result::{BeamEnd, CaseResult, OnBase, Results};
use ohl_foundation_calc::{Input, calculate, sections};
use ohl_foundation_model::corner::Corners;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const FRAME: &str = include_str!("../../../../examples/foundations/closed-frame-with-bars.ohlfo");
const GRAVEL: &str = include_str!("../../../../examples/foundations/gravel.ohlgr");
const AT: [[f64; 2]; 4] = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]];
/// The wind to the right.
const WIND: [[f64; 3]; 4] = [
    [20e3, 0.0, 360e3],
    [20e3, 0.0, -480e3],
    [20e3, 0.0, -480e3],
    [20e3, 0.0, 360e3],
];
/// The leg over the underside, m; half a corner's side; the beams' axis over
/// the underside, m.
const HIGH: f64 = 3.8;
const HALF: f64 = 1.2;
const AXIS: f64 = 0.5;

/// The same tied two by two.
fn pairs() -> String {
    FRAME
        .replace("version = 2", "version = 5")
        .replace("[frame]", "[frame]\nties = \"along\"")
}

fn run(text: &str, feet: [[f64; 3]; 4]) -> Results {
    calculated(text, feet).0
}

/// The results and their report.
fn calculated(text: &str, feet: [[f64; 3]; 4]) -> (Results, String) {
    let foundation = FoundationType::parse(text).unwrap();
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (AT.iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{}", k + 1),
                position: [*x, *y, 0.3],
                diameter: None,
                bending_stiffness: None,
            })
            .collect(),
        cases: vec![CaseLoads {
            stands: None,
            case: "wind".into(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: feet
                .map(|force| FootLoad {
                    force,
                    moment: [0.0; 3],
                })
                .to_vec(),
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    };
    let input = Input {
        foundation: &foundation,
        ground: &GroundProfile::parse(GRAVEL).unwrap(),
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let mut r = calculate(&input).unwrap();
    sections::add(&mut r, &input, &Profiles::default());
    let html = document(&input, &r, "2026-12-29").html();
    (r, html)
}

/// What stands on the base of `foot` in each state.
fn bases(r: &Results, foot: usize) -> Vec<&OnBase> {
    (r.feet[foot].methods.iter())
        .flat_map(|m| &m.cases)
        .flat_map(|c| &c.base)
        .collect()
}

fn inside<'a>(r: &'a Results, foot: usize, id: &str) -> &'a CaseResult {
    let m = (r.inside[foot].methods.iter()).find(|m| m.id == id);
    &m.unwrap_or_else(|| panic!("{id}")).cases[0]
}

fn frame<'a>(r: &'a Results, id: &str) -> &'a CaseResult {
    &r.frame.iter().find(|m| m.id == id).unwrap().cases[0]
}

fn named(c: &CaseResult, of: &str) -> f64 {
    let v = c.values.iter().find(|v| v.name.starts_with(of));
    v.unwrap_or_else(|| panic!("{of}: {:?}", c.values)).value
}

fn near(a: f64, b: f64, share: f64) {
    assert!((a - b).abs() <= share * b.abs().max(1.0), "{a} is not {b}");
}

/// The corner is in equilibrium with what is said of the beams' ends: the
/// leg's push is what the ground gets and what the ends hold up; and what
/// tips the leg is what tips the base and what the ends turn back.
#[test]
fn the_ends_of_the_beams_and_the_ground_hold_the_leg() {
    // (One leg pulls and pushes otherwise than the next: beams bend and twist
    // both ways.)
    let feet = [
        [20e3, 8e3, 300e3],
        [20e3, 8e3, -480e3],
        [20e3, 8e3, -420e3],
        [20e3, 8e3, 240e3],
    ];
    for text in [FRAME, &pairs()] {
        let r = run(text, feet);
        let mut turned = 0.0_f64;
        for (foot, [right, ahead, up]) in feet.into_iter().enumerate() {
            let all = bases(&r, foot);
            assert!(all.len() > 8);
            for on in all {
                let held: f64 = on.beams.iter().map(|b| b.up).sum();
                near(held - on.load.force[2], -up, 1e-6);
                // About x and y, the beams' own axes aside: M and the push of
                // their ends. What acts level at the ends stands on the axis.
                for axis in [0, 1] {
                    let about = 1 - axis;
                    let sign = if about == 0 { 1.0 } else { -1.0 };
                    let leg = -sign * [right, ahead][axis] * HIGH;
                    let ends: f64 = (on.beams.iter())
                        .filter(|b| b.axis == axis)
                        .map(|b| sign * b.out * (HALF * b.up + b.moment[0]))
                        .sum();
                    let twist: f64 = (on.beams.iter())
                        .filter(|b| b.axis == about)
                        .map(|b| b.twist)
                        .sum();
                    let base = {
                        let [x, y] = on.load.moment_at(HIGH);
                        [x, y][about]
                    };
                    let level: f64 = (on.beams.iter())
                        .map(|b| if b.axis == axis { b.axial } else { b.level })
                        .map(|f| f.abs() * AXIS)
                        .sum();
                    // (The ground's own twist, which it was already given as
                    // the base's, is in the beam's too: with it or without.)
                    let left = base - leg - ends;
                    let slack = level + 1e3;
                    assert!(
                        left >= twist.min(0.0) - slack && left <= twist.max(0.0) + slack,
                        "{left} is not {twist} but for {slack}"
                    );
                    turned = turned.max(ends.abs());
                }
            }
        }
        assert!(turned > 100e3, "{turned}");
    }
}

/// A foot of `r` under a chimney's half width `c`: the largest moment that
/// pulls the lower bars, by the sums of what is beyond the chimney's face on
/// each of its sides, in every state.
fn by_hand(r: &Results, foot: usize, c: f64) -> Vec<f64> {
    let a = HALF - c;
    let mut all = Vec::new();
    for on in bases(r, foot) {
        for (axis, out) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
            // The ground beyond, by the plane under a base that presses
            // everywhere; less the weights.
            let even = on.down / (4.0 * HALF * HALF);
            let steep = 12.0 * on.moment[axis] / (2.0 * HALF).powi(4);
            if on.moment[0].abs() + on.moment[1].abs() > on.down * HALF / 3.0 {
                continue;
            }
            let under = 2.0 * HALF * (even - on.over) * a * a / 2.0
                + 2.0 * HALF * out * steep * (a * a * c / 2.0 + a * a * a / 3.0);
            let of = |b: &BeamEnd| {
                if b.axis == axis {
                    return if b.out * out > 0.0 {
                        b.moment[0] + b.up * a
                    } else {
                        0.0
                    };
                }
                let way = if axis == 1 { out } else { -out };
                b.up / (2.0 * HALF) * a * a / 2.0
                    + way * 12.0 * b.twist / (2.0 * HALF).powi(3)
                        * (a * a * c / 2.0 + a * a * a / 3.0)
            };
            all.push(under + on.beams.iter().map(of).sum::<f64>());
        }
    }
    all
}

/// The corner bends about its chimney by what the beams' ends bring, not by
/// the ground under it alone: 0.7 m beyond a chimney 1 m wide.
#[test]
fn a_corner_bends_by_its_beams() {
    for text in [FRAME, &pairs()] {
        let r = run(text, WIND);
        let c = FoundationType::parse(text).unwrap();
        let c = c.footing.unwrap().chimney_width.unwrap().si() / 2.0;
        let along = inside(&r, 1, "section-pad-below");
        assert_eq!(along.open, None);
        let all = by_hand(&r, 1, c);
        let most = all.iter().copied().fold(0.0, f64::max);
        // (The largest stress need not be where the largest moment is.)
        let given = named(along, "bending moment, the pad's whole width");
        assert!(given > 0.0);
        let off = all
            .iter()
            .map(|m| (m - given).abs())
            .fold(f64::MAX, f64::min);
        assert!(
            off < 1e-6 * given,
            "{given} is none of them, the nearest {off} off"
        );
        let ground: f64 = (bases(&r, 1).iter())
            .map(|on| on.down / 5.76 * 2.4 * (HALF - c).powi(2) / 2.0)
            .fold(0.0, f64::max);
        assert!(most > 1.5 * ground, "{most} {ground}");
    }
}

/// The bars of the beams that run through a corner are its bars; a beam's bar
/// that ends just behind the chimney's near face is not held there.
#[test]
fn the_beams_bars_hold_the_corner() {
    let r = run(FRAME, WIND);
    let below = inside(&r, 1, "section-pad-below");
    assert!(
        named(below, "largest pull of a lower bar") > 0.0,
        "{below:?}"
    );
    let bond = |r: &Results| named(inside(r, 1, "section-pad-below-ends"), "bond needed");
    let far = bond(&r);
    // From the corner's edge on: 0.7 m to the chimney's face, and 0.8 m more.
    let short = FRAME.replace("into = \"2300 mm\"", "into = \"1500 mm\"");
    assert!(bond(&run(&short, WIND)) > 1.5 * far);
}

/// The twist said is all that tips a corner about the beam: 20 kN on 3.8 m and
/// what bends the beam that meets it there; never less than the frame's own.
#[test]
fn the_twist_is_a_bound() {
    let r = run(FRAME, WIND);
    let forces = frame(&r, FORCES);
    let twist = forces.bent.iter().map(|b| b.twist).fold(0.0, f64::max);
    near(named(forces, "twisting moment"), twist, 1e-9);
    for foot in 0..4 {
        for on in bases(&r, foot) {
            for b in &on.beams {
                let base = on.load.moment_at(HIGH)[b.axis].abs();
                assert!(b.most <= twist * 1.000_001);
                assert!(
                    b.most * 1.000_001 >= base + b.twist.abs() - 80e3,
                    "{b:?} {base}"
                );
                assert!(b.most * 1.000_001 >= base && b.most * 1.000_001 >= b.twist.abs());
            }
        }
    }
}

/// A beam that tilts takes more of its ground than one that does not: the
/// push on the width that has it in its middle, 1/(b'/b)² as much.
#[test]
fn a_tilted_beam_takes_more_of_its_ground() {
    let r = run(FRAME, WIND);
    let c = frame(&r, "frame-bearing");
    let of = |name: &str| named(c, name);
    let (p, most) = (of("largest pressure"), of("pressure the ground carries"));
    let (e, wide) = (of("it tilts"), of("width with"));
    near(wide, 2.4 - 2.0 * e, 1e-9);
    assert!(e > 0.01, "{e}");
    near(c.ratio.unwrap(), p / most * (2.4 / wide).powi(2), 1e-12);
}

/// The leg's own pull goes through the pad round the chimney, not only what
/// its footing keeps of it: 360 kN round 4 m of chimney.
#[test]
fn the_legs_own_pull_goes_through_the_corner() {
    let r = run(FRAME, WIND);
    let c = inside(&r, 0, "section-pad-around");
    let d = named(c, "depth to the bars");
    assert!(named(c, "shear round") * d >= 360e3 / 4.0, "{c:?}");
}

/// Beside two free edges a section round the chimney is shorter than the
/// chimney is round, and the force beside its middle: two sides of 0.7 + 1.0 =
/// 1.7 m, 3.4 m where the chimney has 4 m round it, their middle 0.075 m from
/// the chimney's each way. By hand, about the axis that halves its corner and
/// the one across: P·(1/3.4 + 6·0.075/1.7²) + M·(3 + 1.5)/1.7², where 0.25·P +
/// 0.75·M are all round the chimney.
#[test]
fn beside_free_edges_the_chimney_goes_through_less() {
    let r = run(FRAME, WIND);
    let c = inside(&r, 1, "section-pad-around");
    let of = |name: &str| named(c, name);
    near(of("length of the section"), 3.4, 1e-9);
    near(of("the force beside"), 0.075 * 2.0_f64.sqrt(), 1e-9);
    let says = |c: &CaseResult, t: &str| c.notes.iter().any(|n| n.contains(t));
    assert!(says(c, "free edges: right and behind"), "{:?}", c.notes);
    let tau = of("shear round") * of("depth");
    // The leg's own: 480 kN and the chimney, 1 m² · 2.8 m of 2400 kg/m³; 20 kN
    // 2.8 m up, towards the free edge on the right.
    let long = 1.7_f64;
    let straight = 1.0 / 3.4 + 6.0 * 0.075 / long.powi(2);
    let (p, m) = (480e3 + 2.8 * 2400.0 * 9.80665, 20e3 * 2.8);
    let own = p * straight + m * 4.5 / long.powi(2);
    assert!(tau >= own * 0.999_999, "{tau} {own}");
    assert!(own > 1.8 * (0.25 * p + 0.75 * m));
    // The state that counts, whichever way its moment turns: √(4.5 · 5) at most.
    let (p, m) = (of("the chimney pushes"), of("its moment"));
    let most = p * straight + m * 22.5_f64.sqrt() / long.powi(2);
    assert!(
        tau <= most * 1.000_001 && tau > p * straight,
        "{tau} {most}"
    );
    // A pair has three free edges.
    let r = run(&pairs(), WIND);
    assert!(says(inside(&r, 1, "section-pad-around"), "free edges"));
}

/// With its bars only the punching is left to say.
#[test]
fn with_bars_only_the_punching_is_left() {
    for text in [FRAME, &pairs()] {
        let r = run(text, WIND);
        let said = |what: &str| r.not_calculated.iter().any(|n| n.contains(what));
        assert!(said("punches through a wide beam"));
        assert!(!said("that tilts") && !said("across its width"));
    }
}

/// The report says corner of what stands under a leg; the results keep the
/// names and ids files and design codes know. On pads with beams between them
/// it stays a pad.
#[test]
fn the_report_calls_it_a_corner() {
    for text in [FRAME.to_owned(), pairs()] {
        let (r, html) = calculated(&text, WIND);
        assert!(html.contains("Inside the concrete, corner: its lower bars"));
        assert!(html.contains("corner across the line"));
        // (No pad is left in it.)
        for said in html.split('>') {
            assert_eq!(Corners::when(true).said(said), said);
        }
        let methods = || r.inside[1].methods.iter();
        assert!(methods().any(|m| m.title == "Inside the concrete, pad: its lower bars"));
        assert!(methods().any(|m| m.id == sections::PAD_BELOW));
    }
    let pads = include_str!("../../../../examples/foundations/tie-beams-with-bars.ohlfo");
    let (_, html) = calculated(pads, WIND);
    assert!(html.contains("Inside the concrete, pad: its lower bars"));
    assert!(!html.contains("concrete, corner"));
}
