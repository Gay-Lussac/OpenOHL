// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The connections read into the model by an index of names (O44 L35,
//! 2026-12-06): the model the same as reading them by going through the
//! lists (kept below as it was), on generated structures (names nothing
//! has, a plate's name at several joints, plates paired, splices, a
//! member's or joint's name twice) and on the bundled examples.

use std::path::Path;

use ohl_sections::SectionLibrary;
use ohl_structures::bolts::BoltLibrary;
use ohl_structures::connections::{BoltedLeg, TypeConnection, TypePlate, TypeSplice};

use super::{Through, connected_leg, holes_of, read_connections, splice_onto, worked_planes};
use crate::design::{EndBolts, EndDesign, Onto, Paired};
use crate::model::Model;

/// A small deterministic generator (xorshift).
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

const NODES: [&str; 6] = ["N1", "N2", "N3", "N4", "N5", "N6"];
const MEMBERS: [&str; 8] = ["M1", "M2", "M3", "M4", "M5", "M6", "M7", "M8"];
const PLATES: [&str; 3] = ["P1", "P2", "P3"];

/// A generated structure's text: joints, members between them, plates
/// (a name at several joints, some paired with another plate on a
/// member), splices, and connections onto members, plates, splices and
/// names nothing has.
fn generated(g: &mut Gen) -> String {
    let mut s = String::from(
        "[analysis]\nself_weight = false\ncapacity = \"simple\"\n\
         [[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\n\
         [[section]]\nid = \"s\"\nmaterial = \"steel\"\narea = \"1000 mm2\"\n\
         iy = \"200 cm4\"\niz = \"200 cm4\"\n",
    );
    for (k, id) in NODES.iter().enumerate() {
        s += &format!(
            "[[node]]\nid = \"{id}\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\n",
            k % 2,
            k / 2,
            2 * k
        );
        if k == 0 {
            s += "support = \"fixed\"\n";
        }
    }
    let mut ends: Vec<(&str, &str, &str)> = Vec::new();
    for m in MEMBERS {
        let a = g.below(NODES.len());
        let b = (a + 1 + g.below(NODES.len() - 1)) % NODES.len();
        ends.push((m, NODES[a], NODES[b]));
        s += &format!(
            "[[member]]\nid = \"{m}\"\nnodes = [\"{}\", \"{}\"]\nsection = \"s\"\nkind = \"frame\"\n",
            NODES[a], NODES[b]
        );
    }
    let joints = ["N1", "N2", "N3", "N4", "N5", "N6", "N9"];
    let mut ontos: Vec<&str> = MEMBERS.to_vec();
    ontos.extend(PLATES);
    ontos.extend(["S1", "S2", "X9"]);
    let mut onto_plates: Vec<(&str, &str, &str)> = Vec::new();
    for _ in 0..g.below(18) {
        let (member, joint) = if g.below(4) > 0 {
            let (m, a, b) = ends[g.below(ends.len())];
            (m, if g.below(2) == 0 { a } else { b })
        } else {
            (g.pick(&["M1", "M3", "M99"]), g.pick(&joints))
        };
        s += &format!("[[connection]]\nmember = \"{member}\"\njoint = \"{joint}\"\n");
        let onto = g.pick(&ontos);
        match g.below(5) {
            0 => {}
            1 => s += "kind = \"bolted\"\n",
            2 => s += "kind = \"continuous\"\n",
            3 => s += "kind = \"fixed\"\n",
            _ => s += "kind = \"pinned\"\n",
        }
        if g.below(6) > 0 {
            s += &format!("onto = \"{onto}\"\n");
            if PLATES.contains(&onto) {
                onto_plates.push((member, joint, onto));
            }
        }
        match g.below(4) {
            0 => s += "leg = \"both\"\n",
            1 => s += "leg = \"long\"\n",
            _ => {}
        }
        if g.below(3) == 0 {
            s += &format!("shift = \"{} mm\"\n", g.below(3) * 10);
        }
        if g.below(2) == 0 {
            s += &format!(
                "[connection.bolts]\ncount = {}\ndiameter = \"16 mm\"\n",
                1 + g.below(4)
            );
            s += [
                "",
                "grade = \"5.6\"\n",
                "grade = \"8.8\"\n",
                "grade = \"own\"\n",
            ][g.below(4)];
        }
    }
    // Mostly the plates the connections name, at their joints, some with
    // a second plate paired with them on the connection's member.
    for &(member, joint, plate) in &onto_plates {
        if g.below(3) == 0 {
            continue;
        }
        s += &format!("[[plate]]\nid = \"{plate}\"\njoint = \"{joint}\"\nthickness = \"10 mm\"\n");
        if g.below(2) == 0 {
            s += &format!(
                "[[plate]]\nid = \"Q{plate}\"\njoint = \"{joint}\"\nthickness = \"{} mm\"\n\
                 [plate.paired]\nplate = \"{plate}\"\nmember = \"{member}\"\n",
                8 + 2 * g.below(2)
            );
        }
    }
    for _ in 0..g.below(7) {
        s += &format!(
            "[[plate]]\nid = \"{}\"\njoint = \"{}\"\nthickness = \"{} mm\"\n",
            g.pick(&PLATES),
            g.pick(&joints),
            8 + 2 * g.below(3)
        );
        if g.below(2) == 0 {
            s += &format!(
                "[plate.paired]\nplate = \"{}\"\nmember = \"{}\"\n",
                g.pick(&PLATES),
                g.pick(&MEMBERS)
            );
        }
    }
    for x in ["S1", "S2", "S1"] {
        if g.below(2) == 0 {
            continue;
        }
        s += &format!(
            "[[splice]]\nid = \"{x}\"\njoint = \"{}\"\nmembers = [\"{}\", \"{}\"]\n\
             [[splice.cover]]\nface = \"outer\"\nleg = \"long\"\nthickness = \"{} mm\"\n",
            g.pick(&joints),
            g.pick(&MEMBERS),
            g.pick(&MEMBERS),
            6 + 2 * g.below(3)
        );
    }
    s
}

