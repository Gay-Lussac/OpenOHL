// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: the ice on an insulator against values worked by hand, and what a
//! post does with it. Every value is invented.

use std::f64::consts::PI;

use ohl_core::units::{Density, ForcePerLength, Length, Stress, Temperature};
use ohl_weather::{WeatherCase, WindDirection, WindSide};

use super::*;
use crate::post::{PostLoad, own_load, post_loads};
use crate::{CaseSpan, Point, SpanWind};

/// Three spans going east; at T2 the wire on an upright post 1.6 m tall
/// (450 N, 0.3 m²; its base at 28.4 m, its top at 30 m).
fn line() -> Line {
    Line::from_json(
        r#"{
  "format": "ohl-line", "version": 17, "name": "post", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 30], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [300, 0, 28.4]}],
     "strings": [{"label": "P1", "top": "A1", "wire": "W1", "length": 1.6,
                  "angle_deg": 180.0, "weight": 450.0, "wind_area": 0.3,
                  "post": true}],
     "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]},
    {"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [600, 0, 30], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1},
               {"structure": "T3", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}}]
}"#,
    )
    .unwrap()
}

/// The same with the post's ice diameter, 220 mm.
fn with_diameter() -> Line {
    let mut l = line();
    l.structures[1].strings[0].ice_diameter = Some(0.22);
    l.validate().unwrap();
    l
}

/// Radial ice `t` mm at 900 kg/m³ and a wind of `wind` Pa from the left.
fn case(t: f64, wind: f64) -> WeatherCase {
    let mut c = WeatherCase::still("ice", Temperature::from_celsius(0.0));
    c.ice_thickness = Length::from_millimeters(t);
    c.ice_density = Some(Density::from_kilograms_per_cubic_meter(900.0));
    c.wind_pressure = Stress::from_pascals(wind);
    c.wind_from = WindSide::Left;
    c
}

/// A load of `w` N per metre of wire, without a density (glaze ice).
fn load_case(w: f64) -> WeatherCase {
    let mut c = WeatherCase::still("load", Temperature::from_celsius(0.0));
    c.ice_load = Some(ForcePerLength::from_si(w));
    c
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} {b}");
}

fn own(line: &Line, case: &WeatherCase) -> Point {
    let s = &line.structures[1];
    own_load(line, s, &s.strings[0], case).unwrap().1
}

/// 20 mm of ice at 900 kg/m³ round an insulator 1.5 m long and 220 mm over
/// its sheds: a cylinder 0.26 m wide and 1.54 m long, 0.0817631 m³,
/// 721.640 N; the wind on 0.26 × 1.54 = 0.4004 m². A wind area given larger
/// than the bare side (0.33 m²) grows in the same measure: 0.5 m² to
/// 0.606667 m².
#[test]
fn a_cylinder_of_ice_by_hand() {
    let i = iced(1.5, 0.22, 0.2, &case(20.0, 0.0)).unwrap();
    assert!((i.weight - 721.639_809).abs() < 1e-5, "{i:?}");
    close(i.wind_area, 0.4004);
    let i = iced(1.5, 0.22, 0.5, &case(20.0, 0.0)).unwrap();
    close(i.wind_area, 0.5 * 0.4004 / 0.33);
    // No ice, no length, no diameter: nothing.
    assert_eq!(iced(1.5, 0.22, 0.2, &case(0.0, 500.0)), None);
    assert_eq!(iced(0.0, 0.22, 0.2, &case(20.0, 0.0)), None);
    assert_eq!(iced(1.5, 0.0, 0.2, &case(20.0, 0.0)), None);
}

/// A load per metre of wire: as thick as on a wire of no diameter (20 N/m of
/// glaze ice: 26.665 mm), which no wire's ice exceeds — so the insulator's
/// ice weighs more than with the thickness on any wire.
#[test]
fn a_load_per_metre_lies_as_thick_as_it_can() {
    let c = load_case(20.0);
    let t = (20.0 / (PI * 913.0 * ohl_core::units::STANDARD_GRAVITY)).sqrt();
    assert!((t - 0.026_665).abs() < 1e-6);
    let i = iced(1.5, 0.22, 0.2, &c).unwrap();
    assert!((i.weight - 816.057_637).abs() < 1e-5, "{i:?}");
    close(i.wind_area, (0.22 + 2.0 * t) * (1.5 + 2.0 * t));
    for wire in [0.005, 0.03, 0.06] {
        let (on_wire, rho) = c.radial_ice(Length::from_si(wire)).unwrap();
        let mut as_there = c.clone();
        as_there.ice_load = None;
        as_there.ice_thickness = on_wire;
        as_there.ice_density = Some(rho);
        let less = iced(1.5, 0.22, 0.2, &as_there).unwrap();
        assert!(on_wire.si() < t && less.weight < i.weight, "{wire}");
        assert!(less.wind_area < i.wind_area, "{wire}");
    }
}

