// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A pole described in the structure file checked as its `.ohlp`; poles
//! by height and polygonal; the model of a structure standing on an
//! extension (its piece, its supports, a leg lowered).

use std::path::Path;

use ohl_sections::SectionLibrary;
use ohl_structures::{LibraryItem, StructureType};

use crate::pole::structure_pole;
use crate::{Loads, Model, Options, Pole, PoleLoad, check_pole, default_budget, solve};

fn example(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/synthetic-line/Structures")
        .join(name)
}

/// The example steel pole written in the structure file (`[pole]`, the
/// outline from the feet to 27 m) is the `.ohlp` pole: the same values,
/// the same check, to the last digit, with wind and P-Delta.
#[test]
fn inline_pole_checks_as_its_ohlp() {
    let ohlp = Pole::load(&example("steel-pole-30m.ohlp")).unwrap();
    let text = "id = \"type-05\"\nname = \"pole\"\nkind = \"pole\"\nversion = 3\n\
         [[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"26 m\"]\n\
         [pole]\nembedment = \"3 m\"\nmaterial = \"steel\"\nwall = \"8 mm\"\n\
         elasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\ndrag = 0.8\n\
         [[pole.outline]]\nz = \"0 m\"\ndiameter = \"700 mm\"\n\
         [[pole.outline]]\nz = \"27 m\"\ndiameter = \"300 mm\"\n\
         [[pole.capacity]]\nheight = \"0 m\"\nmoment = \"900 kN m\"\n\
         [[pole.capacity]]\nheight = \"13 m\"\nmoment = \"450 kN m\"\n\
         [[pole.capacity]]\nheight = \"27 m\"\nmoment = \"120 kN m\"\n";
    let t = StructureType::parse(Path::new("type-05.ohls"), text).unwrap();
    let inline = structure_pole(&t, Path::new("."), &SectionLibrary::default())
        .unwrap()
        .unwrap();
    let same = Pole {
        id: ohlp.id.clone(),
        name: ohlp.name.clone(),
        source: ohlp.source.clone(),
        ..inline.clone()
    };
    assert_eq!(same, ohlp);
    let loads = [PoleLoad {
        point: t.point_local("A1", None).unwrap(),
        force: [6e3, 2e3, -9e3],
        moment: [0.0; 3],
    }];
    for (wind, p_delta) in [([0.0, 0.0], false), ([-900.0, 0.0], true)] {
        let a = check_pole(&ohlp, &loads, wind, 0.9, p_delta, &default_budget()).unwrap();
        let b = check_pole(&inline, &loads, wind, 0.9, p_delta, &default_budget()).unwrap();
        assert_eq!(a.usage, b.usage);
        assert_eq!(a.moment, b.moment);
        assert_eq!(a.amplification, b.amplification);
    }
    // Named by id next to the structure, or by file name: the same pole.
    let named = StructureType::parse(
        Path::new("t.ohls"),
        "id = \"t\"\nname = \"t\"\nkind = \"pole\"\npole = \"steel-pole-30m\"\n",
    )
    .unwrap();
    let dir = example("");
    assert_eq!(
        structure_pole(&named, &dir, &SectionLibrary::default()).unwrap(),
        Ok(ohlp.clone())
    );
    let by_file = StructureType::parse(
        Path::new("t.ohls"),
        "id = \"t\"\nname = \"t\"\nkind = \"pole\"\npole = \"steel-pole-30m.ohlp\"\n",
    )
    .unwrap();
    assert_eq!(
        structure_pole(&by_file, &dir, &SectionLibrary::default()).unwrap(),
        Ok(ohlp)
    );
    // Not complete: said why.
    let outline_only = text.replace("material = \"steel\"\n", "");
    let t = StructureType::parse(Path::new("t.ohls"), &outline_only).unwrap();
    let e = structure_pole(&t, Path::new("."), &SectionLibrary::default())
        .unwrap()
        .unwrap_err();
    assert!(e.contains("no material"), "{e}");
}