/// The model of `text` without its connections read, and the file's
/// tables as the model's reading takes them.
fn bare(text: &str) -> Option<(Model, toml::Table)> {
    let mut file: toml::Table = toml::from_str(text).ok()?;
    ohl_structures::on_members::apply_to_table(&mut file).ok()?;
    let mut plain = file.clone();
    plain.remove("joint_details");
    plain.remove("connection");
    let model = Model::from_structure_type_with_bolts(
        &toml::to_string(&plain).ok()?,
        &SectionLibrary::default(),
        &BoltLibrary::default(),
        None,
    )
    .ok()?;
    Some((model, file))
}

/// Both readings on `model` the same, the generated duplicates too.
fn same_reading(model: &Model, file: &toml::Table) -> usize {
    let bolts = BoltLibrary::default();
    let (mut a, mut b) = (model.clone(), model.clone());
    read_connections(&mut a, file, &bolts).unwrap();
    read_connections_by_scan(&mut b, file, &bolts).unwrap();
    assert_eq!(a, b);
    a.members
        .iter()
        .flat_map(|m| m.design.ends.iter())
        .filter(|e| e.is_some())
        .count()
}

#[test]
fn the_index_reads_as_the_lists_do() {
    let mut g = Gen(0x2545_f491_4f6c_dd1d);
    let (mut read, mut ends, mut onto_kinds) = (0, 0, [0usize; 4]);
    for _ in 0..400 {
        let text = generated(&mut g);
        let Some((mut model, file)) = bare(&text) else {
            continue;
        };
        read += 1;
        ends += same_reading(&model, &file);
        let mut probe = model.clone();
        read_connections(&mut probe, &file, &BoltLibrary::default()).unwrap();
        for e in probe
            .members
            .iter()
            .flat_map(|m| m.design.ends.iter())
            .flatten()
        {
            match e.onto {
                Some(Onto::Member(_)) => onto_kinds[0] += 1,
                Some(Onto::Plate { .. }) if e.paired.is_some() => onto_kinds[1] += 1,
                Some(Onto::Plate { .. }) => onto_kinds[2] += 1,
                Some(Onto::Splice { .. } | Onto::Other(_)) => onto_kinds[3] += 1,
                _ => {}
            }
        }
        // What a file cannot hold but the lists may: a member's name
        // twice (the first counts, here with its ends the other way and
        // first), a joint's name twice.
        if let Some(m) = model.members.get(1).cloned() {
            let mut d = m.clone();
            std::mem::swap(&mut d.i, &mut d.j);
            d.j = (d.j + 1) % model.nodes.len();
            model.members.insert(0, d);
            model.members.push(m);
        }
        if let Some(n) = model.nodes.get(2).cloned() {
            model.nodes.push(n);
        }
        ends += same_reading(&model, &file);
    }
    // The generated structures cover what is compared.
    assert!(read > 300, "{read} of 400 read");
    assert!(ends > 1000, "{ends} ends read");
    assert!(
        onto_kinds.iter().all(|&n| n > 20),
        "onto member, paired plate, plate, splice or other: {onto_kinds:?}"
    );
}