/// The post's own load with ice, by hand: 768.500 N of ice on its 450 N
/// (a cylinder 0.26 × 1.64 m), the wind on 0.4264 m² across the line; at
/// its base the moment of that wind at 0.8 m and the compression of both
/// weights.
#[test]
fn a_posts_own_ice_goes_to_its_base() {
    let l = with_diameter();
    let f = own(&l, &case(20.0, 300.0));
    assert!((f[2] + 450.0 + 768.499_537).abs() < 1e-5, "{f:?}");
    assert!(f[0].abs() < 1e-9);
    close(f[1].abs(), 300.0 * 0.4264);
    // The same side as without ice.
    let bare = own(&line(), &case(20.0, 300.0));
    assert!(bare[1] * f[1] > 0.0);
    let p = PostLoad {
        structure: "T2".into(),
        label: "P1".into(),
        section: None,
        base: [300.0, 0.0, 28.4],
        top: [300.0, 0.0, 30.0],
        top_force: [0.0; 3],
        own: f,
        own_with_less_ice: Vec::new(),
        clamp_moment: [0.0; 3],
        missing: Vec::new(),
        ice_left_out: false,
        rigid: None,
    };
    close(p.bending(), 0.8 * 300.0 * 0.4264);
    close(p.compression(), -f[2]);
}

/// A post the wire pulls up, by hand: level (1.6 m to the north), 2000 N up
/// at its top. Its own 450 N relieve it, 768.500 N of ice more so: its
/// moment is 1.6 × 2000 − 0.8 × 450 = 2840 N·m without the ice and
/// 2225.2 N·m with it. The larger is checked: 1775 N across its top. With a
/// wind of 300 Pa along the wire (level, across the post), the worst is the
/// wind on the ice without its weight: 2840 N·m with 0.8 × 127.92 =
/// 102.336 N·m across it, 2841.843 N·m. Pushed down by the same 2000 N, all
/// of the ice governs. An upright post pulled up: the pull at its top is the
/// tension, whatever its ice.
#[test]
fn a_post_pulled_up_is_checked_with_less_ice() {
    const ICE: f64 = 768.499_537;
    let load = |top: Point, up: f64, wind: [f64; 2]| PostLoad {
        structure: "T2".into(),
        label: "P1".into(),
        section: None,
        base: [0.0; 3],
        top,
        top_force: [0.0, 0.0, up],
        own: [wind[1], 0.0, -450.0 - ICE],
        own_with_less_ice: vec![
            [wind[1], 0.0, -450.0],
            [wind[0], 0.0, -450.0 - ICE],
            [wind[0], 0.0, -450.0],
        ],
        clamp_moment: [0.0; 3],
        missing: Vec::new(),
        ice_left_out: false,
        rigid: None,
    };
    let level = [0.0, 1.6, 0.0];
    let p = load(level, 2000.0, [0.0, 0.0]);
    close(norm3(p.base_moment()), 3200.0 - 0.8 * (450.0 + ICE));
    close(p.bending(), 2840.0);
    close(p.cantilever(), 1775.0);
    assert!(p.less_ice_governs());
    let p = load(level, 2000.0, [90.0, 127.92]);
    close(p.bending(), 2840.0f64.hypot(102.336));
    let p = load(level, -2000.0, [90.0, 127.92]);
    close(p.bending(), (3200.0 + 0.8 * (450.0 + ICE)).hypot(102.336));
    assert!(!p.less_ice_governs());
    let p = load([0.0, 0.0, 1.6], 2000.0, [0.0, 0.0]);
    close(p.tension(), 2000.0);
    close(p.compression(), 0.0);
    assert!(!p.less_ice_governs());

    // As the line's posts hold them: bare and iced, each part for itself.
    let w = case(20.0, 300.0);
    let with = post_loads(&with_diameter(), &ohl_cables::Library::default(), &w, &[]);
    let bare = own(&line(), &w);
    let p = &with[0];
    let less = [
        [p.own[0], p.own[1], bare[2]],
        [bare[0], bare[1], p.own[2]],
        bare,
    ];
    assert_eq!(p.own_with_less_ice, less);
    assert_ne!(p.own[1], bare[1]);
    // No wind: the ice's weight alone. No ice counted: nothing.
    let none = ohl_cables::Library::default();
    let of = |l: &Line, w: &WeatherCase| post_loads(l, &none, w, &[])[0].own_with_less_ice.len();
    assert_eq!(of(&with_diameter(), &case(20.0, 0.0)), 1);
    assert_eq!(of(&with_diameter(), &case(0.0, 300.0)), 0);
    assert_eq!(of(&line(), &w), 0);
}

