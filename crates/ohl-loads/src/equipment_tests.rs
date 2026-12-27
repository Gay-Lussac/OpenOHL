// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The loads of the equipment on a structure, by hand (2026-12-27). Every
//! structure, piece and value is INVENTED.

use std::f64::consts::PI;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use ohl_structures::{LibraryItem, StructureLibrary, StructureType};

use super::*;
use crate::analysis::Analyses;
use crate::v4_tests::{library, two_wires, weather};
use crate::{IceOn, StructureIce, add_structure_loads, capacity, structure_loads};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * (1.0 + b.abs()), "{a}, by hand {b}");
}

fn whole(text: &str) -> String {
    format!("format = \"ohl-structure\"\nversion = 44\nid = \"E\"\nname = \"e\"\n{text}")
}

fn read(text: &str) -> StructureType {
    StructureType::parse(Path::new("e.ohls"), &whole(text)).unwrap()
}

/// The library of the one type of `text`, in a file: a line's check reads its
/// model from there.
fn types(text: &str) -> StructureLibrary {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
        "ohl-loads-equipment-{}-{}",
        N.fetch_add(1, Ordering::Relaxed),
        std::process::id()
    )));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("e.ohls");
    std::fs::write(&path, whole(text)).unwrap();
    let mut types = StructureLibrary::default();
    types.insert(&path, read(text)).unwrap();
    types
}

/// Four bars from a square of 2 a = 4 m on the ground to a joint 6 m above
/// its middle, without weight, 100 kN allowed in compression.
fn pyramid(equipment: &str) -> String {
    let mut t = String::from(
        "kind = \"lattice\"\n[analysis]\nnonlinear = false\nself_weight = false\n\
         capacity = \"simple\"\n\
         [[material]]\nid = \"s\"\nelasticity = \"210 GPa\"\nyield = \"235 MPa\"\n\
         [[section]]\nid = \"b\"\nmaterial = \"s\"\narea = \"20 cm²\"\niy = \"400 cm⁴\"\niz = \"400 cm⁴\"\n\
         [[node]]\nid = \"J\"\npoint = [\"0 m\", \"0 m\", \"6 m\"]\n",
    );
    for (k, (x, y)) in [(2, 2), (-2, 2), (-2, -2), (2, -2)].into_iter().enumerate() {
        t += &format!(
            "[[node]]\nid = \"F{k}\"\npoint = [\"{x} m\", \"{y} m\", \"0 m\"]\nsupport = \"pinned\"\n\
             [[member]]\nid = \"L{k}\"\nnodes = [\"F{k}\", \"J\"]\nkind = \"truss\"\nsection = \"b\"\n\
             capacity_compression = \"100 kN\"\ncapacity_tension = \"100 kN\"\n"
        );
    }
    format!("{t}[[point]]\nlabel = \"P\"\nnode = \"J\"\n{equipment}")
}

/// The usage of a pyramid's worst bar under a pull `h` along one axis and a
/// load `down` at its top: L/4 · (|down|/6 + h/2) of 100 kN, L its length.
fn by_hand(h: f64, down: f64) -> f64 {
    let l = 44.0_f64.sqrt();
    l / 4.0 * (down.abs() / 6.0 + h.abs() / 2.0) / 100e3
}

const PIECE: &str = "[[equipment]]\nlabel = \"S1\"\njoint = \"J\"\nweight = \"3 kN\"\n\
                     drag = 2.0\nwind_area_across = \"0.6 m²\"\nwind_area_along = \"0.9 m²\"\n";