/// The grade typed at an end (2026-12-26; before, never read): read where
/// the library gives none; the library's kept where both do, said where
/// they differ; not read, said, where the strength would be the member's
/// and the member's bolts name no grade.
#[test]
fn a_grade_typed_at_an_end_is_read() {
    let read = |member: &str, bolts: &str, library: &str| {
        let text = format!(
            "[[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\n\
             [[section]]\nid = \"s\"\nmaterial = \"steel\"\narea = \"10 cm2\"\n\
             iy = \"50 cm4\"\niz = \"50 cm4\"\n\
             [[node]]\nid = \"A\"\npoint = [0, 0, 0]\nsupport = \"fixed\"\n\
             [[node]]\nid = \"B\"\npoint = [0, 0, 2]\n\
             [[member]]\nid = \"m\"\nnodes = [\"A\", \"B\"]\nsection = \"s\"\n\
             design = {{ {member} }}\n\
             [[connection]]\nmember = \"m\"\njoint = \"B\"\nbolts = {{ count = 1, {bolts} }}\n"
        );
        let library = if library.is_empty() {
            BoltLibrary::default()
        } else {
            BoltLibrary::parse(&format!(
                "format = \"ohl-bolts\"\nversion = 1\n[[bolt]]\nid = \"L\"\n\
                 diameter = \"16 mm\"\n{library}"
            ))
            .unwrap()
        };
        let m = Model::from_structure_type_with_joint_details(
            &text,
            &SectionLibrary::default(),
            &library,
            None,
        )
        .unwrap();
        let e = m.members[0].design.ends[1].clone().unwrap();
        (e.bolts.unwrap().grade.map(|g| g.name()), e.notes)
    };
    let graded = "bolts = { diameter = \"16 mm\", count = 2, ultimate = \"800 MPa\", \
                  grade = \"8.8\" }";
    let plain = "bolts = { diameter = \"16 mm\", count = 2, ultimate = \"800 MPa\" }";
    let typed = "diameter = \"20 mm\", grade = \"5.6\"";
    let some = |g: &str| Some(g.to_owned());
    assert_eq!(read(graded, typed, ""), (some("5.6"), vec![]));
    assert_eq!(read("", typed, ""), (some("5.6"), vec![]));
    // The member's strength without a grade: not read, said.
    let (g, notes) = read(plain, typed, "");
    assert_eq!(g, None);
    assert!(notes[0].ends_with("the typed grade not used"), "{notes:?}");
    // A library bolt with a strength and no grade: the typed one.
    let own = "ultimate = \"1000 MPa\"\n";
    let bolt = "bolt = \"L\", grade = \"10.9\"";
    assert_eq!(read(plain, bolt, own), (some("10.9"), vec![]));
    // Both: the library's; said where they differ.
    let own = "grade = \"10.9\"\nultimate = \"1000 MPa\"\n";
    assert_eq!(read(plain, bolt, own), (some("10.9"), vec![]));
    let (g, notes) = read(plain, "bolt = \"L\", grade = \"8.8\"", own);
    assert_eq!(g, some("10.9"));
    assert_eq!(notes, ["bolts: grade 8.8 typed, the library's 10.9 kept"]);
    // No grade of two numbers: said.
    let (g, notes) = read(graded, "diameter = \"16 mm\", grade = \"A394\"", "");
    assert_eq!(g, None);
    assert!(notes[0].contains("not two numbers as 8.8"), "{notes:?}");
}

#[test]
fn the_index_reads_as_the_lists_do_on_the_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files = Vec::new();
    let mut dirs = vec![root];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "ohls") {
                files.push(p);
            }
        }
    }
    files.sort();
    assert!(!files.is_empty());
    let mut read = 0;
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        if let Some((model, file)) = bare(&text) {
            same_reading(&model, &file);
            read += 1;
        }
    }
    assert!(read > 0);
}