fn norm3(v: Point) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// A wind at an angle: the full pressure on the iced area along where it
/// blows.
#[test]
fn an_oblique_wind_takes_the_iced_area() {
    let mut c = case(20.0, 300.0);
    c.wind_direction = Some(WindDirection::Angle(45.0));
    let f = own(&on_a_route(&with_diameter()), &c);
    close(f[0].hypot(f[1]), 300.0 * 0.4264);
    assert!(f[0].abs() > 1.0 && f[1].abs() > 1.0, "{f:?}");
}

/// `line` with a route going east through the towers: the angle of a wind is
/// to it.
fn on_a_route(line: &Line) -> Line {
    let mut v: serde_json::Value = serde_json::from_str(&line.to_json()).unwrap();
    v["routes"] = serde_json::json!([{"id": "main", "name": "main"}]);
    v["alignments"] = serde_json::json!([{"id": "main", "route": "main", "points": ["A", "B"]}]);
    v["alignment_points"] = serde_json::json!([{"id": "A", "position": [0.0, 0.0, 0.0]}, {"id": "B", "position": [600.0, 0.0, 0.0]}]);
    Line::from_json(&v.to_string()).unwrap()
}

/// Local ice (1.5 on one of the spans beside it) and a load case's own ice
/// (2 on the other) both count, the largest at the post; a load case's
/// lesser ice takes none off it.
#[test]
fn the_local_ice_and_a_load_cases_ice_count() {
    let weight = |l: &Line, t: f64| -own(l, &case(t, 0.0))[2];
    let plain = with_diameter();
    let mut local = plain.clone();
    local.sections[0].ice_factors = vec![SpanWind {
        span: 1,
        factor: 1.5,
    }];
    close(weight(&local, 20.0), weight(&plain, 30.0));
    let span = |span: usize, ice: f64| CaseSpan {
        span,
        ice,
        wind: 1.0,
        weight: 0.0,
    };
    let mut more = local.clone();
    more.sections[0].case_spans = vec![span(0, 2.0)];
    close(weight(&more, 20.0), weight(&plain, 60.0));
    let mut less = plain.clone();
    less.sections[0].case_spans = vec![span(0, 0.0), span(1, 0.5)];
    close(weight(&less, 20.0), weight(&plain, 20.0));
}

/// A load case's own wind on a span beside the post is on the post too, over
/// its structure's local wind, with ice and without: 300 Pa on 0.3 m² is
/// 90 N; the local 1.2 and the case's 1.5 make 162 N, and on the 0.4264 m² of
/// the iced post 230.256 N. Its lesser wind takes none off. On a string that
/// holds no section's wire the same (2026-12-27).
#[test]
fn a_load_cases_own_wind_is_on_the_post() {
    let across = |l: &Line, t: f64| own(l, &case(t, 300.0))[1].abs();
    let span = |span: usize, wind: f64| CaseSpan {
        span,
        ice: 1.0,
        wind,
        weight: 0.0,
    };
    let mut l = with_diameter();
    close(across(&l, 0.0), 90.0);
    l.sections[0].wind_factors = vec![SpanWind {
        span: 1,
        factor: 1.2,
    }];
    close(across(&l, 0.0), 108.0);
    l.sections[0].case_spans = vec![span(0, 1.5), span(1, 0.8)];
    close(across(&l, 0.0), 162.0);
    close(across(&l, 20.0), 300.0 * 1.8 * 0.4264);
    // At an angle to the line's route: the same.
    let mut routed = on_a_route(&with_diameter());
    routed.sections[0].case_spans = vec![span(0, 1.5)];
    let mut at_an_angle = case(0.0, 300.0);
    at_an_angle.wind_direction = Some(WindDirection::Angle(45.0));
    let f = own(&routed, &at_an_angle);
    close(f[0].hypot(f[1]), 135.0);
    assert!(f[0].abs() > 1.0 && f[1].abs() > 1.0, "{f:?}");
    let mut less = l.clone();
    less.sections[0].case_spans = vec![span(0, 0.0), span(1, 0.5)];
    close(across(&less, 0.0), 108.0);
    let mut string = l;
    string.structures[1].strings[0].post = false;
    close(across(&string, 0.0), 162.0);
    let mut less_on_it = less;
    less_on_it.structures[1].strings[0].post = false;
    close(across(&less_on_it, 0.0), 108.0);
}

