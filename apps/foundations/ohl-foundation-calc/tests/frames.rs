// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Footings tied by beams: against separate footings, one stiff body, the
//! program of the structures and calculations by hand (invented numbers).

use ohl_foundation_calc::feet::Places;
use ohl_foundation_calc::frame::{Base, Beam, Bed, Corner, Frame, Load, Pulled};
use ohl_foundation_calc::framed::{BEARING, FORCES};
use ohl_foundation_calc::report::{document, summary};
use ohl_foundation_calc::result::{CaseResult, MethodResult};
use ohl_foundation_calc::{Input, Results, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};
use ohl_structures_fe as fe;

const PAD: &str = r#"
    id = "pad"
    [footing]
    length = "2.4 m"
    width = "2.4 m"
    pad_height = "0.6 m"
    chimney_width = "0.7 m"
    depth = "2.5 m"
    above_ground = "0.3 m"
    contact = "backfilled"
    [concrete]
    density = "2400 kg/m3"
"#;

/// Beams above the pads, on fill: they hang.
const TIED: &str = r#"
    [frame]
    width = "0.5 m"
    height = "0.8 m"
    underside = "1.6 m"
    on_ground = false
    origin = "test"
    elasticity = "30 GPa"
    cracked_share = 0.4
"#;

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    [water]
    depth = "2 m"
    [[layer]]
    name = "Sand"
    weight = "19 kN/m3"
    weight_saturated = "21 kN/m3"
    friction_angle = "33 deg"
    stiffness = "50 MPa"
    stiffness_upper = "150 MPa"
    poisson_ratio = 0.3
"#;

/// The ground with its one stiffness: nothing of it stiffer than elsewhere, and
/// no footing on softer ground than the next.
fn known(ground: &str) -> String {
    ground.replace("    stiffness_upper = \"150 MPa\"\n", "")
}

const AT: [[f64; 2]; 4] = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]];
const TIP: [[f64; 3]; 4] = [
    [30e3, 4e3, 250e3],
    [40e3, -6e3, -420e3],
    [35e3, 5e3, -400e3],
    [25e3, 3e3, 200e3],
];

/// Without the horizontal forces, whose moment over the frame's depth ends as
/// a pull and a push on its feet too.
const UPRIGHT: [[f64; 3]; 4] = [
    [0.0, 0.0, 250e3],
    [0.0, 0.0, -420e3],
    [0.0, 0.0, -400e3],
    [0.0, 0.0, 200e3],
];

fn loads(cases: &[[[f64; 3]; 4]]) -> SupportLoads {
    SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (AT.iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{k}"),
                position: [*x, *y, 0.3],
                diameter: None,
                bending_stiffness: None,
            })
            .collect(),
        cases: (cases.iter().enumerate())
            .map(|(k, feet)| CaseLoads {
                stands: None,
                case: format!("wind {k}"),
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
            })
            .collect(),
        failed: Vec::new(),
        notes: Vec::new(),
    }
}

fn result(foundation: &str, ground: &str, loads: &SupportLoads) -> Result<Results, String> {
    let (foundation, ground) = (
        FoundationType::parse(foundation).unwrap(),
        GroundProfile::parse(ground).unwrap(),
    );
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads,
        rotation_limit: None,
        software: "test",
    };
    let r = calculate(&input)?;
    let html = document(&input, &r, "2026-12-23").html();
    assert!(!html.contains("NaN") && !html.contains("inf "));
    for verdict in ["passed", "failed", "fulfilled", "adequate", "OK"] {
        assert!(!html.contains(verdict), "{verdict}");
    }
    Ok(r)
}

fn run(foundation: &str, ground: &str, cases: &[[[f64; 3]; 4]]) -> Results {
    result(foundation, ground, &loads(cases)).unwrap()
}

fn method<'a>(r: &'a Results, foot: usize, id: &str) -> &'a MethodResult {
    r.feet[foot].methods.iter().find(|m| m.id == id).unwrap()
}

fn whole<'a>(r: &'a Results, id: &str) -> &'a CaseResult {
    &r.together().find(|m| m.id == id).unwrap().cases[0]
}

/// (Against nothing at all: 1e-7, of a tilt or a movement in metres.)
fn near(a: f64, b: f64, rel: f64) {
    let most = if b.abs() < 1e-12 { 1e-7 } else { rel * b.abs() };
    assert!((a - b).abs() <= most, "{a} is not {b}");
}