/// The connections read as they were before the index (2026-12-06),
/// going through the lists for every connection — kept here to compare
/// with.
fn read_connections_by_scan(
    model: &mut Model,
    file: &toml::Table,
    bolts: &BoltLibrary,
) -> Result<(), String> {
    let list = |key: &str| {
        file.get(key)
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let plates: Vec<TypePlate> = list("plate")
        .into_iter()
        .map(|v| {
            v.try_into()
                .map_err(|e: toml::de::Error| format!("plate: {e}"))
        })
        .collect::<Result<_, _>>()?;
    let splices: Vec<TypeSplice> = list("splice")
        .into_iter()
        .map(|v| {
            v.try_into()
                .map_err(|e: toml::de::Error| format!("splice: {e}"))
        })
        .collect::<Result<_, _>>()?;
    for v in list("connection") {
        let c: TypeConnection = v
            .try_into()
            .map_err(|e: toml::de::Error| format!("connection: {e}"))?;
        let Some(idx) = model.members.iter().position(|m| m.id == c.member) else {
            continue;
        };
        let Some(node) = model.nodes.iter().position(|n| n.id == c.joint) else {
            continue;
        };
        let m = &model.members[idx];
        let end = if m.i == node {
            0
        } else if m.j == node {
            1
        } else {
            continue;
        };
        let mut e = EndDesign {
            kind: c.kind,
            leg: c.leg.map(connected_leg),
            holes: holes_of(&c),
            gauges: c.gauges.iter().map(|g| g.si()).collect(),
            edge_distance: c.edge_distance.map(|l| l.si()),
            rolled_edge: c.rolled_edge,
            end_distance: c.end_distance.map(|l| l.si()),
            pitch: c.pitch.map(|l| l.si()),
            eccentric: c.eccentric,
            restrained: c.restrained,
            shift: c.shift.map(|l| l.si()).filter(|s| *s != 0.0),
            face: c.face,
            ..EndDesign::default()
        };
        e.onto = c.onto.as_ref().map(|o| {
            let member = model.members.iter().position(|x| {
                &x.id == o && (model.nodes[x.i].id == c.joint || model.nodes[x.j].id == c.joint)
            });
            match member {
                Some(k) => Onto::Member(k),
                None => match plates.iter().find(|p| &p.id == o && p.joint == c.joint) {
                    Some(p) => Onto::Plate {
                        id: p.id.clone(),
                        thickness: p.thickness.si(),
                    },
                    None => match splices.iter().find(|s| &s.id == o && s.joint == c.joint) {
                        Some(s) => splice_onto(s, c.leg),
                        None => Onto::Other(o.clone()),
                    },
                },
            }
        });
        if let Some(Onto::Plate { id, .. }) = &e.onto {
            e.paired = plates
                .iter()
                .find(|p| {
                    p.joint == c.joint
                        && p.paired
                            .as_ref()
                            .is_some_and(|q| q.member == c.member && &q.plate == id)
                })
                .filter(|_| c.leg != Some(BoltedLeg::Both))
                .map(|p| Paired {
                    id: p.id.clone(),
                    thickness: p.thickness.si(),
                    held: p.paired.as_ref().is_some_and(|q| q.held()),
                });
        }
        let gap = match model.members[idx].section {
            k if k < model.sections.len() => match model.sections[k].profile.as_ref() {
                Some(p) => match p.shape {
                    ohl_sections::Shape::DoubleAngle { gap, .. } => Some(gap),
                    _ => None,
                },
                None => None,
            },
            _ => None,
        };
        e.planes = worked_planes(
            e.onto.as_ref(),
            c.face,
            Through {
                paired: e.paired.as_ref(),
                gap,
                both_legs: c.leg == Some(BoltedLeg::Both),
            },
        );
        if let Some(b) = &c.bolts {
            let lib = b.bolt.as_deref().and_then(|id| bolts.get(id));
            if let (Some(id), None) = (&b.bolt, lib) {
                e.notes.push(format!("bolt {id}: in no bolt library"));
            }
            // The grade as the index's reading takes it (2026-12-26; the
            // members here have no design data of their own).
            let typed = b.grade.as_deref().and_then(crate::design::Grade::parse);
            if let (Some(t), None) = (&b.grade, typed) {
                e.notes.push(format!(
                    "bolts: grade {t} typed, not two numbers as 8.8: not used by the checks"
                ));
            }
            e.bolt = b.bolt.clone();
            e.bolts = Some(EndBolts {
                count: b.count,
                diameter: b.diameter.or(lib.map(|l| l.diameter)).map(|l| l.si()),
                hole: b.hole.or(lib.and_then(|l| l.hole)).map(|l| l.si()),
                shear_planes: b.shear_planes,
                shear_capacity: lib.and_then(|l| l.shear_capacity).map(|f| f.si()),
                shear_capacity_shank: lib.and_then(|l| l.shear_capacity_shank).map(|f| f.si()),
                ultimate: lib.and_then(|l| l.ultimate).map(|s| s.si()),
                threads_in_shear: b.threads_in_shear,
                grade: lib
                    .and_then(|l| l.grade.as_deref())
                    .and_then(crate::design::Grade::parse)
                    .or(typed),
                tension_capacity: lib.and_then(|l| l.tension_capacity).map(|f| f.si()),
            });
        }
        model.members[idx].design.ends[end] = Some(e);
    }
    super::link_continuous(model);
    crate::offsets::from_shifts(model);
    Ok(())
}