/// `wall = "solid"` is the solid pole a `.ohlp` without a wall always was:
/// the same pole and the same check to the last digit, in a `.ohlp` file
/// and in `[pole]`; solid wins over a section's wall (its material still
/// gives the elasticity and density).
#[test]
fn a_solid_wall_checks_as_no_wall() {
    let ohlp = |wall: &str| {
        Pole::parse(&format!(
            "format = \"ohl-pole\"\nversion = 1\nid = \"w\"\nmaterial = \"wood\"\n\
             length = \"14 m\"\nembedment = \"2 m\"\ntop_diameter = \"190 mm\"\n\
             ground_diameter = \"290 mm\"\nfibre_stress = \"55 MPa\"\n\
             elasticity = \"11 GPa\"\ndensity = \"650 kg/m3\"\n{wall}"
        ))
    };
    let none = ohlp("").unwrap();
    let solid = ohlp("wall = \"solid\"\n").unwrap();
    assert_eq!(none.wall, None);
    assert_eq!(solid, none);
    let e = ohlp("wall = \"hollow\"\n").unwrap_err();
    assert!(e.contains("wall: \"hollow\""), "{e}");
    let structure = |extra: &str| {
        format!(
            "id = \"w\"\nname = \"w\"\nkind = \"pole\"\nversion = 3\n\
             [[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"11.5 m\"]\n\
             [pole]\nembedment = \"2 m\"\nmaterial = \"wood\"\nwall = \"solid\"\n\
             fibre_stress = \"55 MPa\"\nelasticity = \"11 GPa\"\ndensity = \"650 kg/m3\"\n{extra}\
             [[pole.outline]]\nz = \"0 m\"\ndiameter = \"290 mm\"\n\
             [[pole.outline]]\nz = \"12 m\"\ndiameter = \"190 mm\"\n"
        )
    };
    let t = StructureType::parse(Path::new("w.ohls"), &structure("")).unwrap();
    let inline = structure_pole(&t, Path::new("."), &SectionLibrary::default())
        .unwrap()
        .unwrap();
    assert_eq!(
        Pole {
            name: none.name.clone(),
            ..inline.clone()
        },
        none
    );
    let loads = [PoleLoad {
        point: t.point_local("A1", None).unwrap(),
        force: [3e3, 1e3, -5e3],
        moment: [0.0; 3],
    }];
    for (wind, p_delta) in [([0.0, 0.0], false), ([-700.0, 0.0], true)] {
        let a = check_pole(&none, &loads, wind, 0.9, p_delta, &default_budget()).unwrap();
        let b = check_pole(&solid, &loads, wind, 0.9, p_delta, &default_budget()).unwrap();
        let c = check_pole(&inline, &loads, wind, 0.9, p_delta, &default_budget()).unwrap();
        for r in [&b, &c] {
            assert_eq!(a.usage, r.usage);
            assert_eq!(a.moment, r.moment);
            assert_eq!(a.amplification, r.amplification);
        }
        // Without P-Delta the moments are first order: said not on the
        // safe side (2026-11-08); with it, not. The generic check (no
        // design code) says its shear and torsion are not checked.
        assert_eq!(
            a.governs.contains("P-Delta not computed"),
            !p_delta,
            "{}",
            a.governs
        );
        assert!(
            crate::check::not_safe(&a.governs)
                && a.governs
                    .contains("generic check: shear and torsion not checked"),
            "{}",
            a.governs
        );
    }
    // No elasticity: P-Delta asked for but not computed, said why.
    let stiffless = Pole {
        elasticity: None,
        ..none.clone()
    };
    let g = check_pole(
        &stiffless,
        &loads,
        [-700.0, 0.0],
        0.9,
        true,
        &default_budget(),
    )
    .unwrap()
    .governs;
    assert!(
        crate::check::not_safe(&g) && g.contains("no elasticity given"),
        "{g}"
    );
    // Solid with a section: solid, the section's material for the rest.
    let lib = SectionLibrary::parse(
        "[[material]]\nid = \"m\"\nelasticity = \"12 GPa\"\ndensity = \"700 kg/m3\"\n\
         [[section]]\nid = \"C\"\nshape = \"circular_hollow\"\nmaterial = \"m\"\n\
         d = \"290 mm\"\nt = \"20 mm\"\n",
    )
    .unwrap();
    let text = structure("section = \"C\"\n")
        .replace("elasticity = \"11 GPa\"\ndensity = \"650 kg/m3\"\n", "");
    let t = StructureType::parse(Path::new("w.ohls"), &text).unwrap();
    let p = structure_pole(&t, Path::new("."), &lib).unwrap().unwrap();
    assert_eq!((p.wall, p.elasticity, p.density), (None, Some(12e9), 700.0));
}