/// A box of 0.5 × 0.8 × 1.2 m with 20 mm of ice of 900 kg/m³, 500 Pa of wind
/// along the line and snow of 1 kPa: every number on paper.
#[test]
fn the_loads_of_a_box_by_hand() {
    let t = read(
        "kind = \"lattice\"\n[[equipment]]\njoint = \"J\"\nweight = \"3 kN\"\ndrag = 2.0\n\
         size = [\"0.5 m\", \"0.8 m\", \"1.2 m\"]\n",
    );
    let e = &t.equipment[0];
    let ice = ShaftIce::Layer(IceOn {
        thickness: 0.02,
        density: 900.0,
    });
    let on = OnEquipment {
        weight: 1.3,
        wind: [0.0, 500.0],
        ice: vec![(ice, 1.5)],
        snow: 1000.0,
        by_height: false,
    };
    let p = OnPiece::of(e, &on);
    near(p.weight, 3900.0);
    near(p.snow, 400.0);
    // 2 (0.40 + 0.96 + 0.60) = 3.92 m² of surface; the edges 2.5 m.
    let volume = 3.92 * 0.02 + PI * 2.5 * 4e-4 + 4.0 / 3.0 * PI * 8e-6;
    near(p.ice, volume * 900.0 * STANDARD_GRAVITY * 1.5);
    // Seen along the line 0.54 × 1.24 m with its ice.
    near(p.wind[0], 0.0);
    near(p.wind[1], 500.0 * 2.0 * 0.54 * 1.24);
    assert_eq!(p.force()[2], -(p.weight + p.ice + p.snow));
    // At 45° each direction takes the area the whole box shows, 1.2 × (0.8 +
    // 0.5)/√2 m², or its own where that is larger.
    let q = 500.0 / 2.0_f64.sqrt();
    let bare = OnEquipment {
        wind: [q, q],
        ..OnEquipment::default()
    };
    let p = OnPiece::of(e, &bare);
    let shown = 2.0 * 1.2 * 1.3 / 2.0_f64.sqrt();
    assert!(shown > 2.0 * 1.2 * 0.8);
    near(p.wind[0], q * shown);
    near(p.wind[1], q * shown);
    // An open frame of 6 m of bars, 200 mm round: ice as on a member, a bar's
    // 50 mm wide 90 mm with it.
    let t = read(
        "kind = \"lattice\"\n[[equipment]]\njoint = \"J\"\nwind_area_along = \"0.3 m²\"\n\
         length = \"6 m\"\noutline = \"200 mm\"\n",
    );
    let p = OnPiece::of(&t.equipment[0], &on);
    let layer = 0.2 * 0.02 + PI * 4e-4;
    near(p.ice, layer * 6.0 * 900.0 * STANDARD_GRAVITY * 1.5);
    near(p.wind[1], 500.0 * 0.3 * 90.0 / 50.0);
    // An ice per metre of member: on the bars, none on a box, which is said.
    let of_line = OnEquipment {
        ice: vec![(ShaftIce::PerMetre(30.0), 1.0)],
        ..OnEquipment::default()
    };
    near(OnPiece::of(&t.equipment[0], &of_line).ice, 180.0);
    assert!(lacking(&t, &of_line, 0.0).is_empty());
    let boxed = read(
        "kind = \"lattice\"\n[[equipment]]\njoint = \"J\"\n\
         size = [\"0.5 m\", \"0.8 m\", \"1.2 m\"]\n",
    );
    assert!(lacking(&boxed, &of_line, 0.0)[0].contains("what the ice settles on"));
}

/// The member check of a line with a piece on the pyramid's top, factored:
/// 1.35 × 3 kN down and 1.5 × 500 Pa × 2.0 × 0.6 m² across; the wires pull
/// 10 kN across. And with a pull up that its weight takes some of: the check
/// without it counts.
#[test]
fn a_lattice_by_hand() {
    let case = LoadCase {
        vertical: 1.35,
        transverse: 1.5,
        ..LoadCase::from_weather("wind")
    };
    let wind = &weather()[1];
    let check = |equipment: &str, wires: [f64; 3]| {
        let text = pyramid(equipment);
        let (t, types) = (read(&text), types(&text));
        let analyses = Analyses::load(&types, &ohl_sections::SectionLibrary::default());
        let mut notes = Vec::new();
        let loads = [("P".to_owned(), wires, [0.0; 3])];
        let c = analyses.fe(&t, None, &loads, &case, Some(wind), &mut notes);
        (c.unwrap(), notes)
    };
    // (Loads: across, along, down. The wind blows to the left.)
    let pull = [-10e3, 0.0, 0.0];
    let (bare, notes) = check("", pull);
    near(bare.usage, by_hand(10e3, 0.0));
    assert!(!notes.iter().any(|n| n.contains("equipment")), "{notes:?}");
    let (with, notes) = check(PIECE, pull);
    let across = 10e3 + 1.5 * 500.0 * 1.2;
    near(with.usage, by_hand(across, 1.35 * 3e3));
    assert!(
        (notes.iter()).any(|n| n.contains("S1 weight 4.05 kN, wind 0.90 kN")),
        "{notes:?}"
    );
    // At the top under the case's one pressure: said with the result.
    let one = |notes: &[String]| (notes.iter()).any(|n| n.contains("S1 (6.0 m up)"));
    assert!(one(&notes), "{notes:?}");
    let (_, notes) = check(&format!("{PIECE}height_factor = 1.0\n"), pull);
    assert!(!one(&notes), "{notes:?}");
    // Lifted by 20 kN: its weight helps, so it is not counted on.
    let up = [0.0, 0.0, -20e3];
    let (lifted, _) = check(PIECE, up);
    near(lifted.usage, by_hand(0.0, 20e3));
    assert!(
        lifted.governs.ends_with("(without its equipment)"),
        "{}",
        lifted.governs
    );

    // Not in its joint: bars take no moment, which is said.
    let beside = PIECE.replace("weight", "at = [\"1 m\", \"0 m\", \"6 m\"]\nweight");
    let (_, notes) = check(&beside, pull);
    let said =
        |what: &str| (notes.iter()).any(|n| n.contains("NOT ON THE SAFE SIDE") && n.contains(what));
    assert!(
        said("the moment of its lever to joint J (4.05 kN m)"),
        "{notes:?}"
    );
    // A joint that is not there, a missing area: said.
    let (_, notes) = check("[[equipment]]\njoint = \"K\"\nweight = \"1 kN\"\n", pull);
    for what in ["no joint K in the model", "the wind area across the line"] {
        assert!(
            (notes.iter()).any(|n| n.contains("NOT ON THE SAFE SIDE") && n.contains(what)),
            "{what}: {notes:?}"
        );
    }
}

