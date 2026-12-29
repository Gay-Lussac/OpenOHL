// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The steel inside a foundation, its clashes, its cover and what it takes,
//! against numbers worked out by hand.

use std::collections::BTreeMap;

use ohl_core::units::Stress;

use crate::clash::{Clash, alike};
use crate::foundation::FoundationType;
use crate::inside::{Bar, Inside, Leg, Profile, Profiles, Solid, What};

const PAD: &str = r#"
format = "ohl-foundation"
version = 2
id = "a"
[footing]
length = "2.8 m"
width = "2.8 m"
pad_height = "0.5 m"
chimney_width = "0.7 m"
depth = "2.5 m"
above_ground = "0.3 m"
[steel]
density = "7850 kg/m3"
"#;

const BARS: &str = r#"
[footing.chimney_bars]
cover = "50 mm"
number = 8
diameter = "16 mm"
foot = "300 mm"
links = { diameter = "10 mm", spacing = "200 mm", lap = "200 mm" }
[footing.pad_bars]
cover = "50 mm"
below_along = { diameter = "14 mm", spacing = "150 mm", bent = "250 mm" }
below_across = { diameter = "14 mm", spacing = "150 mm", bent = "250 mm" }
above_along = { diameter = "10 mm", spacing = "200 mm" }
"#;

fn read(more: &str) -> FoundationType {
    FoundationType::parse(&format!("{PAD}{more}")).unwrap()
}

/// Feet at the corners of 4 m × 4 m, their concrete's top at 0.
fn feet() -> Vec<[f64; 3]> {
    vec![
        [2.0, 2.0, 0.0],
        [-2.0, 2.0, 0.0],
        [-2.0, -2.0, 0.0],
        [2.0, -2.0, 0.0],
    ]
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

fn all(i: &Inside, what: What) -> Vec<&Bar> {
    i.bars.iter().filter(|b| b.what == what).collect()
}

/// A leg of an angle 100 × 100 × 10, density 7850, under the first foot, 1 in
/// 10 outwards both ways.
fn profiles() -> Profiles {
    let of = |name: &str, b: f64, t: f64| Profile {
        density: Some(7850.0),
        ..Profile::of_angle(name, b, b, t)
    };
    let n = (1.0f64 + 0.01 + 0.01).sqrt();
    let leg = Leg {
        profile: Some(of("L 100 x 10", 0.1, 0.01)),
        axes: [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]],
        down: [0.1 / n, 0.1 / n, -1.0 / n],
    };
    Profiles {
        legs: vec![Some(leg)],
        sections: BTreeMap::from([("L 80 x 8".to_owned(), of("L 80 x 8", 0.08, 0.008))]),
    }
}

#[test]
fn bars_of_a_footing_by_hand() {
    let i = read(BARS).inside(&feet(), &Profiles::default());
    // Uprights: 50 + 10 + 8 mm in from the side; from 50 mm under the top
    // down onto the pad's two layers of 14 mm, 0.5 − 0.05 − 0.028 m under its
    // top, and 0.3 m out: 2.8 − 0.05 − 0.086 + 0.3.
    let up = all(&i, What::Upright);
    assert_eq!(up.len(), 32);
    near(up[0].length, 2.964);
    assert_eq!(up[0].bends, 1);
    near(up[0].line[0][0], 2.0 - 0.282);
    near(up[0].line[0][2], -0.05);
    // Links between −0.055 and −2.295 m, 200 mm at most: 12 gaps.
    let links = all(&i, What::Link);
    assert_eq!(links.len(), 4 * 13);
    near(links[0].length, 4.0 * 0.59 + 0.2);
    assert_eq!((links[0].bends, links[0].not_closed), (4, false));
    // Below: ends 57 mm from the side, 250 mm up; beside each other from
    // 71 mm to 71 mm, 2.658 m in 18 gaps.
    for what in [What::BelowAlong, What::BelowAcross] {
        let b = all(&i, what);
        assert_eq!(b.len(), 4 * 19);
        near(b[0].length, 2.0 * 1.343 + 0.5);
        assert_eq!(b[0].bends, 2);
    }
    near(all(&i, What::BelowAlong)[0].line[1][2], -2.8 + 0.057);
    near(all(&i, What::BelowAcross)[0].line[1][2], -2.8 + 0.071);
    // Above, straight: 2.662 m in 14 gaps.
    let b = all(&i, What::AboveAlong);
    assert_eq!(b.len(), 4 * 15);
    near(b[0].length, 2.7);
    near(b[0].line[0][2], -2.3 - 0.055);
    // Every bar's cover is what is given, to its links or its first layer.
    let f = read(BARS);
    let covers = i.covers(&f.bodies(&feet(), None));
    let of = |w: What| covers.iter().find(|c| c.what == w).unwrap().least;
    near(of(What::Link), 0.05);
    near(of(What::BelowAlong), 0.05);
    near(of(What::BelowAcross), 0.05);
    near(of(What::AboveAlong), 0.05);
    near(of(What::Upright), 0.05);
}