/// Three heights: the diameter by height; a polygonal pole's section
/// as the section library computes a polygonal hollow section; its wall
/// from a section of the library.
#[test]
fn poles_by_height_and_polygonal() {
    let lib = SectionLibrary::parse(
        "[[material]]\nid = \"steel\"\nelasticity = \"200 GPa\"\ndensity = \"7800 kg/m3\"\n\
         [[section]]\nid = \"P12\"\nshape = \"polygonal_hollow\"\nmaterial = \"steel\"\n\
         sides = 12\nd = \"500 mm\"\nt = \"6 mm\"\n\
         [[section]]\nid = \"P8\"\nshape = \"polygonal_hollow\"\nmaterial = \"steel\"\n\
         sides = 8\nd = \"500 mm\"\nt = \"6 mm\"\n",
    )
    .unwrap();
    let text = |section: &str| {
        format!(
            "id = \"p\"\nname = \"p\"\nkind = \"pole\"\n\
             [pole]\nshape = \"polygon\"\nsides = 12\nmaterial = \"steel\"\n\
             moment_capacity = \"500 kN m\"\nsection = \"{section}\"\n\
             [[pole.outline]]\nz = \"0 m\"\ndiameter = \"600 mm\"\n\
             [[pole.outline]]\nz = \"10 m\"\ndiameter = \"500 mm\"\n\
             [[pole.outline]]\nz = \"20 m\"\ndiameter = \"200 mm\"\n"
        )
    };
    let t = StructureType::parse(Path::new("p.ohls"), &text("P12")).unwrap();
    let p = structure_pole(&t, Path::new("."), &lib).unwrap().unwrap();
    assert_eq!(p.sides, Some(12));
    assert_eq!(
        (p.wall, p.elasticity, p.density),
        (Some(0.006), Some(200e9), 7800.0)
    );
    assert!((p.diameter_at(5.0) - 0.55).abs() < 1e-12);
    assert!((p.diameter_at(15.0) - 0.35).abs() < 1e-12);
    assert_eq!(p.diameter_at(25.0), 0.2);
    // The same section as the library's at 500 mm.
    let s = lib.section("P12").unwrap().properties();
    assert!(
        (p.area(0.5) - s.area).abs() < 1e-9 * s.area,
        "{} {}",
        p.area(0.5),
        s.area
    );
    assert!(
        (p.second_moment(0.5) - s.iy).abs() < 1e-9 * s.iy,
        "{} {}",
        p.second_moment(0.5),
        s.iy
    );
    // A section of another shape is refused.
    let t = StructureType::parse(Path::new("p.ohls"), &text("P8")).unwrap();
    let e = structure_pole(&t, Path::new("."), &lib)
        .unwrap()
        .unwrap_err();
    assert!(
        e.contains("not a hollow section of the pole's shape"),
        "{e}"
    );
    let t = StructureType::parse(Path::new("p.ohls"), &text("P99")).unwrap();
    assert!(structure_pole(&t, Path::new("."), &lib).unwrap().is_err());
}

/// A frame of four legs to an apex (feet fixed at z = 0) and extension
/// `+2`: four fixed joints 2 m lower and a member each to a foot; leg
/// extension `A1` lowers the joint under the first foot by 1 m more.
const TOWER: &str = r#"
id = "T"
name = "tower"
kind = "lattice"
version = 3
[analysis]
nonlinear = false
self_weight = false
[[material]]
id = "steel"
elasticity = "210 GPa"
[[section]]
id = "s"
material = "steel"
area = "2000 mm2"
iy = "500 cm4"
iz = "500 cm4"
[[node]]
id = "F1"
point = ["2 m", "2 m", "0 m"]
support = "fixed"
[[node]]
id = "F2"
point = ["-2 m", "2 m", "0 m"]
support = "fixed"
[[node]]
id = "F3"
point = ["-2 m", "-2 m", "0 m"]
support = "fixed"
[[node]]
id = "F4"
point = ["2 m", "-2 m", "0 m"]
support = "fixed"
[[node]]
id = "T"
point = ["0 m", "0 m", "10 m"]
[[member]]
id = "L1"
nodes = ["F1", "T"]
section = "s"
kind = "frame"
[[member]]
id = "L2"
nodes = ["F2", "T"]
section = "s"
kind = "frame"
[[member]]
id = "L3"
nodes = ["F3", "T"]
section = "s"
kind = "frame"
[[member]]
id = "L4"
nodes = ["F4", "T"]
section = "s"
kind = "frame"
[[point]]
label = "A1"
node = "T"