/// Beams as good as not there: every result is that of separate footings.
/// The report has every foot with where it stands: in its headings, in the
/// columns of feet and of beams, under the drawing of the moments; the results
/// have the ids alone.
#[test]
fn the_report_says_where_each_foot_stands() {
    let loads = loads(&[TIP]);
    let (foundation, ground) = (
        FoundationType::parse(&format!("{PAD}{TIED}")).unwrap(),
        GroundProfile::parse(SAND).unwrap(),
    );
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let r = calculate(&input).unwrap();
    let doc = document(&input, &r, "2026-12-27");
    let places = Places::of(&loads.feet);
    let (mut feet, mut beams) = (0, 0);
    for t in doc.tables() {
        for (k, c) in t.columns.iter().enumerate() {
            for cell in t.rows.iter().map(|r| &r.0[k]).filter(|c| !c.is_empty()) {
                match c.name.as_str() {
                    "Foot" => {
                        let id = cell.split(' ').next().unwrap();
                        assert_eq!(*cell, places.named(id));
                        assert!(cell.contains(" ("), "{cell}");
                        feet += 1;
                    }
                    "Beam" => {
                        assert_eq!(cell.matches(" (").count(), 2, "{cell}");
                        beams += 1;
                    }
                    _ => assert!(!cell.contains("foot F1:"), "{cell}"),
                }
            }
        }
    }
    assert!(feet >= 4 && beams == 4, "{feet} {beams}");
    let html = doc.html();
    for said in [
        "<h2>Methods, foot F0 (behind, left)</h2>",
        "<td>F1 (behind, right)–F2 (ahead, right)</td>",
        ">behind, right</text>",
    ] {
        assert!(html.contains(said), "{said}");
    }
    assert_eq!(r.feet[0].foot, "F0");
    assert!(!summary(&r).iter().any(|l| l.contains("(behind, ")));
}

#[test]
fn beams_without_stiffness_leave_separate_footings() {
    let thin = TIED
        .replace("0.5 m", "0.0000001 m")
        .replace("0.8 m", "0.0001 m")
        .replace("30 GPa", "1 Pa");
    let cases = [
        TIP.map(|[x, y, z]| [x, y, 0.6 * z]),
        [[20e3, 0.0, -300e3]; 4],
        [
            [10e3, 5e3, 100e3],
            [0.0; 3],
            [60e3, 0.0, -900e3],
            [10e3, 0.0, 50e3],
        ],
    ];
    let (apart, tied) = (
        run(PAD, SAND, &cases),
        run(&format!("{PAD}{thin}"), SAND, &cases),
    );
    for (a, t) in apart.feet.iter().zip(&tied.feet) {
        assert_eq!(a.methods.len(), t.methods.len());
        for (a, t) in a.methods.iter().zip(&t.methods) {
            assert_eq!((a.id, &t.missing), (t.id, &a.missing));
            for (a, t) in a.cases.iter().zip(&t.cases) {
                assert_eq!(a.open, t.open, "{}", a.title);
                match (a.ratio, t.ratio) {
                    (Some(a), Some(t)) => near(t, a, 1e-6),
                    (a, t) => assert_eq!(a, t),
                }
                if let Some(s) = a.value("s") {
                    near(t.value("s").unwrap(), s, 1e-5);
                    near(t.tilt().unwrap(), a.tilt().unwrap(), 1e-5);
                }
            }
        }
    }
    for id in ["whole-uplift", "structure-movement"] {
        let (a, t) = (whole(&apart, id), whole(&tied, id));
        match a.ratio {
            Some(a) => near(t.ratio.unwrap(), a, 1e-6),
            None => near(t.tilt().unwrap(), a.tilt().unwrap(), 1e-6),
        }
    }
}