/// One pressure for every height: said of a piece higher than 1/e of the
/// structure, until it gives its height factor, which its wind then takes.
#[test]
fn a_piece_high_up_under_one_pressure() {
    let of = |z: f64, more: &str| {
        read(&format!(
            "kind = \"pole\"\nheight = \"20 m\"\n[[extension]]\nname = \"+10\"\ndz = \"10 m\"\n\
             [[equipment]]\nlabel = \"S1\"\nat = [\"0 m\", \"0 m\", \"{z} m\"]\n\
             weight = \"1 kN\"\nwind_area_across = \"0.5 m²\"\nwind_area_along = \"0.5 m²\"\n{more}"
        ))
    };
    let wind = OnEquipment {
        weight: 1.0,
        wind: [800.0, 0.0],
        ..OnEquipment::default()
    };
    let said = |t: &StructureType, on: &OnEquipment, dz: f64| lacking(t, on, dz);
    let high = said(&of(16.0, ""), &wind, 0.0);
    assert_eq!(high.len(), 1);
    for what in [
        "NOT ON THE SAFE SIDE",
        "S1 (16.0 m up)",
        "higher than 7.4 m",
        "20.0 m",
    ] {
        assert!(high[0].contains(what), "{what}: {}", high[0]);
    }
    // Low on it: nothing; on an extension it is 15 m of 30 m up.
    assert!(said(&of(5.0, ""), &wind, 0.0).is_empty());
    assert!(said(&of(5.0, ""), &wind, 10.0)[0].contains("S1 (15.0 m up)"));
    // No wind, or a wind by height: nothing.
    assert!(said(&of(16.0, ""), &OnEquipment::weight_alone(1.0), 0.0).is_empty());
    let by_height = OnEquipment {
        by_height: true,
        ..wind.clone()
    };
    assert!(said(&of(16.0, ""), &by_height, 0.0).is_empty());
    // Given: taken, and nothing said.
    let given = of(16.0, "height_factor = 1.25\n");
    assert!(said(&given, &wind, 0.0).is_empty());
    near(OnPiece::of(&given.equipment[0], &wind).wind[0], 500.0);
}

