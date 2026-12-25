// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wires and strings shipped to start from (`libraries/cables`,
//! `libraries/insulators`): each reads, its values are plausible, and what
//! is assumed in them is said where it is chosen.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ohl_cables::{Cable, Library};
use ohl_clearance::solve_notes;
use ohl_core::budget::Budget;
use ohl_core::units::{Length, Stress, Temperature};
use ohl_line::Line;
use ohl_structures::{AssemblyKind, InsulatorLibrary};
use ohl_weather::WeatherCase;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn wires() -> Library {
    Library::load_dir(&root().join("libraries/cables")).unwrap()
}

/// `a[0] + a[1] x + …`.
fn at(a: &[f64], x: f64) -> f64 {
    a.iter().rev().fold(0.0, |s, c| s * x + c)
}

/// The strain at which the rising curve `a` reaches `y`.
fn inverse(a: &[f64], y: f64, to: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, to);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if at(a, mid) < y { lo = mid } else { hi = mid }
    }
    lo
}

/// Every wire reads (none left out: no id twice), says its source, and the
/// example stays the first: a new jumper takes the library's first wire.
#[test]
fn every_wire_reads_and_says_its_source() {
    let library = wires();
    assert!(library.skipped().is_empty(), "{:?}", library.skipped());
    assert_eq!(library.iter().next().unwrap().id, "acsr-drake-26-7");
    let us: Vec<&Cable> = library.iter().filter(|c| c.id.starts_with("us-")).collect();
    assert_eq!(us.len(), 83);
    for c in &us {
        let source = c.source.as_deref().unwrap();
        assert!(source.contains("Bureau of Reclamation"), "{}", c.id);
        if c.id.starts_with("us-acsr-") {
            // What is assumed stands in the name, which the drop-downs show.
            assert!(c.name.contains("creep partly assumed"), "{}", c.name);
            assert!(source.contains("ASSUMED"), "{source}");
        } else {
            assert!(c.name.contains("no creep data"), "{}", c.name);
            assert!(source.contains("NOT ON THE SAFE SIDE"), "{source}");
        }
        assert_eq!(solve_notes::creeps(c), c.id.starts_with("us-acsr-"));
    }
}

/// The curves rise to twice the strain they are known to, the creep curve
/// is never above the initial one, the permanent stretch never falls before
/// the strength is reached, and the creep at 18 % of the strength is not
/// less than the source's.
#[test]
fn the_curves_rise_and_creep_no_less_than_the_source() {
    for c in wires().iter().filter(|c| c.id.starts_with("us-")) {
        let s = c.outer.stress_strain.as_ref().unwrap();
        let end = s.max_strain.unwrap();
        let strength = c.rated_tensile_strength.si() / c.outer.area.si() / 1e6;
        let (mut before, mut set) = ((0.0, 0.0), 0.0);
        for k in 1..=2000 {
            let e = 2.0 * end * f64::from(k) / 2000.0;
            let initial = at(&s.initial, e);
            assert!(initial > before.0, "{} at {e}", c.id);
            if initial < strength {
                let now = e - initial / s.final_modulus;
                assert!(now > set - 1e-4, "{} at {e}: {now} after {set}", c.id);
                set = now;
            }
            before.0 = initial;
            if let Some(creep) = &s.creep {
                let creep = at(creep, e);
                assert!(creep > before.1 && creep <= initial, "{} at {e}", c.id);
                before.1 = creep;
            }
        }
        if let Some(creep) = &s.creep {
            let source = c.source.as_deref().unwrap();
            let given: f64 = (source.split("ten-year creep ").nth(1).unwrap())
                .split(' ')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let y = 0.18 * strength;
            let has = inverse(creep, y, end) - inverse(&s.initial, y, end);
            assert!(
                has > 0.998 * given && has < 1.35 * given,
                "{}: {has} % for {given} %",
                c.id
            );
        }
    }
}

/// One level span of 300 m of wire `cable`, fixed at both ends, strung to
/// `tension` N at 15 °C, solved by `calculation`; with the cases.
fn span(cable: &str, tension: f64, calculation: &str) -> (Line, [WeatherCase; 3]) {
    let mut line = Line::from_json(&format!(
        r#"{{"format": "ohl-line", "version": 6, "name": "invented", "crs": "local",
 "creep_stretch": {{"creep_case": "everyday", "load_cases": ["heavy"]}},
 "structures": [
  {{"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
   "wires": [{{"label": "W1", "position": [0, 0, 60], "set": 1}}]}},
  {{"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
   "wires": [{{"label": "W1", "position": [300, 0, 60], "set": 1}}]}}
 ],
 "sections": [{{"id": "S", "cable": "{cable}", "bundle": 1, "calculation": "{calculation}",
  "points": [{{"structure": "T1", "set": 1}}, {{"structure": "T2", "set": 1}}],
  "stringing": {{"kind": "tension", "horizontal_tension": {tension}, "temperature": 15.0}}}}]
}}"#
    ))
    .unwrap();
    let mut heavy = WeatherCase::still("heavy", Temperature::from_celsius(-5.0));
    heavy.ice_thickness = Length::from_si(0.025);
    heavy.wind_pressure = Stress::from_si(400.0);
    let cases = [
        WeatherCase::still("everyday", Temperature::from_celsius(15.0)),
        WeatherCase::still("hot", Temperature::from_celsius(75.0)),
        heavy,
    ];
    line.set_weather_cases(&cases);
    (line, cases)
}