[[extension]]
name = "+0"
dz = "0 m"

[[extension]]
name = "+2"
dz = "2 m"
[[extension.node]]
id = "E1"
point = ["2.4 m", "2.4 m", "-2 m"]
support = "fixed"
[[extension.node]]
id = "E2"
point = ["-2.4 m", "2.4 m", "-2 m"]
support = "fixed"
[[extension.node]]
id = "E3"
point = ["-2.4 m", "-2.4 m", "-2 m"]
support = "fixed"
[[extension.node]]
id = "E4"
point = ["2.4 m", "-2.4 m", "-2 m"]
support = "fixed"
[[extension.member]]
id = "EL1"
nodes = ["E1", "F1"]
section = "s"
kind = "frame"
group = "x-leg"
[[extension.member]]
id = "EL2"
nodes = ["E2", "F2"]
section = "s"
kind = "frame"
[[extension.member]]
id = "EL3"
nodes = ["E3", "F3"]
section = "s"
kind = "frame"
[[extension.member]]
id = "EL4"
nodes = ["E4", "F4"]
section = "s"
kind = "frame"

[[extension]]
name = "+2A1"
dz = "2 m"
[[extension.node]]
id = "G1"
point = ["2.4 m", "2.4 m", "-2 m"]
support = "fixed"
[[extension.node]]
id = "G2"
point = ["-2.4 m", "2.4 m", "-2 m"]
support = "fixed"
[[extension.node]]
id = "G3"
point = ["-2.4 m", "-2.4 m", "-2 m"]
support = "fixed"
[[extension.node]]
id = "G4"
point = ["2.4 m", "-2.4 m", "-2 m"]
support = "fixed"
[[extension.member]]
id = "GL1"
nodes = ["G1", "F1"]
section = "s"
kind = "frame"
[[extension.member]]
id = "GL2"
nodes = ["G2", "F2"]
section = "s"
kind = "frame"
[[extension.member]]
id = "GL3"
nodes = ["G3", "F3"]
section = "s"
kind = "frame"
[[extension.member]]
id = "GL4"
nodes = ["G4", "F4"]
section = "s"
kind = "frame"
[[extension.leg]]
leg = "A"
dz = "1 m"
"#;

fn solved(m: &Model) -> crate::Solution {
    let loads = Loads {
        nodal: m.point_loads("A1", [10e3, 4e3, -20e3]).unwrap(),
        self_weight: 0.0,
        ..Default::default()
    };
    let options = Options {
        nonlinear: false,
        ..Options::default()
    };
    solve(m, &loads, &options, &default_budget()).unwrap()
}

fn sum(s: &crate::Solution) -> [f64; 3] {
    s.reactions.iter().fold([0.0; 3], |a, r| {
        [a[0] + r.force[0], a[1] + r.force[1], a[2] + r.force[2]]
    })
}

/// The extension's members join the model; the feet stand on them; the
/// reactions balance the loads; a plain extension leaves the model alone.
#[test]
fn extension_bodies_in_the_model() {
    let lib = SectionLibrary::default();
    let base = Model::from_structure_type_extended(TOWER, &lib, None).unwrap();
    assert_eq!((base.nodes.len(), base.members.len()), (5, 4));
    assert_eq!(
        Model::from_structure_type_extended(TOWER, &lib, Some("+0")).unwrap(),
        base
    );
    let m = Model::from_structure_type_extended(TOWER, &lib, Some("+2")).unwrap();
    assert_eq!((m.nodes.len(), m.members.len()), (9, 8));
    let supported: Vec<&str> = m
        .nodes
        .iter()
        .filter(|n| n.fixed.iter().any(|s| *s))
        .map(|n| n.id.as_str())
        .collect();
    assert_eq!(supported, ["E1", "E2", "E3", "E4"]);
    let s = solved(&m);
    let total = sum(&s);
    for (k, load) in [10e3, 4e3, -20e3].into_iter().enumerate() {
        assert!((total[k] + load).abs() < 1e-6 * 20e3, "{total:?}");
    }
    assert!(
        s.reactions
            .iter()
            .all(|r| m.nodes[r.node].id.starts_with('E'))
    );
    // The same loads on the body alone: the same total.
    let b = sum(&solved(&base));
    for k in 0..3 {
        assert!((b[k] - total[k]).abs() < 1e-6 * 20e3);
    }
    assert!(Model::from_structure_type_extended(TOWER, &lib, Some("+9")).is_err());
}

