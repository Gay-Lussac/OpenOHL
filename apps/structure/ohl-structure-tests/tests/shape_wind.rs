// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A wind on the body whose pressure includes the body's shape
//! (`includes_shape`, `lee`, `above`; structure load case file version 5,
//! 2026-12-22), against values worked out by hand: a lattice face takes
//! pressure × area exactly, whatever wind factors the section library
//! gives; a pole its pressure × its width, its own drag taken out. Every
//! value is invented.

use std::path::Path;

use ohl_sections::SectionLibrary;
use ohl_structure_link::{RunInput, SectionAreas, StructureRun, analyse_structure, cases_to_run};
use ohl_structure_loads::{
    BodyWindLoad, LineValues, LoadCaseRecipe, LoadTable, OwnLoads, PressureAbove, WindFrom,
    evaluate_with_areas,
};
use ohl_structures::{LibraryItem, StructureType};

/// Two walls of tubes of 0.1 m, 4 m high, 3 m wide with one diagonal of
/// 5 m, 2 m apart (y = 0 and 2), joined by four tubes along y. Seen from
/// behind a wall shows 0.1 · (2 · 4 + 2 · 3 + 5) = 1.9 m².
fn walls() -> String {
    let mut s = String::from(
        "format = \"ohl-structure\"\nversion = 3\nid = \"walls\"\nname = \"walls\"\n\
         kind = \"other\"\n",
    );
    for (w, y) in [("a", 0), ("b", 2)] {
        for (n, x, z) in [(1, 0, 0), (2, 3, 0), (3, 3, 4), (4, 0, 4)] {
            s.push_str(&format!(
                "[[node]]\nid = \"{w}{n}\"\npoint = [\"{x} m\", \"{y} m\", \"{z} m\"]\n{}",
                if z == 0 { "support = \"fixed\"\n" } else { "" }
            ));
        }
        for (i, j) in [(1, 2), (2, 3), (3, 4), (4, 1), (1, 3)] {
            s.push_str(&format!(
                "[[member]]\nid = \"{w}{i}{j}\"\nnodes = [\"{w}{i}\", \"{w}{j}\"]\n\
                 section = \"T\"\nkind = \"frame\"\n"
            ));
        }
    }
    for n in 1..=4 {
        s.push_str(&format!(
            "[[member]]\nid = \"y{n}\"\nnodes = [\"a{n}\", \"b{n}\"]\nsection = \"T\"\n\
             kind = \"frame\"\n"
        ));
    }
    s
}

const TUBE: &str = "[[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\n\
    density = \"7850 kg/m3\"\nyield = \"355 MPa\"\n\
    [[section]]\nid = \"T\"\nshape = \"circular_hollow\"\nmaterial = \"steel\"\n\
    d = \"100 mm\"\nt = \"5 mm\"\n";
/// The library's own wind factors: none of them may reach such a wind.
const FACTORS: &str = "[wind]\nsource = \"invented\"\ndrag = { circular_hollow = 1.7 }\n\
    shielding = { solidity = [0.0, 1.0], factor = [0.4, 0.4] }\n";

fn wind(from: WindFrom, pressure: f64) -> BodyWindLoad {
    BodyWindLoad {
        pressure: Some(pressure),
        includes_shape: true,
        ..BodyWindLoad::new(from)
    }
}

fn case(w: BodyWindLoad) -> LoadCaseRecipe {
    let mut c = LoadCaseRecipe::new("wind");
    c.structure = Some(OwnLoads {
        self_weight: Some(0.0),
        wind: vec![w],
        ..OwnLoads::default()
    });
    c.check().unwrap();
    c
}

fn table(text: &str, lib: &str, c: &LoadCaseRecipe) -> LoadTable {
    let lib = SectionLibrary::parse(lib).unwrap();
    let t = StructureType::parse(Path::new("s.ohls"), text).unwrap();
    let areas = SectionAreas::new(&t, text, None, &lib);
    evaluate_with_areas(std::slice::from_ref(c), &t, &LineValues::default(), &areas)
}