/// The wire with its curves hangs no higher than the same wire taken as
/// linear with the source's ten-year creep in full at every tension, after
/// ten years and after a heavy load, at 15 °C and at 75 °C.
#[test]
fn the_curves_hang_no_higher_than_the_full_creep() {
    let library = wires();
    for id in ["us-acsr-drake", "us-acsr-lapwing", "us-acsr-pelican"] {
        let curves = library.get(id).unwrap();
        let source = curves.source.as_deref().unwrap();
        let creep: f64 = (source.split("ten-year creep ").nth(1).unwrap())
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let mut simple = curves.clone();
        simple.outer.stress_strain = None;
        simple.model = ohl_cables::CableModel::LinearCreepTemperature;
        simple.creep_temperature_shift = Some(creep / 100.0 / curves.outer.thermal_expansion);
        for share in [0.10, 0.18, 0.25] {
            let tension = share * curves.rated_tensile_strength.si();
            for calculation in ["creep-fe", "load-fe"] {
                let (line, cases) = span(id, tension, calculation);
                for case in &cases[..2] {
                    let sag = |cable: &Cable| {
                        let shape = ohl_line::solve::solve_section(
                            &line,
                            &line.sections[0],
                            cable,
                            case,
                            &Budget::new().time_limit(Duration::from_secs(60)),
                        )
                        .unwrap();
                        shape.spans[0].sag
                    };
                    let (a, b) = (sag(curves), sag(&simple));
                    assert!(
                        a > b - 0.01,
                        "{id} at {share} of its strength, {calculation}, {}: {a:.3} m with its \
                         curves, {b:.3} m with the full creep",
                        case.name
                    );
                }
            }
        }
    }
}

/// A wire strained beyond where its curves are known is said: by its
/// section, and as NOT ON THE SAFE SIDE with every result made of it.
#[test]
fn a_wire_beyond_its_known_curves_is_said() {
    let library = wires();
    for id in ["us-acsr-pelican", "us-steel-3-8-in-high-strength"] {
        let tension = 0.25 * library.get(id).unwrap().rated_tensile_strength.si();
        let (line, [everyday, _, heavy]) = span(id, tension, "initial-fe");
        let shape = |case: &WeatherCase| {
            ohl_line::solve::solve_line(&line, &library, case)
                .remove(0)
                .unwrap()
        };
        assert!(shape(&everyday).flags.is_empty());
        let heavy = shape(&heavy);
        assert!(
            heavy.flags.iter().any(|f| f.contains("stress-strain")),
            "{:?}",
            heavy.flags
        );
        let said = solve_notes::of_shapes([&heavy]);
        assert!(
            said.iter()
                .any(|n| n.contains("NOT ON THE SAFE SIDE") && n.contains("stress-strain curves")),
            "{said:?}"
        );
    }
}

/// Every string reads, with a weight, a wind area and a source; its name
/// says what it is, its file is named as its id, and the weight of a metre
/// is that of a string of bells.
#[test]
fn every_string_reads_and_says_what_it_is() {
    let dir = root().join("libraries/insulators");
    let library = InsulatorLibrary::load_dir(&dir).unwrap();
    let us: Vec<_> = library.iter().filter(|a| a.id.starts_with("us-")).collect();
    assert_eq!(us.len(), 30);
    for a in us {
        let id = &a.id;
        assert!(dir.join(format!("{id}.ohli")).is_file(), "{id}");
        assert!(a.source.is_some(), "{id}");
        assert_eq!(id.ends_with("-made"), a.name.contains("made from parts"));
        if id.starts_with("us-deadend-") {
            assert!(a.name.contains("weight of a suspension string"), "{id}");
        }
        let strings = if a.kind == AssemblyKind::VString {
            2.0
        } else {
            1.0
        };
        let length = a.length.si();
        let (weight, area) = (a.weight.si() / strings, a.wind_area.si() / strings);
        assert!((0.5..5.0).contains(&length), "{id}: {length} m");
        assert!((250.0..480.0).contains(&(weight / length)), "{id}");
        assert!((0.25..0.27).contains(&(area / length)), "{id}");
        assert_eq!(
            a.kind == AssemblyKind::Strain,
            id.starts_with("us-deadend-") || id.starts_with("us-tension-"),
            "{id}"
        );
        // A V: 100° between its strings.
        if let Some(half) = a.half_width {
            let angle = 2.0 * (half.si() / length).asin().to_degrees();
            assert!((angle - 100.0).abs() < 0.2, "{id}: {angle}°");
        }
    }
}