/// A leg extension lowers its support joint along its leg member: G1 at
/// (2.6, 2.6, −3) m, the leg 1.5 times as long; the model still balances.
#[test]
fn a_leg_extension_lowers_its_support() {
    let lib = SectionLibrary::default();
    let m = Model::from_structure_type_extended(TOWER, &lib, Some("+2A1")).unwrap();
    let g1 = m.nodes.iter().find(|n| n.id == "G1").unwrap();
    for (k, v) in [2.6, 2.6, -3.0].into_iter().enumerate() {
        assert!((g1.point[k] - v).abs() < 1e-9, "{:?}", g1.point);
    }
    let g2 = m.nodes.iter().find(|n| n.id == "G2").unwrap();
    assert_eq!(g2.point, [-2.4, 2.4, -2.0]);
    let leg = m.members.iter().find(|x| x.id == "GL1").unwrap();
    let (a, b) = (m.nodes[leg.i].point, m.nodes[leg.j].point);
    let len = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let plain = (0.4f64 * 0.4 * 2.0 + 4.0).sqrt();
    assert!((len - 1.5 * plain).abs() < 1e-9, "{len}");
    let s = solved(&m);
    let total = sum(&s);
    assert!((total[2] - 20e3).abs() < 1e-6 * 20e3, "{total:?}");
    // The lowered support takes a reaction.
    let r = s
        .reactions
        .iter()
        .find(|r| m.nodes[r.node].id == "G1")
        .unwrap();
    assert!(r.force[2].abs() > 1.0, "{r:?}");
}

/// A leg chosen one by one on the placed structure (decided 2026-12-13):
/// leg A of "+2" 1 m longer from the type's set: its piece's E1 lower along its leg;
/// nothing chosen is the model as before; a model file has none.
#[test]
fn a_leg_chosen_on_the_placed_structure() {
    let lib = SectionLibrary::default();
    let bolts = ohl_structures::bolts::BoltLibrary::default();
    let text = format!("{TOWER}\n[[leg_extension]]\nname = \"+1\"\ndz = \"1 m\"\n");
    let none = ohl_structures::LegChoice::new();
    for e in [None, Some("+2")] {
        assert_eq!(
            Model::from_structure_type_placed(&text, &lib, &bolts, e, &none).unwrap(),
            Model::from_structure_type_extended(&text, &lib, e).unwrap()
        );
    }
    let legs: ohl_structures::LegChoice = [("A".to_owned(), "+1".to_owned())].into();
    let m = Model::from_structure_type_placed(&text, &lib, &bolts, Some("+2"), &legs).unwrap();
    let plus2 = Model::from_structure_type_extended(&text, &lib, Some("+2")).unwrap();
    assert_eq!(m.members.len(), plus2.members.len());
    let e1 = m.nodes.iter().find(|n| n.id == "E1").unwrap();
    for (k, v) in [2.6, 2.6, -3.0].into_iter().enumerate() {
        assert!((e1.point[k] - v).abs() < 1e-9, "{:?}", e1.point);
    }
    // On the body itself: F1 (2, 2, 0) 1 m lower along L1.
    let m = Model::from_structure_type_placed(&text, &lib, &bolts, None, &legs).unwrap();
    let f1 = m.nodes.iter().find(|n| n.id == "F1").unwrap();
    assert!(
        f1.point[2] < -0.999 && f1.point[2] > -1.001,
        "{:?}",
        f1.point
    );
    assert!(f1.fixed.iter().any(|s| *s));
    let bad: ohl_structures::LegChoice = [("A".to_owned(), "+7".to_owned())].into();
    assert!(Model::from_structure_type_placed(&text, &lib, &bolts, None, &bad).is_err());
}