fn sum(t: &LoadTable) -> [f64; 3] {
    let missing: Vec<_> = t.missing().collect();
    assert!(missing.is_empty(), "{missing:?}");
    t.rows.iter().fold([0.0; 3], |a, r| {
        [a[0] + r.force[0], a[1] + r.force[1], a[2] + r.force[2]]
    })
}

fn close(a: [f64; 3], b: [f64; 3]) {
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() < 1e-6, "{a:?} {b:?}");
    }
}

/// From behind (blowing ahead) 1000 Pa on both walls: 2 · 1.9 m² · 1000 =
/// 3800 N, along the wind only; × 1.4 with the case's factor; the tubes
/// along the wind take none. With 0.7 on the wall in the lee: 1.7 · 1900 =
/// 3230 N, the front wall's 1900 N as before. The library's drag and
/// shielding change nothing.
#[test]
fn a_lattice_wall_takes_pressure_times_area() {
    let text = walls();
    let with = format!("{TUBE}{FACTORS}");
    for lib in [TUBE, &with] {
        let w = wind(WindFrom::Back, 1000.0);
        close(
            sum(&table(&text, lib, &case(w.clone()))),
            [0.0, 3800.0, 0.0],
        );
        let factored = BodyWindLoad {
            factor: 1.4,
            ..w.clone()
        };
        close(sum(&table(&text, lib, &case(factored))), [0.0, 5320.0, 0.0]);
        let t = table(&text, lib, &case(BodyWindLoad { lee: 0.7, ..w }));
        close(sum(&t), [0.0, 3230.0, 0.0]);
        let front: f64 = t
            .rows
            .iter()
            .filter(|r| r.label.starts_with('a'))
            .map(|r| r.force[1])
            .sum();
        assert!((front - 1900.0).abs() < 1e-6, "{front}");
        assert!(
            t.rows[0].note.contains("5 member(s) in the lee"),
            "{}",
            t.rows[0].note
        );
    }
}

/// From the left across the walls' own plane: the posts show 0.1 · 4 each
/// (4 of them), the tubes along y 0.1 · 2 (4), a diagonal its rise 0.1 · 4
/// (2), the beams along the wind nothing: 1.6 + 0.8 + 0.8 = 3.2 m².
#[test]
fn an_inclined_member_takes_the_area_it_shows() {
    let t = table(&walls(), TUBE, &case(wind(WindFrom::Left, 500.0)));
    close(sum(&t), [1600.0, 0.0, 0.0]);
}

/// 600 Pa above 3 m, 500 Pa below: the two beams on the ground take 500 Pa
/// (2 · 0.3 m² = 300 N), every member reaching above 3 m 600 Pa on its
/// whole length (2 · 1.6 m² = 1920 N).
#[test]
fn above_a_height_the_larger_pressure() {
    let w = BodyWindLoad {
        above: Some(PressureAbove {
            height: 3.0,
            pressure: 600.0,
        }),
        ..wind(WindFrom::Back, 500.0)
    };
    close(sum(&table(&walls(), TUBE, &case(w))), [0.0, 2220.0, 0.0]);
    // On an extension of 2 m the same body stands higher: 5 m over the
    // ground is 3 m on the body.
    let text = walls() + "[[extension]]\nname = \"+2\"\ndz = \"2 m\"\n";
    let w = BodyWindLoad {
        above: Some(PressureAbove {
            height: 5.0,
            pressure: 600.0,
        }),
        ..wind(WindFrom::Back, 500.0)
    };
    close(sum(&table(&text, TUBE, &case(w))), [0.0, 2220.0, 0.0]);
}

/// A case without the new keys: the member wind as it was, the library's
/// factors on it.
#[test]
fn a_wind_without_the_key_keeps_its_factors() {
    let w = BodyWindLoad {
        includes_shape: false,
        ..wind(WindFrom::Back, 1000.0)
    };
    let t = table(&walls(), &format!("{TUBE}{FACTORS}"), &case(w));
    // 1.7 on the front wall, 0.4 · 1.7 on the one behind.
    close(sum(&t), [0.0, 1.7 * 1900.0 * 1.4, 0.0]);
}

