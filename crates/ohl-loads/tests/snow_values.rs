// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The snow on the structures where nobody gave its values (roadmap O4
//! stage 2): SIA 261's snow on the ground from the reference altitude and
//! its default coefficients μ, C_e and C_T, **the same numbers as the core
//! gave before the move** ([`FIXTURE`]).

use ohl_line::local::LocalConditions;
use ohl_loads::{LoadCase, StructureOptions, snow_load, snow_values};

/// What the core gave, one line per value (numbers as their bits), recorded
/// by the ignored test `record_the_cores_snow` of the commit whose core
/// still held SIA 261 (a22fad258); never recorded again from the plugin.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snow-core.txt");

/// Whether the bundled plugin is built (else skip, or fail when the plugin
/// tests are required).
fn built() -> bool {
    let wasm = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/codes/sia263/target/wasm32-wasip2/release/sia263.wasm"
    );
    if std::path::Path::new(wasm).is_file() {
        return true;
    }
    assert!(
        std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "{wasm} not built"
    );
    eprintln!("skipping: {wasm} not built");
    false
}

fn on_the_ground(l: &LocalConditions) -> Option<f64> {
    l.snow(snow_values().ok())
}

fn factor(o: &StructureOptions) -> f64 {
    o.snow_factor(snow_values().ok()).unwrap()
}

/// The snow on a structure with `local` in `case`: s_k, the factor, q.
fn on_a_structure(case: &LoadCase, local: &LocalConditions) -> Option<[f64; 3]> {
    let mut s = ohl_line::Structure::new("T".to_owned(), [0.0; 3]);
    s.local = *local;
    case.structure_snow_at(Some(&s))
        .unwrap()
        .map(|o| [o.ground, o.factor, o.load()])
}

/// The numbers as their bits.
fn bits(xs: &[f64]) -> String {
    let all: Vec<String> = xs.iter().map(|x| format!("{:016x}", x.to_bits())).collect();
    all.join(" ")
}

/// Every value recorded and compared, one line each, in a fixed order.
fn values() -> Vec<String> {
    let mut out = Vec::new();
    // The altitudes: every 10 m, and odd numbers round where the least
    // value ends (some 391 m).
    let mut altitudes: Vec<f64> = (-50..=450).map(|k| f64::from(k) * 10.0).collect();
    altitudes.extend((0..200).map(|k| 385.0 + f64::from(k) * 0.0637));
    altitudes.extend([-0.0, 1e-9, 349.99999, 350.00001, 1234.5678, 1e5]);
    for h in altitudes {
        let at = |given| LocalConditions {
            snow_altitude: Some(h),
            snow_ground: given,
            ..Default::default()
        };
        out.push(format!(
            "ground|{h:?}|{}|{}",
            bits(&[on_the_ground(&at(None)).unwrap()]),
            bits(&[on_the_ground(&at(Some(1234.5))).unwrap()])
        ));
    }
    out.push(format!(
        "ground|none|{:?}",
        on_the_ground(&LocalConditions::default())
    ));
    let local = [
        LocalConditions::default(),
        LocalConditions {
            snow_altitude: Some(873.0),
            ..Default::default()
        },
        LocalConditions {
            snow_altitude: Some(873.0),
            snow_ground: Some(3100.0),
            ..Default::default()
        },
    ];
    for shape in [None, Some(0.0), Some(0.55), Some(1.1)] {
        for exposure in [None, Some(0.83), Some(1.2)] {
            for thermal in [None, Some(0.91), Some(1.0)] {
                let mut case = LoadCase::from_weather("w");
                case.on_structure = StructureOptions {
                    snow: true,
                    snow_shape: shape,
                    snow_exposure: exposure,
                    snow_thermal: thermal,
                    ..Default::default()
                };
                let at = format!("{shape:?}|{exposure:?}|{thermal:?}");
                out.push(format!(
                    "factor|{at}|{}",
                    bits(&[factor(&case.on_structure)])
                ));
                for (k, l) in local.iter().enumerate() {
                    out.push(format!(
                        "snow|{at}|{k}|{}",
                        on_a_structure(&case, l).map_or("none".to_owned(), |x| bits(&x))
                    ));
                }
                case.on_structure.snow = false;
                assert_eq!(on_a_structure(&case, &local[1]), None);
            }
        }
    }
    out.push(format!(
        "load|{}",
        bits(&[snow_load(1234.5, 0.77, 1.1, 0.93)])
    ));
    out
}

/// Above 2000 m SIA 261 gives no snow on the ground (5.1.4): the formula's
/// value is used and said not on the safe side, whether the reference
/// altitude or the ground the structure stands on is higher; not with s_k
/// given, nor at 2000 m itself.
#[test]
fn above_the_standards_altitude_it_is_said() {
    if !built() {
        return;
    }
    let mut case = LoadCase::from_weather("w");
    case.on_structure.snow = true;
    let said = |case: &LoadCase, h0: f64, z: f64, given| {
        let mut s = ohl_line::Structure::new("T".to_owned(), [0.0, 0.0, z]);
        s.local.snow_altitude = Some(h0);
        s.local.snow_ground = given;
        assert!(case.structure_snow_at(Some(&s)).unwrap().is_some() == case.on_structure.snow);
        case.structure_snow_beyond(Some(&s))
    };
    assert_eq!(said(&case, 2000.0, 2000.0, None), None);
    for (h0, z) in [(2000.5, 0.0), (1900.0, 2100.0)] {
        let s = said(&case, h0, z, None).unwrap();
        for part in [
            "NOT ON THE SAFE SIDE",
            "above 2000 m SIA 261:2014",
            "5.1.4",
            "s_k",
        ] {
            assert!(s.contains(part), "{part}: {s}");
        }
    }
    assert_eq!(said(&case, 2500.0, 2500.0, Some(9000.0)), None);
    case.on_structure.snow = false;
    assert_eq!(said(&case, 2500.0, 2500.0, None), None);
}

/// Every value as recorded.
#[test]
fn the_snow_gives_the_cores_numbers() {
    if !built() {
        return;
    }
    let recorded = std::fs::read_to_string(FIXTURE).unwrap();
    let recorded: Vec<&str> = recorded.lines().collect();
    let now = values();
    let wrong: Vec<String> = recorded
        .iter()
        .zip(&now)
        .filter(|(r, n)| **r != n.as_str())
        .map(|(r, n)| format!("recorded {r}\n     now {n}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(recorded.len(), now.len());
}