/// The moment of a piece beside its joint, where a frame member takes it.
#[test]
fn a_lever_on_a_frame_joint() {
    let text = "kind = \"lattice\"\n[analysis]\nnonlinear = false\nself_weight = false\n\
         [[material]]\nid = \"s\"\nelasticity = \"210 GPa\"\nyield = \"235 MPa\"\n\
         [[section]]\nid = \"b\"\nmaterial = \"s\"\narea = \"20 cm²\"\niy = \"400 cm⁴\"\niz = \"400 cm⁴\"\n\
         [[node]]\nid = \"F\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\nsupport = \"fixed\"\n\
         [[node]]\nid = \"J\"\npoint = [\"0 m\", \"0 m\", \"6 m\"]\n\
         [[member]]\nid = \"m\"\nnodes = [\"F\", \"J\"]\nkind = \"frame\"\nsection = \"b\"\n\
         [[equipment]]\njoint = \"J\"\nat = [\"1 m\", \"0.5 m\", \"6.2 m\"]\nweight = \"2 kN\"\n\
         wind_area_across = \"0.4 m²\"\nwind_area_along = \"0.4 m²\"\n";
    let (t, types) = (read(text), types(text));
    let analyses = Analyses::load(&types, &ohl_sections::SectionLibrary::default());
    let model = analyses.model("E", None).unwrap();
    let on = OnEquipment {
        weight: 1.0,
        wind: [1000.0, 0.0],
        ..OnEquipment::default()
    };
    let mut notes = Vec::new();
    let l = on_joints(&t, model, &on, &mut notes);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].force, [400.0, 0.0, -2000.0]);
    // r × F = (1, 0.5, 0.2) × (400, 0, −2000).
    for (a, b) in l[0].moment.into_iter().zip([-1000.0, 2080.0, -200.0]) {
        near(a, b);
    }
}

/// A round pole of 10 m without P-Delta, 100 kN m allowed: a piece 1.5 m to
/// the left at 8 m, 2 kN and 0.5 m², the wind from the right.
#[test]
fn a_pole_by_hand() {
    let pole = |equipment: &str| {
        format!(
            "kind = \"other\"\n{equipment}[pole]\nshape = \"round\"\n\
             material = \"steel\"\nwall = \"8 mm\"\nmoment_capacity = \"100 kN m\"\ndrag = 1.0\n\
             [[pole.outline]]\nz = \"0 m\"\ndiameter = \"400 mm\"\n\
             [[pole.outline]]\nz = \"10 m\"\ndiameter = \"400 mm\"\n\
             [[point]]\nlabel = \"P\"\npoint = [\"0 m\", \"0 m\", \"10 m\"]\n"
        )
    };
    let piece = "[[equipment]]\nlabel = \"S1\"\nat = [\"-1.5 m\", \"0 m\", \"8 m\"]\n\
                 weight = \"2 kN\"\nwind_area_across = \"0.5 m²\"\n";
    let case = LoadCase {
        vertical: 1.3,
        transverse: 1.5,
        ..LoadCase::from_weather("wind")
    };
    let wind = &weather()[1];
    let check = |equipment: &str, wires: f64| {
        let text = pole(equipment);
        let (t, types) = (read(&text), types(&text));
        let analyses = Analyses::load(&types, &ohl_sections::SectionLibrary::default());
        let mut notes = Vec::new();
        let loads = [("P".to_owned(), [wires, 0.0, 0.0], [0.0; 3])];
        let c = analyses.pole(&t, None, &loads, &case, Some(wind), &mut notes);
        (c.unwrap(), notes)
    };
    // To the left: the wires' 1 kN at 10 m, 1.5 × 500 Pa on 0.4 m × 10 m of
    // shaft at 5 m, on 0.5 m² at 8 m; 1.3 × 2 kN at 1.5 m the same way.
    let shaft = 1.5 * 500.0 * 4.0 * 5.0;
    let (on_it, weight) = (1.5 * 500.0 * 0.5 * 8.0, 1.3 * 2e3 * 1.5);
    let of = |m: f64| m / 100e3;
    let close = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-3, "{a}, by hand {b}");
    close(check("", -1e3).0.usage, of(10e3 + shaft));
    let (with, notes) = check(piece, -1e3);
    close(with.usage, of(10e3 + shaft + on_it + weight));
    assert!(!with.governs.contains("equipment"), "{}", with.governs);
    assert!(
        (notes.iter()).any(|n| n.contains("S1 weight 2.60 kN, wind 0.38 kN")),
        "{notes:?}"
    );
    // The wires' 5 kN the other way: the weight would hold against them, and
    // the wind on the piece is taken from the other side.
    let (back, _) = check(piece, 5e3);
    close(back.usage, of(50e3 - shaft + on_it));
    assert!(
        back.governs.contains(NO_WEIGHT) && back.governs.contains(OTHER_SIDE),
        "{}",
        back.governs
    );
    assert_eq!(most_ways(&read(&pole(piece))), 4);
    assert_eq!(most_ways(&read(&pole(""))), 1);
    assert_eq!(
        way_under_weight(&format!("{NO_WEIGHT}, {OTHER_SIDE}")),
        NO_WEIGHT
    );
}