/// A 10 m column on an extension's piece of 2 m, both of tube T: the piece
/// takes its 0.1 · 2 m² too.
#[test]
fn the_piece_of_an_extension_takes_it_too() {
    let text = r#"
format = "ohl-structure"
version = 3
id = "col"
name = "column"
kind = "other"

[[node]]
id = "N0"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N1"
point = ["0 m", "0 m", "10 m"]

[[member]]
id = "m1"
nodes = ["N0", "N1"]
section = "T"
kind = "frame"

[[extension]]
name = "+2"
dz = "2 m"

[[extension.node]]
id = "E0"
point = ["0 m", "0 m", "-2 m"]
support = "fixed"

[[extension.member]]
id = "e1"
nodes = ["E0", "N0"]
section = "T"
kind = "frame"
"#;
    let c = case(wind(WindFrom::Left, 1000.0));
    let r = run(text, &format!("{TUBE}{FACTORS}"), &c, Some("+2"));
    let r = r.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
    assert!((r.load_sum[0] - 1200.0).abs() < 1e-6, "{:?}", r.load_sum);
}

fn run(text: &str, lib: &str, c: &LoadCaseRecipe, extension: Option<&str>) -> StructureRun {
    let lib = SectionLibrary::parse(lib).unwrap();
    let t = StructureType::parse(Path::new("s.ohls"), text).unwrap();
    let recipes = [c.clone()];
    let areas = SectionAreas::new(&t, text, None, &lib);
    let table = evaluate_with_areas(&recipes, &t, &LineValues::default(), &areas);
    let cases = cases_to_run(&table, &recipes, None);
    analyse_structure(
        &RunInput {
            structure: &t,
            text,
            dir: None,
            sections: &lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension,
            bolts: None,
            feet: None,
            legs: None,
        },
        &ohl_structures_fe::default_budget(),
    )
    .unwrap()
}

/// A round pole of 0.4 m, 20 m high: 1000 Pa including the shape is 1000 ·
/// 0.4 · 20² / 2 = 80 kN·m at the ground whatever its own drag; the wind of
/// before is multiplied by it. A polygon of 12 sides 1 / cos 15° more, the
/// width across its corners.
#[test]
fn a_pole_divides_by_its_own_drag() {
    let pole = |drag: f64, sides: &str| {
        format!(
            "format = \"ohl-structure\"\nversion = 3\nid = \"p\"\nname = \"p\"\nkind = \"pole\"\n\
             [pole]\nmaterial = \"steel\"\nwall = \"10 mm\"\nyield = \"355 MPa\"\ndrag = {drag}\n{sides}\
             [[pole.outline]]\nz = \"0 m\"\ndiameter = \"400 mm\"\n\
             [[pole.outline]]\nz = \"20 m\"\ndiameter = \"400 mm\"\n"
        )
    };
    let moment = |text: &str, w: BodyWindLoad| {
        let r = run(text, TUBE, &case(w), None);
        r.cases[0]
            .pole
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .wind_moment
    };
    for drag in [0.7, 1.0, 1.3] {
        let text = pole(drag, "");
        let m = moment(&text, wind(WindFrom::Left, 1000.0));
        assert!((m - 80_000.0).abs() < 80.0, "drag {drag}: {m}");
        let plain = BodyWindLoad {
            includes_shape: false,
            ..wind(WindFrom::Left, 1000.0)
        };
        let m = moment(&text, plain);
        assert!((m - 80_000.0 * drag).abs() < 80.0, "drag {drag}: {m}");
    }
    let m = moment(
        &pole(0.9, "shape = \"polygon\"\nsides = 12\n"),
        wind(WindFrom::Left, 1000.0),
    );
    let expected = 80_000.0 / 15.0f64.to_radians().cos();
    assert!((m - expected).abs() < 90.0, "{m} {expected}");
}