/// Without the diameter, and in cases without ice with it: as before, to the
/// bit; and a post without it is said, with what to give.
#[test]
fn without_a_diameter_as_before_and_said() {
    let (bare, given) = (line(), with_diameter());
    for wind in [0.0, 300.0] {
        for t in [0.0, 20.0] {
            let f = own(&bare, &case(t, wind));
            assert_eq!(f[2].to_bits(), (-450.0f64).to_bits());
            assert_eq!(f[1].abs().to_bits(), (wind * 0.3).to_bits());
        }
        let still = case(0.0, wind);
        assert_eq!(own(&bare, &still), own(&given, &still));
    }
    let library = ohl_cables::Library::default();
    for (l, t, left_out) in [
        (&bare, 20.0, true),
        (&bare, 0.0, false),
        (&given, 20.0, false),
    ] {
        let p = post_loads(l, &library, &case(t, 0.0), &[]);
        assert_eq!(p[0].ice_left_out, left_out);
    }
    let notes = not_counted_notes(&bare, |_| true);
    assert_eq!(notes.len(), 1);
    for part in ["NOT ON THE SAFE SIDE", "ice diameter", "P1 on T2"] {
        assert!(notes[0].contains(part), "{}", notes[0]);
    }
    assert!(not_counted_notes(&bare, |s| s != "T2").is_empty());
    assert!(not_counted_notes(&given, |_| true).is_empty());
}

/// The value in a line's file: version 32 for a line that holds it, read
/// back to the bit; the same line without it as before. Refused: 0, a value
/// in millimetres, on a string, on a hinged post (whose ice is said apart).
#[test]
fn the_diameter_in_a_line_file() {
    let given = with_diameter();
    let text = given.to_json();
    assert!(text.contains("\"version\": 32,") && text.contains("\"ice_diameter\": 0.22"));
    assert_eq!(Line::from_json(&text).unwrap(), given);
    let text = line().to_json();
    assert!(text.contains("\"version\": 17,") && !text.contains("ice_diameter"));

    for bad in [0.0, -0.1, 220.0, f64::NAN] {
        let mut l = given.clone();
        l.structures[1].strings[0].ice_diameter = Some(bad);
        assert!(l.validate().is_err(), "{bad}");
    }
    let mut string = given.clone();
    string.structures[1].strings[0].post = false;
    assert!(string.validate().is_err());

    let mut hinged = line();
    let t2 = &mut hinged.structures[1];
    t2.strings[0].hinged = true;
    t2.points
        .push(crate::StructurePoint::at("A2", [300.0, 1.0, 28.4]));
    t2.strings.push(InsulatorString {
        label: "B1".into(),
        top: "A2".into(),
        wire: "W1".into(),
        ..Default::default()
    });
    hinged.validate().unwrap();
    let notes = not_counted_notes(&hinged, |_| true);
    assert!(notes.len() == 1 && notes[0].contains("hinged"), "{notes:?}");
    hinged.structures[1].strings[0].ice_diameter = Some(0.22);
    let e = hinged.validate().unwrap_err().to_string();
    assert!(e.contains("fixed post"), "{e}");
}

/// From the library: a string naming a post assembly takes its ice diameter
/// where it gives none; its own is kept; a hinged one takes none.
#[test]
fn the_diameter_comes_from_the_library() {
    use ohl_structures::{InsulatorAssembly, LibraryItem};
    let mut library = ohl_structures::InsulatorLibrary::default();
    let path = std::path::Path::new("P.ohli");
    let post = InsulatorAssembly::parse(
        path,
        "id = \"P\"\nname = \"P\"\nkind = \"post\"\nlength = \"1.6 m\"\nice_diameter = \"250 mm\"",
    )
    .unwrap();
    library.insert(path, post).unwrap();
    let resolved = |own: Option<f64>, hinged: bool| {
        let mut l = line();
        let t2 = &mut l.structures[1];
        t2.strings[0].insulator = Some("P".into());
        t2.strings[0].ice_diameter = own;
        if hinged {
            t2.strings[0].hinged = true;
            t2.points
                .push(crate::StructurePoint::at("A2", [300.0, 1.0, 28.4]));
            t2.strings.push(InsulatorString {
                label: "B1".into(),
                top: "A2".into(),
                wire: "W1".into(),
                ..Default::default()
            });
        }
        l.resolve(&ohl_structures::StructureLibrary::default(), &library)
            .unwrap()
            .structures[1]
            .string("P1")
            .unwrap()
            .ice_diameter
    };
    close(resolved(None, false).unwrap(), 0.25);
    assert_eq!(resolved(Some(0.22), false), Some(0.22));
    assert_eq!(resolved(None, true), None);
}
