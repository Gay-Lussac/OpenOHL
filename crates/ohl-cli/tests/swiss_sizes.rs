// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The conductor sizes common in Switzerland (`libraries/cables/swiss-sizes.ohlw`):
//! every value worked out again from the number and diameter of the wires in
//! the name, and a job solved with two of them.

mod common;
use common::{ohl, ok, root};
use ohl_cables::{Cable, CableKind, Library};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The wires in a name: "357-AL1/46-ST1A, no creep data (54 x 2.90 + 7 x 2.90 mm)" gives
/// [(54, 2.90), (7, 2.90)].
fn wires(name: &str) -> Vec<(u32, f64)> {
    let inside = name
        .split_once('(')
        .unwrap()
        .1
        .split_once(" mm)")
        .unwrap()
        .0;
    inside
        .split(" + ")
        .map(|p| p.split_once(" x ").unwrap())
        .map(|(n, d)| (n.parse().unwrap(), d.parse().unwrap()))
        .collect()
}

/// Millimetres across `n` wires laid in layers of six more each round a
/// core of diameter `core` (0: round one wire of their own).
fn across(n: u32, d: f64, core: f64) -> f64 {
    let (mut left, mut layer, mut dia) = if core > 0.0 {
        // The first layer round the core, for all of them to add up to `n`.
        let layers = match n {
            30 => 2,
            54 => 3,
            96 => 4,
            _ => panic!("{n} wires round a core"),
        };
        (n, (n - 3 * layers * (layers - 1)) / layers, core)
    } else {
        (n - 1, 6, d)
    };
    while left > 0 {
        left -= layer;
        layer += 6;
        dia += 2.0 * d;
    }
    dia
}

#[test]
fn every_value_follows_from_the_wires() {
    let library = Library::load_dir(&root().join("libraries/cables")).unwrap();
    assert!(library.skipped().is_empty());
    let sizes: Vec<&Cable> = library
        .iter()
        .filter(|c| c.id.starts_with("swiss-"))
        .collect();
    assert_eq!(sizes.len(), 29);
    for c in sizes {
        let parts = wires(&c.name);
        let area = |(n, d): (u32, f64)| f64::from(n) * std::f64::consts::PI * d * d / 4.0;
        let alloy = c.name.contains("AL3");
        // The figures and their sources: the head of the file.
        let (resistivity, strength, modulus) = if alloy {
            (0.032530, 295.0, 57.0)
        } else {
            (0.028264, 155.0, 54.0)
        };
        let outer = area(parts[0]);
        let steel = parts.get(1).map_or(0.0, |&p| area(p));
        let core = parts.get(1).map_or(0.0, |&(n, d)| across(n, d, 0.0));
        let near = |what: &str, has: f64, expected: f64, below: f64, above: f64| {
            assert!(
                has >= expected - below && has <= expected + above,
                "{}: {what} {has}, worked out {expected}",
                c.id
            );
        };
        let mm = across(parts[0].0, parts[0].1, core);
        near("diameter", c.diameter.si() * 1e3, mm, 0.0051, 0.0051);
        near("area", c.outer.area.si() * 1e6, outer, 0.0051, 0.0051);
        // Mass and resistance rounded up, strength down: the safe side.
        let mass = (1.03 * outer * 2.703 + steel * 8.0) / 1000.0;
        near("mass", c.mass_per_length.si(), mass, 1e-9, 1.01e-4);
        let kn = (outer * strength + steel * 1100.0) / 1000.0;
        near(
            "strength",
            c.rated_tensile_strength.si() / 1e3,
            kn,
            0.0101,
            1e-9,
        );
        let dc = c
            .electrical
            .as_ref()
            .unwrap()
            .dc_resistance
            .as_ref()
            .unwrap();
        let ohm_per_km = 1.03 * resistivity * 1000.0 / outer;
        near(
            "resistance",
            dc.resistance.si() * 1e3,
            ohm_per_km,
            1e-9,
            1.01e-4,
        );

        near("modulus", c.outer.modulus.si() / 1e9, modulus, 1e-9, 1e-9);
        near(
            "expansion",
            c.outer.thermal_expansion * 1e6,
            23.0,
            1e-9,
            1e-9,
        );
        assert_eq!(c.outer.strands, Some(parts[0].0));
        assert_eq!(c.core.is_some(), parts.len() == 2);
        if let Some(k) = &c.core {
            near("steel area", k.area.si() * 1e6, steel, 0.0051, 0.0051);
            near("steel modulus", k.modulus.si() / 1e9, 185.0, 1e-9, 1e-9);
            near(
                "steel expansion",
                k.thermal_expansion * 1e6,
                11.5,
                1e-9,
                1e-9,
            );
            assert_eq!(k.strands, Some(parts[1].0));
        }
        assert_eq!(
            c.kind,
            match (alloy, c.core.is_some()) {
                (true, false) => CableKind::Aaac,
                (false, true) => CableKind::Acsr,
                _ => CableKind::Other,
            }
        );
        // The designation: the areas in mm².
        let expected = if steel > 0.0 {
            format!(
                "{outer:.0}-AL{}/{steel:.0}-ST1A,",
                if alloy { 3 } else { 1 }
            )
        } else {
            format!("{outer:.0}-AL3,")
        };
        assert!(c.name.starts_with(&expected), "{} {expected}", c.name);
        // Without creep, said where the wire is picked.
        assert!(!ohl_clearance::solve_notes::creeps(c));
        assert!(c.name.contains(", no creep data ("), "{}", c.name);
        assert!(c.source.as_ref().unwrap().contains("NOT ON THE SAFE SIDE"));
    }
}

#[test]
fn a_job_is_solved_with_two_of_them() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-swiss-sizes-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let cables = root().join("libraries/cables").display().to_string();
    for id in ["swiss-600-al3", "swiss-357-46-al1"] {
        let job = dir.join(format!("{id}.toml")).display().to_string();
        std::fs::write(
            &job,
            format!(
                "cable = \"{id}\"\nlibrary = '{cables}'\nspans = [{{ span = \"300 m\" }}]\n\
                 [reference]\nweather = \"everyday\"\n\
                 [[weather]]\nname = \"everyday\"\ntemperature = \"10 °C\"\n\
                 [[weather]]\nname = \"hot\"\ntemperature = \"80 °C\"\n\
                 [[criterion]]\nweather = \"everyday\"\nlimit = \"horizontal_ratio\"\nvalue = 0.18\n"
            ),
        )
        .unwrap();
        let text = ok(&ohl(&["sagtension", &job]));
        assert!(text.contains("hot"), "{text}");
    }
    std::fs::remove_dir_all(&dir).ok();
}