/// Beams a thousand times as stiff: the feet go down in one plane, and the
/// pulled ones are held by the others.
#[test]
fn stiff_beams_make_one_body() {
    // (Cracked beams hold no twist, and four beams without it let one foot out
    // of the plane of the others however stiff they are.)
    let sand = &known(SAND);
    let stiff = TIED
        .replace("30 GPa", "30000 GPa")
        .replace("cracked_share = 0.4", "");
    let r = run(&format!("{PAD}{stiff}"), sand, &[UPRIGHT]);
    let apart = run(PAD, sand, &[UPRIGHT]);
    let out = |r: &Results| {
        let of = whole(r, "structure-movement");
        let named = |v: &&ohl_foundation_calc::result::Value| v.name.contains("plane through");
        of.values.iter().find(named).unwrap().value
    };
    assert!(out(&r) < 0.1 * out(&apart), "{} {}", out(&r), out(&apart));
    let up = |r: &Results| method(r, 0, "uplift").cases[0].ratio.unwrap();
    assert!(up(&r) < 0.8 * up(&apart), "{} {}", up(&r), up(&apart));
    // The structure as a whole: only the beams' weight more.
    let of = |r: &Results| whole(r, "whole-uplift").ratio.unwrap();
    let soft = run(&format!("{PAD}{TIED}"), sand, &[UPRIGHT]);
    near(of(&r), of(&soft), 1e-12);
    assert!(of(&r) < of(&apart));
}

/// What a footing is held against is its share, not its leg's load.
#[test]
fn each_part_says_which_forces_it_is_held_against() {
    let r = run(&format!("{PAD}{TIED}"), &known(SAND), &[UPRIGHT]);
    let m = method(&r, 0, "uplift");
    assert!(m.assumptions[0].text.contains("this footing's share"));
    let share = -m.cases[0].demand.vertical;
    assert!(share < 250e3 && share > 0.0, "{share}");
    assert!(m.cases[0].notes.last().unwrap().contains("states"));
    // No springs beside a footing that its beams hold upright.
    let moves = method(&r, 0, "footing-movement");
    let beside = |a: &ohl_foundation_calc::result::Assumption| a.text.contains("between springs");
    assert!(!moves.assumptions.iter().any(beside));
    let forces = whole(&r, FORCES);
    let leg = forces
        .values
        .iter()
        .find(|v| v.name.contains("foot F0: its leg"));
    near(leg.unwrap().value, -250e3, 1e-12);
    assert!(forces.ratio.is_none() && forces.resistance.is_none());
    assert_eq!(forces.beams.len(), 4);
    let (foundation, ground, loads) = (
        FoundationType::parse(&format!("{PAD}{TIED}")).unwrap(),
        GroundProfile::parse(SAND).unwrap(),
        loads(&[UPRIGHT]),
    );
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let html = document(&input, &r, "2026-12-23").html();
    for text in [
        "Which loads are used where",
        "Forces in the frame",
        "<polygon",
        "F0 (behind, left)–F1 (behind, right)",
        "share of their stiffness left once cracked",
    ] {
        assert!(html.contains(text), "{text}");
    }
    assert!(
        summary(&r)
            .iter()
            .any(|l| l.contains("underside stretched"))
    );
    // Off the ground nothing lies below the beams.
    assert!(r.frame.iter().all(|m| m.id != BEARING));
}

/// The strength of the beams stands under what is not calculated, always;
/// one of two ends that is not given does too.
#[test]
fn what_is_left_out_is_said() {
    let said = |r: &Results, what: &str| r.not_calculated.iter().any(|n| n.contains(what));
    let tied = format!("{PAD}{TIED}");
    let r = run(&tied, SAND, &[TIP]);
    assert!(said(&r, "strength of the frame's beams"));
    assert!(!said(&r, "stiffness_upper") && !said(&r, "cracked_share"));
    let r = run(
        &tied,
        &SAND.replace("stiffness_upper = \"150 MPa\"", ""),
        &[TIP],
    );
    assert!(said(&r, "stiffness_upper"), "{:?}", r.not_calculated);
    assert!(r.frame[0].missing.is_empty());
    let r = run(&tied.replace("cracked_share = 0.4", ""), SAND, &[TIP]);
    assert!(said(&r, "cracked_share"));
    // Without a value the frame needs nothing is calculated for its feet:
    // their own legs' loads are not theirs.
    for (f, g) in [
        (tied.replace("elasticity = \"30 GPa\"", ""), SAND.to_owned()),
        (tied.clone(), SAND.replace("poisson_ratio = 0.3", "")),
    ] {
        let r = run(&f, &g, &[TIP]);
        assert!(
            r.feet
                .iter()
                .all(|f| f.methods.iter().all(|m| !m.missing.is_empty()))
        );
        assert!(!r.frame[0].missing.is_empty() && r.frame[0].cases.is_empty());
        // (The legs' loads on the structure as a whole need no frame.)
        assert!(r.whole.as_ref().unwrap().missing.is_empty());
    }
}