#[test]
fn quantities_of_a_footing_by_hand() {
    let q = read(BARS).quantities(&feet(), &Profiles::default());
    // Pad 2.8 × 2.8 × 0.5 and chimney 0.7 × 0.7 × 2.3 m, four times.
    near(q.volume(), 4.0 * (3.92 + 1.127));
    near(q.formwork(), 4.0 * (4.0 * 2.8 * 0.5 + 4.0 * 0.7 * 2.3));
    let by = q.by_diameter();
    let kg = |d: f64, l: f64| 7850.0 * std::f64::consts::FRAC_PI_4 * d * d * l;
    let long = [
        (0.010, 4.0 * (13.0 * 2.56 + 15.0 * 2.7)),
        (0.014, 4.0 * 38.0 * 3.186),
        (0.016, 32.0 * 2.964),
    ];
    assert_eq!(by.len(), 3);
    for (d, (diameter, length)) in by.iter().zip(long) {
        near(d.diameter, diameter);
        near(d.length, length);
        near(d.mass.unwrap(), kg(diameter, length));
    }
    assert_eq!(by[0].bends, 4 * 13 * 4);
    // (1 m of 16 mm weighs 1.578 kg.)
    assert!((kg(0.016, 1.0) - 1.578).abs() < 5e-4);
    // (Bars, and nothing said of how the leg is held.)
    assert_eq!(q.not_counted, [NO_HOLD]);
}

const NO_HOLD: &str = "the leg's or pole's hold: no stub, plate or bolts";

#[test]
fn what_is_not_given_is_said_and_never_filled_in() {
    let text = format!("{PAD}[footing.chimney_bars]\nnumber = 8\ndiameter = \"16 mm\"\n")
        .replace("[steel]\ndensity = \"7850 kg/m3\"\n", "");
    let f = FoundationType::parse(&text).unwrap();
    let i = f.inside(&feet(), &Profiles::default());
    assert!(i.is_empty());
    let open: Vec<&str> = i.open.iter().map(|o| o.text.as_str()).collect();
    assert_eq!(
        open,
        [
            "not drawn and not counted, the uprights: cover not given",
            "no links round the uprights are given",
        ]
    );
    // A link without what closes it, a bar without a density.
    let text = format!(
        "{PAD}[footing.chimney_bars]\ncover = \"50 mm\"\n\
         links = {{ diameter = \"10 mm\", spacing = \"200 mm\" }}\n"
    );
    let text = text.replace("[steel]\ndensity = \"7850 kg/m3\"\n", "");
    let q = (FoundationType::parse(&text).unwrap()).quantities(&feet(), &Profiles::default());
    near(q.bars[0].each, 2.36);
    assert_eq!((q.bars[0].not_closed, q.bars[0].mass), (true, None));
    assert_eq!(q.not_counted.len(), 4, "{:?}", q.not_counted);
    assert_eq!(q.not_counted[3], NO_HOLD);
}

const STUB: &str = r#"
[footing.stub]
length = "1020 mm"
follows = "leg"
[[footing.stub.cleat]]
section = "L 80 x 8"
length = "100 mm"
on = "both"
depth = "600 mm"
number = 2
spacing = "200 mm"
bolts = 2
bolt_diameter = "20 mm"
"#;