/// A model file has no extensions; a structure file names one it has.
#[test]
fn extensions_of_model_files_are_refused() {
    let dir = std::env::temp_dir().join(format!("ohl-fe-ext-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.ohls");
    std::fs::write(&path, TOWER).unwrap();
    let lib = SectionLibrary::default();
    assert_eq!(
        Model::load_extended(&path, &lib, Some("+2"))
            .unwrap()
            .nodes
            .len(),
        9
    );
    let e = Model::load_extended(&example("type-02-model.ohlfe"), &lib, Some("+2")).unwrap_err();
    assert!(e.contains("no extension"), "{e}");
    std::fs::remove_dir_all(&dir).ok();
}

/// A hollow steel pole with its yield stress and no capacity given is
/// checked by ASCE/SEI 48-19 (decided 2026-11-03): a round shaft 400 mm ×
/// 8 mm (D/t 50: F_a = F_b = F_y, Eqs. 5.2-13, 5.2-15), 10 m above
/// ground, 10 kN across and 20 kN down at its top: at the ground line P =
/// 20 kN, M = 100 kN m, V = 10 kN; the compression side's combined stress
/// √((P/A + Mc/I)² + 3 (2V/A)²) over F_y governs (5.2-21). A given
/// moment capacity keeps the old check.
#[test]
fn a_steel_shaft_by_asce48() {
    let text = |extra: &str| {
        format!(
            "format = \"ohl-pole\"\nversion = 1\nid = \"s\"\nmaterial = \"steel\"\n\
             length = \"12 m\"\nembedment = \"2 m\"\ntop_diameter = \"400 mm\"\n\
             ground_diameter = \"400 mm\"\nwall = \"8 mm\"\n{extra}"
        )
    };
    let pole = Pole::parse(&text("yield = \"345 MPa\"\n")).unwrap();
    assert!(pole.by_code());
    let loads = [PoleLoad {
        point: [0.0, 0.0, 10.0],
        force: [10e3, 0.0, -20e3],
        moment: [0.0; 3],
    }];
    let c = check_pole(&pole, &loads, [0.0, 0.0], 1.0, false, &default_budget()).unwrap();
    let (d, t) = (0.4f64, 0.008f64);
    let a = std::f64::consts::PI / 4.0 * (d * d - (d - 2.0 * t).powi(2));
    let i = std::f64::consts::PI / 64.0 * (d.powi(4) - (d - 2.0 * t).powi(4));
    let sigma = 20e3 / a + 100e3 * 0.2 / i;
    let tau = 2.0 * 10e3 / a;
    let expected = (sigma * sigma + 3.0 * tau * tau).sqrt() / 345e6;
    assert!(
        (c.usage - expected).abs() < 1e-9,
        "{} {expected} {}",
        c.usage,
        c.governs
    );
    assert!(c.height.abs() < 1e-9);
    assert!(
        c.governs
            .starts_with("ASCE/SEI 48-19 at 0.0 m: compression side"),
        "{}",
        c.governs
    );
    let given = Pole::parse(&text(
        "yield = \"345 MPa\"\nmoment_capacity = \"500 kN m\"\n",
    ))
    .unwrap();
    assert!(!given.by_code());
    let c = check_pole(&given, &loads, [0.0, 0.0], 1.0, false, &default_budget()).unwrap();
    assert!((c.usage - 100e3 / 500e3).abs() < 1e-9);
    // Neither: refused, naming the yield.
    let e = Pole::parse(&text("")).unwrap_err();
    assert!(e.contains("yield"), "{e}");
}

/// A solid wood pole with its strength class by SIA 265 (decided
/// 2026-11-03): at the ground line (37) with k_c of the cantilever (L_K
/// = 2 H, the radius at mid-height), η_w 0.6 when no moisture class is
/// given; a steel shaft by SIA 263 when its code says so.
#[test]
fn wood_by_sia265_and_steel_by_sia263() {
    let text = "format = \"ohl-pole\"\nversion = 1\nid = \"w\"\nmaterial = \"wood\"\n\
                length = \"12 m\"\nembedment = \"2 m\"\ntop_diameter = \"300 mm\"\n\
                ground_diameter = \"300 mm\"\nstrength_class = \"C24\"\n";
    let pole = Pole::parse(text).unwrap();
    assert!(pole.by_timber_code());
    let loads = [PoleLoad {
        point: [0.0, 0.0, 10.0],
        force: [5e3, 0.0, -20e3],
        moment: [0.0; 3],
    }];
    let c = check_pole(&pole, &loads, [0.0, 0.0], 1.0, false, &default_budget()).unwrap();
    let c24 = crate::sia265::class("C24").unwrap();
    let d = 0.3f64;
    let lambda = 2.0 * 10.0 / (d / 4.0);
    let kc = crate::sia265::kc(crate::sia265::lambda_rel(lambda, &c24));
    let a = std::f64::consts::PI * d * d / 4.0;
    let w = std::f64::consts::PI * d.powi(3) / 32.0;
    let expected = 20e3 / a / (kc * 12e6 * 0.6) + 50e3 / w / (14e6 * 0.6);
    assert!(
        (c.usage - expected).abs() < 1e-9,
        "{} {expected} {}",
        c.usage,
        c.governs
    );
    assert!(
        c.governs.starts_with("SIA 265:2012 at 0.0 m, C24"),
        "{}",
        c.governs
    );
    assert!(c.governs.contains("moisture class 3 assumed"));
    let bad = Pole::parse(&text.replace("C24", "C99")).unwrap_err();
    assert!(bad.contains("strength_class"), "{bad}");
    // Steel by SIA 263.
    let steel = Pole::parse(
        "format = \"ohl-pole\"\nversion = 1\nid = \"s\"\nmaterial = \"steel\"\n\
         length = \"12 m\"\nembedment = \"2 m\"\ntop_diameter = \"400 mm\"\n\
         ground_diameter = \"400 mm\"\nwall = \"10 mm\"\nyield = \"355 MPa\"\n\
         code = \"sia263-2013\"\n",
    )
    .unwrap();
    let c = check_pole(&steel, &loads, [0.0, 0.0], 1.0, false, &default_budget()).unwrap();
    assert!(
        c.governs.starts_with("SIA 263:2013 at 0.0 m"),
        "{}",
        c.governs
    );
    // Its buckling as a member not covered: named (2026-11-08).
    assert!(
        c.governs
            .contains("the pole's buckling as a member not checked (SIA 263 4.5.1)"),
        "{}",
        c.governs
    );
}

/// A solid wood pole's own weight is in its axial force, and in the moment
/// of a tilted base's lean (2026-12-21; before, only a hollow shaft's).
///
/// By hand, a cylinder D = 0.3 m, 10 m above the ground, 650 kg/m³:
/// A = π·0.3²/4 = 0.0706858 m², its weight 0.0706858 × 10 × 650 × 9.80665
/// = 4 505.8 N. With 20 kN down and 5 kN across at the top, at the ground
/// N = 24 505.8 N, M = 50 kN·m; λ = 20/0.075 = 266.7. Leaning by 0.01 the
/// top load is 0.1 m off, the weight's middle 0.05 m:
/// M = 50 000 + 2 000 + 225.3 = 52 225.3 N·m.
#[test]
fn a_wood_pole_carries_its_own_weight() {
    let text = "format = \"ohl-pole\"\nversion = 1\nid = \"w\"\nmaterial = \"wood\"\n\
                length = \"12 m\"\nembedment = \"2 m\"\ntop_diameter = \"300 mm\"\n\
                ground_diameter = \"300 mm\"\nstrength_class = \"C24\"\n\
                density = \"650 kg/m3\"\n";
    let pole = Pole::parse(text).unwrap();
    let loads = [PoleLoad {
        point: [0.0, 0.0, 10.0],
        force: [5e3, 0.0, -20e3],
        moment: [0.0; 3],
    }];
    let c24 = crate::sia265::class("C24").unwrap();
    let kc = crate::sia265::kc(crate::sia265::lambda_rel(20.0 / 0.075, &c24));
    let (a, w) = (0.070_685_8, 0.002_650_72);
    let usage = |n: f64, m: f64| n / a / (kc * 12e6 * 0.6) + m / w / (14e6 * 0.6);
    let check = |factor: f64, lean: [f64; 2]| {
        crate::pole::check_pole_leaning(
            &pole,
            &loads,
            [0.0; 2],
            1.0,
            factor,
            lean,
            false,
            &default_budget(),
        )
        .unwrap()
        .usage
    };
    for (factor, lean, n, m) in [
        (0.0, [0.0; 2], 20_000.0, 50_000.0),
        (1.0, [0.0; 2], 24_505.8, 50_000.0),
        (1.5, [0.0; 2], 26_758.7, 50_000.0),
        (1.0, [0.01, 0.0], 24_505.8, 52_225.3),
    ] {
        let (u, hand) = (check(factor, lean), usage(n, m));
        assert!(
            (u - hand).abs() < 1e-5 * hand,
            "{factor} {lean:?}: {u} {hand}"
        );
    }
}