/// A footing that holds all it can hands the rest on: its ratio stands at 1,
/// and that is said.
#[test]
fn a_footing_at_its_resistance_says_so() {
    let mut pulls = UPRIGHT;
    pulls[0][2] = 600e3;
    pulls[3][2] = -400e3;
    let r = run(&format!("{PAD}{TIED}"), SAND, &[pulls]);
    let c = &method(&r, 0, "uplift").cases[0];
    let ratio = c.ratio.unwrap_or_else(|| panic!("{c:?}"));
    assert!(ratio > 0.999 && ratio < 1.001, "{ratio}");
    let note = c
        .notes
        .iter()
        .find(|n| n.contains("holds all it can"))
        .unwrap();
    assert!(note.starts_with("NOT ON THE SAFE SIDE"), "{note}");
}

/// One pressed with more than its ground carries fails by its own ratio; the
/// beams are calculated with it at what the ground does carry as well, and
/// get more than where the ground carries anything.
#[test]
fn beams_take_what_the_ground_does_not_carry() {
    let sand = known(SAND);
    let tied = format!("{PAD}{TIED}");
    let firm = sand.replace(
        "friction_angle = \"33 deg\"",
        "friction_angle = \"33 deg\"\n    cohesion = \"500 kPa\"",
    );
    let pressed = |down: f64| {
        let mut on = [[0.0, 0.0, -200e3]; 4];
        on[1][2] = 0.0 - down;
        on
    };
    let ratio = |r: &Results| method(r, 1, "footing-bearing").cases[0].ratio.unwrap();
    let bends = |r: &Results| whole(r, FORCES).value("M").unwrap();
    let says = |r: &Results| (whole(r, FORCES).notes.iter()).any(|n| n.contains("handing on"));
    let below = [&sand, &firm].map(|g| run(&tied, g, &[pressed(400e3)]));
    assert!(ratio(&below[0]) < 1.0 && !says(&below[0]));
    assert_eq!(bends(&below[0]), bends(&below[1]));
    let over = (2..60)
        .map(|k| pressed(200e3 * f64::from(k)))
        .find(|on| ratio(&run(&tied, &sand, &[*on])) > 1.1)
        .unwrap();
    let [weak, strong] = [&sand, &firm].map(|g| run(&tied, g, &[over]));
    assert!(ratio(&weak) > 1.1 && ratio(&strong) < 1.0);
    assert!(says(&weak) && !says(&strong));
    assert!(
        bends(&weak) > 1.02 * bends(&strong),
        "{} {}",
        bends(&weak),
        bends(&strong)
    );
    // Four such: nothing takes over. They fail, and with the beams it is said
    // that theirs is not calculated; how far all goes down has no answer.
    let all = run(&tied, &sand, &[[over[1].map(|f| 1.5 * f); 4]]);
    assert!(ratio(&all) > 1.0);
    let notes = &whole(&all, FORCES).notes;
    let said = |n: &&String| n.starts_with("NOT ON THE SAFE SIDE") && n.contains("do not bring");
    assert_eq!(notes.iter().filter(said).count(), 1, "{notes:?}");
    let why = whole(&all, "structure-movement").open.clone().unwrap();
    assert!(why.contains("do not bring the rest"), "{why}");
}

/// Beams on the ground carry a part, and the ground below them is looked at.
#[test]
fn a_closed_frame_bears_on_its_beams() {
    let ring = PAD
        .replace("2.4 m", "1.0 m")
        .replace("0.6 m", "0.8 m")
        .replace("2.5 m", "1.6 m")
        + &TIED.replace("0.5 m", "1.0 m").replace("false", "true");
    let r = run(&ring, SAND, &[[[0.0, 0.0, -300e3]; 4]]);
    let share = method(&r, 0, "footing-bearing").cases[0].demand.vertical;
    assert!(share > 50e3 && share < 250e3, "{share}");
    let bearing = whole(&r, BEARING);
    let below = bearing.value("p").unwrap();
    // Between what all four legs press on the beams alone and on all of it.
    assert!(below > 1200e3 / 28.0 && below < 1200e3 / 4.0, "{below}");
    assert!(bearing.ratio.unwrap() > 0.0);
    assert!(
        r.not_calculated
            .iter()
            .any(|n| n.contains("on_ground = false"))
    );
}