#[test]
fn a_stub_follows_its_leg_with_its_cleats() {
    let f = read(STUB);
    let i = f.inside(&feet()[..1], &profiles());
    let of = |w: What| i.pieces.iter().filter(|p| p.what == w).collect::<Vec<_>>();
    let stub = of(What::Stub)[0];
    let Solid::Prism { through, .. } = &stub.shape else {
        panic!("a prism");
    };
    // 1.02 m along a leg of 1 in 10 both ways.
    let n = 1.02f64.sqrt();
    near(through[2], -1.02 / n);
    near(through[0], 0.102 / n);
    // 100 × 10 + 90 × 10 mm² of steel.
    near(stub.volume.unwrap(), 0.0019 * 1.02);
    // Two depths, two flanges, two bolts each.
    assert_eq!((of(What::Cleat).len(), of(What::CleatBolt).len()), (4, 8));
    // A bolt passes 8 + 10 mm of steel and 20 mm more on either side.
    near(
        of(What::CleatBolt)[0].volume.unwrap(),
        0.058 * std::f64::consts::FRAC_PI_4 * 0.0004,
    );
    let q = f.quantities(&feet()[..1], &profiles());
    let cleats = q.pieces.iter().find(|p| p.what == What::Cleat).unwrap();
    // 80 × 8 + 72 × 8 mm², 100 mm long, four times.
    near(cleats.mass.unwrap(), 7850.0 * 0.001216 * 0.1 * 4.0);
    // A foot whose leg is not known says so.
    let i = f.inside(&feet(), &profiles());
    assert!(
        i.open[0]
            .text
            .contains("the leg's profile is not known here")
    );
}

fn bar(what: What, line: &[[f64; 3]], diameter: f64) -> Bar {
    Bar {
        foot: Some(0),
        what,
        nr: 1,
        line: line.to_vec(),
        diameter,
        length: 0.0,
        bends: 0,
        not_closed: true,
        grade: String::new(),
    }
}

fn clashes(bars: Vec<Bar>) -> Vec<Clash> {
    Inside {
        bars,
        ..Inside::default()
    }
    .clashes()
}

#[test]
fn bars_that_touch_do_not_clash() {
    let one = bar(What::Upright, &[[0.0; 3], [0.0, 0.0, 1.0]], 0.02);
    // Crossing it 15 mm off: 20 / 2 + 10 / 2 mm, they touch.
    let two = |off: f64| {
        let line = [[off, -1.0, 0.5], [off, 1.0, 0.5]];
        bar(What::Link, &line, 0.01)
    };
    assert!(clashes(vec![one.clone(), two(0.015)]).is_empty());
    let c = clashes(vec![one.clone(), two(0.012)]);
    assert_eq!(c.len(), 1);
    near(c[0].by, 0.003);
    near(c[0].at[2], 0.5);
    assert_eq!(c[0].parts, [(What::Upright, 1), (What::Link, 1)]);
    // Standing on a bar is touching it: its end is flat.
    let under = bar(
        What::BelowAlong,
        &[[0.0, -1.0, -0.005], [0.0, 1.0, -0.005]],
        0.01,
    );
    assert!(clashes(vec![one, under]).is_empty());
}

/// An upright through an upper bar of the pad: named once with how often.
#[test]
fn an_upright_through_an_upper_bar_is_found() {
    let i = read(BARS).inside(&feet(), &Profiles::default());
    let c = alike(&i.clashes());
    // An upper bar runs through the middle, x = 0, where two uprights stand.
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0].what, [What::Upright, What::AboveAlong]);
    assert_eq!(c[0].number, 8);
    near(c[0].worst.by, 0.013);
}

#[test]
fn anchor_bolts_of_a_block() {
    let f = FoundationType::parse(
        r#"
format = "ohl-foundation"
version = 2
id = "a"
[block]
length = "2 m"
width = "2 m"
depth = "2 m"
[block.base_plate]
length = "600 mm"
width = "600 mm"
thickness = "30 mm"
grout = "20 mm"
[block.base_plate.bolts]
along = 2
across = 2
spacing_along = "400 mm"
spacing_across = "400 mm"
diameter = "30 mm"
length = "1 m"
end = "nut"
end_size = "46 mm"
end_thickness = "24 mm"
[block.bars]
cover = "50 mm"
number = 4
diameter = "20 mm"
"#,
    )
    .unwrap();
    let foot = [[0.0; 3]];
    let i = f.inside(&foot, &Profiles::default());
    let bolts: Vec<_> = (i.pieces.iter())
        .filter(|p| p.what == What::AnchorBolt)
        .collect();
    assert_eq!(bolts.len(), 4);
    // 1 m in the concrete, through 20 mm of grout and 30 mm of plate.
    near(bolts[0].length.unwrap(), 1.05);
    let Solid::Rod { from, to, .. } = bolts[0].shape else {
        panic!("a rod")
    };
    assert_eq!((from[0].abs(), from[2], to[2]), (0.2, 0.05, -1.0));
    let q = f.quantities(&foot, &Profiles::default());
    near(q.grout, 0.36 * 0.02);
    near(q.volume(), 8.0);
    // The concrete beside a nut's corner, not a cover given.
    let covers = i.covers(&f.bodies(&foot, None));
    let nut = covers.iter().find(|c| c.what == What::BoltEnd).unwrap();
    near(nut.least, 0.8 - 0.046 / 3f64.sqrt());
    assert!(i.clashes().is_empty());
}