/// Every case of a line has it: in the list of structure loads (a structure
/// turned to the line's axes), and in what moves the structure at calculation
/// levels 3 and 4, whose stringing state has its weight. Where only allowable
/// loads check the type they say that it is not in them.
#[test]
fn every_path_of_a_line_has_it() {
    let mut line = two_wires();
    line.structures[1].structure_type = Some("E".into());
    let sized = PIECE.replace("drag", "size = [\"0.5 m\", \"0.8 m\", \"1.2 m\"]\ndrag");
    let text = pyramid(&sized);
    let (t, types) = (read(&text), types(&text));
    let mut iced = LoadCase {
        name: "iced".into(),
        vertical: 1.35,
        ..LoadCase::from_weather("wind")
    };
    iced.on_structure.ice = Some(StructureIce::Thickness(0.02));
    iced.on_structure.ice_density = Some(900.0);
    let calm = LoadCase {
        vertical: 1.35,
        ..LoadCase::from_weather("calm")
    };
    let sections = ohl_sections::SectionLibrary::default();
    let budget = crate::default_budget();
    let mut loads = structure_loads(
        &line,
        &library(),
        &weather(),
        &[calm, iced.clone()],
        &budget,
    )
    .unwrap();
    add_structure_loads(&mut loads, &line, &types, &sections, &weather());
    let rows = |k: usize| -> Vec<(&str, [f64; 3], [f64; 3])> {
        (loads[k].loads.iter())
            .filter(|l| l.structure == "T2" && l.label.starts_with("equipment"))
            .map(|l| (l.label.as_str(), l.local, l.factored))
            .collect()
    };
    assert_eq!(
        rows(0),
        [(
            "equipment S1: weight",
            [0.0, 0.0, 3000.0],
            [0.0, 0.0, 1.35 * 3000.0]
        )]
    );
    let on = OnEquipment::of(&iced, Some(&weather()[1]), None, false).0;
    let piece = OnPiece::of(&t.equipment[0], &on);
    let got = rows(1);
    assert_eq!(
        got.iter().map(|r| r.0).collect::<Vec<_>>(),
        [
            "equipment S1: weight",
            "equipment S1: wind",
            "equipment S1: ice and snow"
        ]
    );
    near(got[1].1[0], piece.wind[0]);
    near(got[2].1[2], piece.ice);
    assert!(piece.wind[0] < -600.0 && piece.ice > 500.0, "{piece:?}");
    let at = (loads[1].loads.iter())
        .find(|l| l.label == "equipment S1: wind")
        .unwrap();
    near(at.at[2], line.structures[1].position[2] + 6.0);
    // The wind across a line that runs east blows north or south.
    near(at.force[0], 0.0);
    near(at.force[1].abs(), piece.wind[0].abs());

    // Calculation levels 3 and 4: the change from the stringing state.
    let analyses = Analyses::load(&types, &sections);
    let model = analyses.model("E", None).unwrap();
    let key = ("E".to_owned(), None);
    let own = analyses.own_loads(&key, model, &t, None, &iced, &weather()[1]);
    let sum = own
        .iter()
        .fold([0.0; 3], |s, l| [0, 1, 2].map(|k| s[k] + l.force[k]));
    near(sum[0], piece.wind[0]);
    near(sum[2], -piece.ice);
    let strung = crate::flexibility::equipment_weight(&t, model);
    assert_eq!((strung.len(), strung[0].force), (1, [0.0, 0.0, -3000.0]));

    // Allowable loads alone.
    let mut plain = t.clone();
    plain.members.clear();
    plain.nodes.clear();
    plain.points.clear();
    plain.capacity = Some(
        toml::from_str(
            "[[attachment]]\npoint = \"A1\"\ntransverse = \"90 kN\"\n\
                        longitudinal = \"90 kN\"\nvertical = \"90 kN\"\n",
        )
        .unwrap(),
    );
    let mut allowable = StructureLibrary::default();
    allowable.insert(Path::new("e.ohls"), plain).unwrap();
    let usage = capacity::usage(&line, &allowable, &library(), &weather(), &loads);
    let t2 = (usage[0].structures.iter())
        .find(|s| s.structure == "T2")
        .unwrap();
    let c = t2.loads.as_ref().unwrap();
    assert!(
        c.not_safe > 0 && c.governs.contains("the equipment on the structure is not"),
        "{c:?}"
    );
}