/// Two legs almost off the ground on stiff gravel: what presses there creeps
/// to its value by a seventh of what is left in each turn. Every state has an
/// answer all the same (2026-12-23: one was given up as "no equilibrium").
#[test]
fn a_frame_that_settles_slowly_has_its_answer() {
    let read = |name: &str| {
        let at = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../examples/foundations/"
        );
        std::fs::read_to_string(format!("{at}{name}")).unwrap()
    };
    let mut l = loads(&[[
        [-16578.5, -31678.2, 193_679.7],
        [-24665.8, 39753.5, -248_418.7],
        [-24559.3, -39713.4, -247_795.6],
        [-16676.5, 31732.1, 194_313.8],
    ]]);
    let at = [[1.75, 1.75], [-1.75, 1.75], [-1.75, -1.75], [1.75, -1.75]];
    for (f, [x, y]) in l.feet.iter_mut().zip(at) {
        f.position = [x, y, 0.0];
    }
    // (The example as it was then, 1.6 m wide and 3 m deep.)
    let frame = read("closed-frame.ohlfo")
        .replace("2.4 m", "1.6 m")
        .replace("3.5 m", "3 m");
    let r = result(&frame, &read("gravel.ohlgr"), &l).unwrap();
    for m in &r.frame {
        assert!(m.missing.is_empty() && m.cases[0].open.is_none(), "{m:?}");
    }
    // (Its rest is one: what is left over is a billionth of the loads.)
    assert_eq!(whole(&r, FORCES).beams.len(), 4);
}