/// Four beams that meet: at one height their bars run into each other; with
/// those along the line higher each lies on the other's, 25 mm apart, and all
/// keep their cover.
#[test]
fn bars_of_beams_that_meet_lie_over_each_other() {
    const TIED: &str = include_str!("../../../../examples/foundations/tie-beams-with-bars.ohlfo");
    let of = |text: &str| {
        FoundationType::parse(text)
            .unwrap()
            .inside(&feet(), &Profiles::default())
    };
    // The heights of the bars along the line, and across it.
    let heights = |i: &Inside, what: What| {
        let of = |axis: usize| {
            let runs = |b: &&&Bar| (b.line[1][axis] - b.line[0][axis]).abs() > 0.1;
            all(i, what).iter().find(runs).unwrap().line[0][2]
        };
        [of(1), of(0)]
    };
    let alike = of(&TIED.replace("higher = \"along\"", ""));
    let c = alike.clashes();
    assert!(!c.is_empty());
    let beams = |w: What| matches!(w, What::BeamAbove | What::BeamBelow);
    assert!(c.iter().all(|c| c.parts.iter().all(|p| beams(p.0))));
    let was = [What::BeamAbove, What::BeamBelow].map(|w| heights(&alike, w));
    near(was[0][0], was[0][1]);

    let along = of(TIED);
    assert!(along.clashes().is_empty());
    let is = [What::BeamAbove, What::BeamBelow].map(|w| heights(&along, w));
    // Above those across go down, below those along go up.
    near(is[0][0], was[0][0]);
    near(is[0][1], was[0][1] - 0.025);
    near(is[1][0], was[1][0] + 0.025);
    near(is[1][1], was[1][1]);
    let across = of(&TIED.replace("higher = \"along\"", "higher = \"across\""));
    assert!(across.clashes().is_empty());
    near(heights(&across, What::BeamAbove)[0], was[0][0] - 0.025);
}

/// The wide beams of a closed frame, their bars on to the far side of each
/// corner: none in another's place, no measure lacking, and a chimney's
/// uprights stand on the lower bars.
#[test]
fn a_closed_frame_with_its_bars_has_no_clashes() {
    let text = include_str!("../../../../examples/foundations/closed-frame-with-bars.ohlfo");
    let f = FoundationType::parse(text).unwrap();
    for apart in [3.5, 6.0] {
        let feet = [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]]
            .map(|[x, y]: [f64; 2]| [x * apart / 2.0, y * apart / 2.0, 0.0]);
        let i = f.inside(&feet, &Profiles::default());
        assert!(i.open.is_empty() && !i.bars.is_empty(), "{:?}", i.open);
        assert_eq!(i.clashes().len(), 0, "legs {apart} m apart");
    }
}

/// The uprights' feet bent round 40 mm (48 to the middle of a 16 mm bar) and
/// hooks at their heads, starter bars 0.8 m out of the pad; hooks of 15 mm +
/// 7 on the lower bars along the line.
#[test]
fn bends_hooks_and_starter_bars_by_hand() {
    const Q: f64 = 2.0 - std::f64::consts::FRAC_PI_2;
    let more = BARS
        .replace(
            "foot = \"300 mm\"",
            "foot = \"300 mm\"\nhead = \"150 mm\"\nhead_as = \"hook\"\nbend_radius = \"40 mm\"\n\
             lap = \"800 mm\"",
        )
        .replace(
            "[footing.pad_bars]",
            "[footing.pad_bars]\nbend_radius = \"15 mm\"",
        )
        .replacen(
            "bent = \"250 mm\"",
            "bent = \"200 mm\", bent_as = \"hook\"",
            1,
        );
    let i = read(&more).inside(&feet(), &Profiles::default());
    // From the pad, 2.3 m under the top, to 0.05 m under it, turned back 96 mm
    // further in (the corner one both ways) and 150 mm down.
    let up = all(&i, What::Upright);
    assert_eq!(up.len(), 32);
    let r = 0.048;
    near(
        up[0].length,
        (2.3 - 0.05 - 0.008) + 2.0 * r + 0.15 - 2.0 * Q * r,
    );
    assert_eq!(up[0].bends, 2);
    let (end, tip) = (up[0].line[0], up[0].line.last().unwrap());
    near(
        end[0],
        2.0 - 0.282 + 0.096 * std::f64::consts::FRAC_1_SQRT_2,
    );
    near(end[2], -0.05 - 0.008 - 0.15);
    near(tip[2], -2.3);
    // The starters 16 mm inside them, up to 0.8 m over the pad, their feet on
    // its lower bars: 0.422 m into it.
    let s = all(&i, What::Starter);
    assert_eq!(s.len(), 32);
    near(s[0].length, 0.8 + 0.422 - 0.008 + 0.3 - Q * r);
    near(s[0].line[0][2], -1.5);
    near(s[0].line[0][0], 2.0 - 0.282 + 0.016);
    // Hooks of 22 mm to the middle: twice 44 mm up and 200 mm back.
    let b = all(&i, What::BelowAlong);
    near(b[0].length, 2.0 * (1.343 + 0.044 + 0.2 - 2.0 * Q * 0.022));
    assert_eq!(b[0].bends, 4);
    near(b[0].line[0][2], b[0].line[b[0].line.len() / 2][2] + 0.044);
    // They touch the uprights and do not run into them.
    let clash = i.clashes();
    let of = |a: What, b: What| {
        clash
            .iter()
            .filter(|c| c.parts.map(|p| p.0) == [a, b])
            .count()
    };
    assert_eq!(of(What::Upright, What::Starter), 0, "{clash:?}");
    // The list has them apart.
    let q = read(&more).quantities(&feet(), &Profiles::default());
    let starters = q.bars.iter().find(|b| b.what == What::Starter).unwrap();
    assert_eq!((starters.number, starters.bends), (32, 1));
}