#[test]
fn what_no_frame_can_stand_on_is_refused() {
    let tied = format!("{PAD}{TIED}");
    let mut three = loads(&[TIP]);
    three.feet.pop();
    three.cases[0].feet.pop();
    let mut uneven = loads(&[TIP]);
    uneven.feet[0].position[2] = 1.3;
    let mut skew = loads(&[TIP]);
    skew.feet[0].position[0] = -4.0;
    for (l, says) in [
        (three, "stands on 3"),
        (uneven, "different heights"),
        (skew, "corners of a rectangle"),
    ] {
        let e = result(&tied, SAND, &l).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
}

/// A slab: all loads at its middle; the pull on one side and the push on the
/// other become a moment.
#[test]
fn a_slab_is_one_stiff_body() {
    let slab = PAD.replace("[footing]", "[slab]").replace("2.4 m", "9 m");
    let r = run(&slab, SAND, &[TIP]);
    assert_eq!(r.feet.len(), 1);
    assert_eq!(r.feet[0].foot, "F0+F1+F2+F3");
    let tips = &method(&r, 0, "footing-tipping").cases[0].demand;
    near(tips.vertical, 370e3, 1e-9);
    near(tips.horizontal, 130e3_f64.hypot(6e3), 1e-9);
    // About y: Σ −x F_z of the legs, 1.27 MN·m, at the surface with the
    // horizontal forces 0.3 m above it; about x: Σ y F_z.
    let about: [f64; 2] = [
        (-3.0 * 250e3) + (3.0 * 420e3) + (-3.0 * 400e3) + 3.0 * 200e3 - 0.3 * 6e3,
        (3.0 * 250e3) + (3.0 * 420e3) + (3.0 * 400e3) + 3.0 * 200e3 + 0.3 * 130e3,
    ];
    near(tips.moment, about[0].hypot(about[1]), 1e-9);
    assert!(
        r.not_calculated
            .iter()
            .any(|n| n.contains("how the slab bends"))
    );
    let small = slab.replace("9 m", "5 m");
    let e = result(&small, SAND, &loads(&[TIP])).unwrap_err();
    assert!(e.contains("does not reach"), "{e}");
}

/// The same frame in the program of the structures: nodes on springs, the
/// beams in small parts, their stiff ends as members a thousand times as
/// stiff. Every base pressed, nothing lifts: both are linear.
#[test]
fn the_structures_program_gives_the_same() {
    const E: f64 = 30e9;
    const PARTS: usize = 40;
    let (width, height) = (0.6, 0.8);
    let (area, bends) = (
        width * height,
        [
            width * height * height * height / 12.0,
            height * width * width * width / 12.0,
        ],
    );
    let (stiff, up, twist) = (0.4, 1.3, 0.02);
    let (upright, turning) = (2.0e8, [1.5e8, 2.5e8]);
    // On the ground heavy enough to press everywhere; off it hanging.
    for (springs, weight, hangs) in [(3e7, 90e3, 0.0), (0.0, 25e3, 25e3)] {
        let long = 6.0 - 2.0 * stiff;
        let beam = |ends: [usize; 2], ahead: bool| Beam {
            ends,
            ahead,
            stiff,
            height: up,
            beds: vec![Bed {
                from: 0.0,
                to: long,
                springs,
                weight,
            }],
            differ: false,
            bending: bends.map(|i| E * i),
            axial: E * area,
            twist: E / 2.0 * twist,
        };
        let frame = Frame {
            corners: AT.map(|at| Corner {
                at,
                sides: [2.0; 2],
                upright,
                turning,
                weight: 5e6,
                holds: 6e6,
                carries: f64::INFINITY,
                depth: 2.5,
                pulled: Pulled::AsPressed,
                rough: 1.0,
                along: [upright; 2],
            }),
            beams: vec![
                beam([0, 1], false),
                beam([1, 2], true),
                beam([3, 2], false),
                beam([0, 3], true),
            ],
        };
        let on: [Load; 4] = std::array::from_fn(|k| Load {
            force: [TIP[k][0], TIP[k][1]],
            down: -TIP[k][2],
            moment: [20e3, -40e3, 6e3].map(|m| m * (1.0 + k as f64)),
        });
        let ours = frame.solve(&on, Base::Holds).unwrap();
        // The base held sideways as the frame does it: 100 times all
        // corners' settlement springs, twisting at a third of the side.
        let level = 100.0 * 4.0 * upright;
        let mut m = fe::Model::default();
        let mut beam = fe::Section::elastic("beam", E, area, bends[0]);
        // (The reference puts their own y upright.)
        (beam.iy, beam.j, beam.g) = (bends[1], twist, E / 2.0);
        let mut arm = fe::Section::elastic("arm", E, area, bends[0]);
        (arm.area, arm.iy, arm.iz, arm.j) = (1e3 * area, 100.0, 100.0, 100.0);
        m.sections = vec![beam, arm];
        let node = |m: &mut fe::Model, at: [f64; 3]| {
            let k = m.nodes.len();
            m.nodes.push(fe::Node::free(&format!("n{k}"), at));
            k
        };
        let member = |m: &mut fe::Model, i: usize, j: usize, section: usize, over: bool| {
            let k = m.members.len();
            let kind = fe::MemberKind::Frame;
            let mut one = fe::Member::new(&format!("m{k}"), kind, i, j, section);
            if over {
                one.reference = Some([0.0, 0.0, 1.0]);
            }
            m.members.push(one);
        };
        let mut nodal = Vec::new();
        let push = |node: usize, down: f64| fe::NodalLoad {
            node,
            force: [0.0, 0.0, -down],
            moment: [0.0; 3],
        };
        for (k, at) in AT.iter().enumerate() {
            let base = node(&mut m, [at[0], at[1], 0.0]);
            m.nodes[base].spring = [
                level,
                level,
                upright,
                // (Turned about x it tilts along the line.)
                turning[1],
                turning[0],
                level * (2.0_f64 / 3.0).powi(2),
            ];
            nodal.push(fe::NodalLoad {
                node: base,
                force: [on[k].force[0], on[k].force[1], -on[k].down],
                moment: on[k].moment,
            });
        }
        let tops = [0, 1, 2, 3].map(|k| {
            let top = node(&mut m, [AT[k][0], AT[k][1], up]);
            member(&mut m, k, top, 1, false);
            top
        });
        let mut middles = Vec::new();
        for b in &frame.beams {
            let from = AT[b.ends[0]];
            let axis = usize::from(b.ahead);
            let mut last = tops[b.ends[0]];
            let part = long / PARTS as f64;
            let mut own = Vec::new();
            for i in 0..=PARTS {
                let mut at = [from[0], from[1], up];
                at[axis] += stiff + part * i as f64;
                let next = node(&mut m, at);
                let share = if i == 0 || i == PARTS { 0.5 } else { 1.0 };
                m.nodes[next].spring[2] = springs * part * share;
                nodal.push(push(next, hangs * part * share));
                member(&mut m, last, next, usize::from(i == 0), i > 0);
                last = next;
                own.push(m.members.len() - 1);
            }
            member(&mut m, last, tops[b.ends[1]], 1, false);
            middles.push(own);
            // What hangs is in the corners' weight already.
            for end in b.ends {
                nodal.push(push(end, -hangs * long / 2.0));
            }
        }
        let options = fe::Options {
            nonlinear: false,
            ..fe::Options::default()
        };
        let theirs = fe::solve(
            &m,
            &fe::Loads {
                nodal,
                ..fe::Loads::default()
            },
            &options,
            &fe::default_budget(),
        )
        .unwrap();
        for k in 0..4 {
            let (o, t) = (&ours.corners[k].movement, &theirs.displacements[k]);
            let largest = t[2].abs();
            assert!((o[2] + t[2]).abs() < 3e-3 * largest, "{k}: {o:?} {t:?}");
            for i in [3, 4] {
                assert!(
                    (o[i] - t[i]).abs() < 3e-3 * t[3].hypot(t[4]),
                    "{k}: {o:?} {t:?}"
                );
            }
        }
        for (b, own) in ours.beams.iter().zip(&middles) {
            // At both faces: the ends of the first and the last part.
            let first = &theirs.members[own[1]];
            let last = &theirs.members[own[PARTS]];
            let ends = [first.end_forces[5], last.end_forces[11]].map(f64::abs);
            let (one, two) = (b.stations[0], *b.stations.last().unwrap());
            let most = ends[0].max(ends[1]);
            println!(
                "{} {} / {ends:?}; N {} {}",
                one.moment, two.moment, b.axial, first.axial
            );
            near(b.axial, first.axial, 5e-3);
            assert!((one.moment.abs() - ends[0]).abs() < 5e-3 * most);
            assert!((two.moment.abs() - ends[1]).abs() < 5e-3 * most);
        }
    }
}

/// The tilt (mm per m) of the pulled and the pressed pads of four on piles
/// 1.1 m apart, tied by beams and pushed at the tower's top, where the middles
/// of the pads rise and settle as given (mm).
fn tilts_of_the_full_scale_frame(rises: f64, settles: f64) -> [f64; 2] {
    const APART: f64 = 4.84;
    const SIDE: f64 = 2.4;
    const THICK: f64 = 0.8;
    const WIDTH: f64 = 0.6;
    const ELASTICITY: f64 = 40e9;
    const PUSHES: f64 = 1200e3;
    const PUSHES_DOWN: f64 = 450e3;
    const PUSHED_AT: f64 = 15.0;
    const PILES_APART: f64 = 1.1;
    let moves = [-rises * 1e-3, settles * 1e-3];
    // Per leg: the overturning moment on two of each side, and the push down.
    let turns = PUSHES * PUSHED_AT / APART / 2.0;
    let legs = [PUSHES_DOWN / 4.0 - turns, PUSHES_DOWN / 4.0 + turns];
    let half = APART / 2.0;
    let at = [[-half, -half], [half, -half], [half, half], [-half, half]];
    // (The two pads the tower lifts, those it presses.)
    let pressed = [0, 1, 1, 0];
    let on = pressed.map(|k| Load {
        force: [PUSHES / 4.0, 0.0],
        down: legs[k],
        moment: [0.0, PUSHES / 4.0 * THICK, 0.0],
    });
    let area = WIDTH * THICK;
    let beam = |ends, ahead| Beam {
        ends,
        ahead,
        stiff: SIDE / 2.0,
        height: THICK / 2.0,
        beds: vec![Bed {
            from: 0.0,
            to: APART - SIDE,
            springs: 0.0,
            weight: 0.0,
        }],
        differ: false,
        bending: [THICK, WIDTH].map(|h| area * h * h / 12.0 * ELASTICITY),
        axial: area * ELASTICITY,
        twist: 0.0,
    };
    let mut springs = [legs[0] / moves[0], legs[1] / moves[1]];
    for _ in 0..200 {
        let frame = Frame {
            corners: std::array::from_fn(|k| {
                let upright = springs[pressed[k]];
                Corner {
                    at: at[k],
                    sides: [SIDE; 2],
                    upright,
                    turning: [upright * (PILES_APART / 2.0).powi(2); 2],
                    // (Piles pull too: nothing lifts or gapes.)
                    weight: 1e9,
                    holds: 2e9,
                    carries: f64::INFINITY,
                    depth: 1.0,
                    pulled: Pulled::AsPressed,
                    rough: 1.0,
                    along: [upright; 2],
                }
            }),
            beams: vec![
                beam([0, 1], false),
                beam([1, 2], true),
                beam([3, 2], false),
                beam([0, 3], true),
            ],
        };
        let s = frame.solve(&on, Base::Holds).unwrap();
        let next = [0, 1].map(|k| s.corners[k].load.down / moves[k]);
        assert!(next.iter().all(|k| *k > 0.0));
        let change = (0..2).map(|k| (next[k] / springs[k] - 1.0).abs());
        if change.fold(0.0, f64::max) < 1e-9 {
            // Tipped right the pads go down on the right, all of them.
            return [0, 1].map(|k| s.corners[k].movement[4] * 1e3);
        }
        springs = next;
    }
    panic!("the springs do not settle");
}

/// NOT A CONFIRMATION, and so no benchmark: the calculation tilts the pads of
/// the one full-scale frame found much more than was measured, and the
/// pressed ones more than its authors' finite elements do.
///
/// D. Kyung, Y. Choi, S. Jeong and J. Lee, Energies 8 (2015), 4963-4982,
/// figures 8 and 9c, table 2. The movements are read off figure 9c by its
/// pixels (34 to a millimetre; a marker to about 0.05 mm, a tilt to about
/// 0.05 mm/m), the distance of the piles off figure 8a. The pads' middles are
/// given to the calculation, their tilt is compared; the beams as the
/// authors calculate them, uncracked (their reinforcement is not given).
/// Today's values are held closely, so that a change of the solver is seen.
#[test]
fn a_full_scale_frame_tilts_less_than_calculated() {
    // Measured: outer and inner edges, 2.40 m apart, at 8.71 and 5.66 mm up,
    // 0.71 and 3.48 mm down.
    let measured = [(8.71 - 5.66) / 2.40, (3.48 - 0.71) / 2.40];
    let ours = tilts_of_the_full_scale_frame(7.2, 2.1);
    println!("measured {measured:?}, calculated {ours:?}");
    // The authors' own calculation: 7.53 and 3.97 mm up, 0.16 and 3.04 down,
    // 1.95 m apart.
    let theirs = [(7.53 - 3.97) / 1.95, (3.04 - 0.16) / 1.95];
    let with_theirs = tilts_of_the_full_scale_frame(6.2, 2.0);
    println!("their finite elements {theirs:?}, calculated {with_theirs:?}");
    for (k, today) in [1.971, 1.854].into_iter().enumerate() {
        assert!(ours[k] > 1.4 * measured[k]);
        near(ours[k], today, 1e-3);
    }
    for (k, today) in [1.739, 1.635].into_iter().enumerate() {
        near(with_theirs[k], today, 1e-3);
    }
}

/// How long 100 load cases take in every state, for `cargo test --release
/// -- --ignored --nocapture`.
#[test]
#[ignore = "measures time"]
fn time_of_a_hundred_load_cases() {
    let cases: Vec<[[f64; 3]; 4]> = (0..100)
        .map(|k| {
            let turn = f64::from(k) * 0.0628;
            TIP.map(|[x, y, z]| {
                let (s, c) = turn.sin_cos();
                [
                    x * c - y * s,
                    x * s + y * c,
                    z * (0.6 + 0.005 * f64::from(k)),
                ]
            })
        })
        .collect();
    let l = loads(&cases);
    for (what, frame) in [
        ("hanging", TIED.to_owned()),
        ("on the ground", TIED.replace("false", "true")),
        ("separate", String::new()),
    ] {
        let start = std::time::Instant::now();
        let foundation = FoundationType::parse(&format!("{PAD}{frame}")).unwrap();
        let ground = GroundProfile::parse(SAND).unwrap();
        let r = calculate(&Input {
            foundation: &foundation,
            ground: &ground,
            loads: &l,
            rotation_limit: None,
            software: "test",
        })
        .unwrap();
        let open = r.feet[0].methods.iter().flat_map(|m| &m.cases);
        let open = open.filter(|c| c.open.is_some()).count();
        println!("{what}: {:?}, {open} open", start.elapsed());
    }
}