/// What cannot be bent so is said; a hook without its radius is not drawn.
#[test]
fn bends_that_do_not_fit_are_said() {
    let bad = |from: &str, to: &str| {
        let text = format!("{PAD}{}", BARS.replacen(from, to, 1));
        FoundationType::parse(&text).unwrap_err().to_string()
    };
    let foot = "foot = \"300 mm\"";
    for (to, says) in [
        ("foot = \"60 mm\"\nbend_radius = \"60 mm\"", "shorter than"),
        ("bend_radius = \"0 mm\"", "radius of the bends"),
        ("lap = \"2.3 m\"", "out of the top of the chimney"),
    ] {
        let e = bad(foot, to);
        assert!(e.contains(says), "{e}");
    }
    let e = bad(
        "cover = \"50 mm\"\nbelow_along = { ",
        "cover = \"50 mm\"\nbend_radius = \"200 mm\"\nbelow_along = { bent_as = \"hook\", ",
    );
    assert!(e.contains("a hook so round is 428 mm high"), "{e}");
    let block = "format = \"ohl-foundation\"\nversion = 2\nid = \"b\"\n[block]\nlength = \"1 m\"\n\
                 width = \"1 m\"\ndepth = \"3 m\"\n[block.bars]\nlap = \"1 m\"\n";
    let e = FoundationType::parse(block).unwrap_err().to_string();
    assert!(e.contains("a block has no pad that starter bars"), "{e}");
    // Without the radius: said, and drawn straight.
    let i = read(&BARS.replacen("bent = ", "bent_as = \"hook\", bent = ", 1))
        .inside(&feet(), &Profiles::default());
    assert_eq!(all(&i, What::BelowAlong)[0].bends, 0);
    assert!((i.open.iter()).any(|o| o.text.contains("bend_radius not given")));
}

/// Strengths are above 0, and nothing breaks before it yields; what is given is
/// written again as it was.
#[test]
fn strengths_are_as_given() {
    let with = |line: &str| {
        let bars = BARS.replacen(
            "[footing.chimney_bars]",
            &format!("[footing.chimney_bars]\n{line}"),
            1,
        );
        FoundationType::parse(&format!("{PAD}{bars}"))
    };
    let f = with("yield_strength = \"500 MPa\"").unwrap();
    let cage = f.inside_parts().cage.unwrap();
    assert_eq!(cage.yield_strength.map(Stress::si), Some(500e6));
    assert_eq!(
        FoundationType::parse(&toml::to_string(&f).unwrap()).unwrap(),
        f
    );
    let e = with("yield_strength = \"0 MPa\"").unwrap_err().to_string();
    assert!(e.contains("the yield strength"), "{e}");
    let bolts = "[footing.base_plate.bolts]\nyield_strength = \"640 MPa\"\ntensile_strength = \"400 MPa\"\n";
    let e = FoundationType::parse(&format!("{PAD}{bolts}"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("break before they yield"), "{e}");
}
