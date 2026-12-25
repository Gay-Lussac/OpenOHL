// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The moments at the attachment points in the exports (2026-12-25): the
//! invented frame `examples/exports/joint-moments.ohls` under
//! `joint-moments-loads.csv` — a point beside its joint, a fixed post
//! insulator, both at once — written as IFC4, SAF and CSV, each file read
//! back here on its own (joints, supports, members with their axes and
//! cross-sections, loads on the joints), solved as another program would
//! from what the file says, and its members compared with the structure's
//! own run.
//!
//! By hand, r × F of the offset plus the post's own moment, kN m:
//!
//! - `offset`, A at (0.4, 0, −0.5) m from T under (3, 2, −8) kN:
//!   (0·(−8) + 0.5·2, −0.5·3 + 0.4·8, 0.4·2 − 0·3) = (1.0, 1.7, 0.8);
//! - `post`, B on L: the post's (0.9, −1.2, 0.3);
//! - `offset and post`, C at (−0.3, 0, 0.2) m from L under (2, 1, −5) kN:
//!   (0·(−5) − 0.2·1, 0.2·2 − 0.3·5, −0.3·1 − 0·2) = (−0.2, −1.1, −0.3),
//!   with the post's (0.6, 0.5, −0.4): (0.4, −0.6, −0.7).
//!
//! The same files with the structure's own weight switched off
//! (`[analysis] self_weight = false`): no case has any, as in the run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ohl_sections::SectionLibrary;
use ohl_structure_export::{csv, ifc, saf, xlsx};
use ohl_structure_link::{CaseResult, CaseToRun, analyse_cases};
use ohl_structure_loads::LoadTable;
use ohl_structures::{LibraryItem, StructureType};
use ohl_structures_fe::{Loads, Model, NodalLoad, offsets::global_end_forces};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn library() -> SectionLibrary {
    SectionLibrary::load(&root().join("libraries/sections/example-sections.ohlsec")).unwrap()
}

fn sample() -> (String, LoadTable) {
    let dir = root().join("examples/exports");
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
    let table = LoadTable::from_csv(&read("joint-moments-loads.csv")).unwrap();
    (read("joint-moments.ohls"), table)
}

/// Per case: the joint loaded, its force (N) and its moment by hand (N·m).
const BY_HAND: [(&str, &str, [f64; 3], [f64; 3]); 3] = [
    (
        "offset",
        "T",
        [3000.0, 2000.0, -8000.0],
        [1000.0, 1700.0, 800.0],
    ),
    (
        "post",
        "L",
        [1000.0, -2000.0, -6000.0],
        [900.0, -1200.0, 300.0],
    ),
    (
        "offset and post",
        "L",
        [2000.0, 1000.0, -5000.0],
        [400.0, -600.0, -700.0],
    ),
];

/// A member as a file gives it.
struct FileMember {
    id: String,
    nodes: [String; 2],
    /// Its local z axis.
    z: [f64; 3],
    /// A, Iy, Iz, It, E, G, density (SI).
    values: [f64; 7],
}

/// The loads of a case as a file gives them.
#[derive(Default)]
struct FileCase {
    self_weight: f64,
    /// Per joint: force and moment (N, N·m).
    joints: BTreeMap<String, [f64; 6]>,
}

/// What another program has after reading a file.
#[derive(Default)]
struct FromFile {
    nodes: Vec<(String, [f64; 3])>,
    /// Joints held in every direction.
    fixed: Vec<String>,
    members: Vec<FileMember>,
    cases: BTreeMap<String, FileCase>,
}

impl FromFile {
    /// The frame solved with the case's loads on the joints and its
    /// self-weight: per member its end forces, structure axes; `moments`
    /// false: a program that drops them.
    fn solve(&self, case: &str, moments: bool) -> BTreeMap<String, [[f64; 6]; 2]> {
        use std::fmt::Write as _;
        let mut t = String::from(
            "format = \"ohl-structure-model\"\nversion = 7\n\
             [analysis]\nnonlinear = false\ncapacity = \"simple\"\n",
        );
        for (id, p) in &self.nodes {
            let held = if self.fixed.contains(id) {
                "support = \"fixed\"\n"
            } else {
                ""
            };
            let _ = write!(
                t,
                "[[node]]\nid = \"{id}\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\n{held}",
                p[0], p[1], p[2]
            );
        }
        for m in &self.members {
            let [a, iy, iz, it, e, g, density] = m.values;
            let at = |n: &str| self.nodes.iter().find(|(id, _)| id == n).unwrap().1;
            let (i, j) = (at(&m.nodes[0]), at(&m.nodes[1]));
            // y = z × x: the direction in the x–y plane the model asks for.
            let y = ohl_core::geometry::cross(m.z, [j[0] - i[0], j[1] - i[1], j[2] - i[2]]);
            let _ = write!(
                t,
                "[[material]]\nid = \"{id}\"\nelasticity = \"{e} Pa\"\n\
                 shear_modulus = \"{g} Pa\"\ndensity = \"{density} kg/m3\"\n\
                 [[section]]\nid = \"{id}\"\nmaterial = \"{id}\"\narea = \"{a} m2\"\n\
                 iy = \"{iy} m4\"\niz = \"{iz} m4\"\ntorsion = \"{it} m4\"\n\
                 [[member]]\nid = \"{id}\"\nnodes = [\"{}\", \"{}\"]\nsection = \"{id}\"\n\
                 kind = \"frame\"\nreference = [{:?}, {:?}, {:?}]\n",
                m.nodes[0],
                m.nodes[1],
                y[0],
                y[1],
                y[2],
                id = m.id,
            );
        }
        let model = Model::parse(&t).unwrap();
        let loads = &self.cases[case];
        let nodal = loads
            .joints
            .iter()
            .map(|(n, l)| NodalLoad {
                node: model.nodes.iter().position(|x| &x.id == n).unwrap(),
                force: [l[0], l[1], l[2]],
                moment: if moments {
                    [l[3], l[4], l[5]]
                } else {
                    [0.0; 3]
                },
            })
            .collect();
        let loads = Loads {
            nodal,
            self_weight: loads.self_weight,
            ..Default::default()
        };
        let budget = ohl_structures_fe::default_budget();
        let (s, _) = ohl_structures_fe::analyse(&model, &loads, 1.0, &budget).unwrap();
        (model.members.iter().enumerate())
            .map(|(k, m)| (m.id.clone(), global_end_forces(&model, k, &s.members[k])))
            .collect()
    }
}

/// The CSV tables, by their column names.
fn from_csv(tables: &[(&'static str, String)]) -> FromFile {
    let rows = |name: &str| -> Vec<BTreeMap<String, String>> {
        let text = &tables.iter().find(|(n, _)| *n == name).unwrap().1;
        let mut lines = text.lines().map(|l| l.split(',').map(str::to_owned));
        let head: Vec<String> = lines.next().unwrap().collect();
        lines
            .map(|l| head.iter().cloned().zip(l).collect())
            .collect()
    };
    let number = |r: &BTreeMap<String, String>, c: &str| -> f64 {
        r.get(c).map_or(0.0, |v| v.parse().unwrap())
    };
    let find = |rows: &[BTreeMap<String, String>], id: &str| {
        rows.iter().find(|r| r["id"] == id).unwrap().clone()
    };
    let (sections, materials) = (rows("sections.csv"), rows("materials.csv"));
    let mut out = FromFile {
        nodes: (rows("nodes.csv").iter())
            .map(|r| (r["id"].clone(), ["x_m", "y_m", "z_m"].map(|c| number(r, c))))
            .collect(),
        fixed: (rows("supports.csv").iter())
            .filter(|r| {
                ["x", "y", "z", "rx", "ry", "rz"]
                    .iter()
                    .all(|c| r[*c] == "1")
            })
            .map(|r| r["node"].clone())
            .collect(),
        members: (rows("members.csv").iter())
            .map(|r| {
                let s = find(&sections, &r["section"]);
                let m = find(&materials, &s["material"]);
                let of = |c| number(&s, c);
                FileMember {
                    id: r["id"].clone(),
                    nodes: [r["node_i"].clone(), r["node_j"].clone()],
                    z: ["z_x", "z_y", "z_z"].map(|c| number(r, c)),
                    values: [
                        of("area_m2"),
                        of("iy_m4"),
                        of("iz_m4"),
                        of("it_m4"),
                        number(&m, "elasticity_pa"),
                        number(&m, "shear_modulus_pa"),
                        number(&m, "density_kg_m3"),
                    ],
                }
            })
            .collect(),
        cases: (rows("load_cases.csv").iter())
            .map(|r| {
                let self_weight = number(r, "self_weight_factor");
                let case = FileCase {
                    self_weight,
                    ..Default::default()
                };
                (r["case"].clone(), case)
            })
            .collect(),
    };
    for r in rows("loads.csv") {
        assert_eq!((r["at"].as_str(), r["unit"].as_str()), ("node", "N"));
        let case = out.cases.get_mut(&r["case"]).unwrap();
        let sum = case.joints.entry(r["node"].clone()).or_default();
        for (s, c) in (sum.iter_mut()).zip(["fx", "fy", "fz", "mx_nm", "my_nm", "mz_nm"]) {
            *s += number(&r, c);
        }
    }
    out
}

/// The SAF workbook, by its sheets and column headers.
fn from_saf(book: &[xlsx::Sheet]) -> FromFile {
    // (A sheet not there: no rows.)
    let rows = |name: &str| -> Vec<BTreeMap<String, xlsx::Cell>> {
        let Some(s) = book.iter().find(|s| s.name == name) else {
            return Vec::new();
        };
        let head = s.header();
        (s.rows[1..].iter())
            .map(|r| head.iter().cloned().zip(r.iter().cloned()).collect())
            .collect()
    };
    let number = |r: &BTreeMap<String, xlsx::Cell>, c: &str| match r[c] {
        xlsx::Cell::Number(x) => x,
        ref other => panic!("{c}: {other:?}"),
    };
    let word = |r: &BTreeMap<String, xlsx::Cell>, c: &str| r[c].text();
    let find = |rows: &[BTreeMap<String, xlsx::Cell>], name: &str| {
        let row = rows.iter().find(|r| r["Name"].text() == name);
        row.unwrap().clone()
    };
    let sections = rows("StructuralCrossSection");
    let materials = rows("StructuralMaterial");
    let xyz = |r: &BTreeMap<String, xlsx::Cell>| {
        ["X", "Y", "Z"].map(|a| number(r, &format!("Coordinate {a} [m]")))
    };
    let mut out = FromFile {
        nodes: (rows("StructuralPointConnection").iter())
            .map(|r| (word(r, "Name"), xyz(r)))
            .collect(),
        fixed: (rows("StructuralPointSupport").iter())
            .filter(|r| {
                ["ux", "uy", "uz", "fix", "fiy", "fiz"]
                    .iter()
                    .all(|c| word(r, c) == "Rigid")
            })
            .map(|r| word(r, "Node"))
            .collect(),
        members: (rows("StructuralCurveMember").iter())
            .map(|r| {
                let s = find(&sections, &word(r, "Cross section"));
                let m = find(&materials, &word(&s, "Material"));
                let nodes = word(r, "Nodes");
                let (i, j) = nodes.split_once("; ").unwrap();
                assert_eq!(word(r, "LCS"), "z by vector");
                FileMember {
                    id: word(r, "Name"),
                    nodes: [i.to_owned(), j.to_owned()],
                    z: xyz(r),
                    values: [
                        number(&s, "A [m2]"),
                        number(&s, "Iy [m4]"),
                        number(&s, "Iz [m4]"),
                        number(&s, "It [m4]"),
                        number(&m, "E modulus [MPa]") * 1e6,
                        number(&m, "G modulus [MPa]") * 1e6,
                        number(&m, "Unit mass [kg/m3]"),
                    ],
                }
            })
            .collect(),
        cases: (rows("StructuralLoadCase").iter())
            .map(|r| {
                // The self-weight's factor is in the description only;
                // nothing said: none.
                let said = word(r, "Description");
                let factor = said.rsplit_once("self-weight × ");
                let case = FileCase {
                    self_weight: factor.map_or(0.0, |(_, f)| f.parse().unwrap()),
                    ..Default::default()
                };
                (word(r, "Name"), case)
            })
            .collect(),
    };
    for (sheet, value, axes, first) in [
        ("StructuralPointAction", "Value [kN]", ["X", "Y", "Z"], 0),
        (
            "StructuralPointMoment",
            "Value [kNm]",
            ["Mx", "My", "Mz"],
            3,
        ),
    ] {
        for r in rows(sheet) {
            assert_eq!(word(&r, "Force action"), "In node");
            assert_eq!(word(&r, "Coordinate system"), "Global");
            let axis = (axes.iter().position(|a| *a == word(&r, "Direction"))).unwrap();
            let case = out.cases.get_mut(&word(&r, "Load case")).unwrap();
            let sum = case.joints.entry(word(&r, "Reference node")).or_default();
            sum[first + axis] += number(&r, value) * 1000.0;
        }
    }
    out
}

/// A STEP file's entities: type and attributes, by number.
struct Step(BTreeMap<String, (String, Vec<String>)>);

impl Step {
    fn read(text: &str) -> Self {
        let line = |l: &str| {
            let (n, rest) = l.strip_suffix(';')?.split_once('=')?;
            let (kind, args) = rest.strip_suffix(')')?.split_once('(')?;
            n.starts_with('#')
                .then(|| (n.to_owned(), (kind.to_owned(), split(args))))
        };
        Self(text.lines().filter_map(line).collect())
    }

    fn at(&self, n: &str) -> &(String, Vec<String>) {
        &self.0[n]
    }

    fn of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a String, &'a Vec<String>)> {
        (self.0.iter()).filter_map(move |(n, (k, a))| (k == kind).then_some((n, a)))
    }

    /// The three numbers of the point or direction `n`.
    fn three(&self, n: &str) -> [f64; 3] {
        let v: Vec<f64> = (list(&self.at(n).1[0]).iter().map(|x| real(x))).collect();
        v.try_into().unwrap()
    }

    /// The value of property `name` in the property lists `sets`.
    fn property(&self, sets: &[&Vec<String>], name: &str) -> f64 {
        let found = (sets.iter().flat_map(|a| list(&a[2])))
            .map(|p| &self.at(&p).1)
            .find(|p| p[0] == format!("'{name}'"))
            .unwrap_or_else(|| panic!("{name}"));
        real(found[2].split_once('(').unwrap().1.trim_end_matches(')'))
    }
}

/// `text` at its commas outside quotes and brackets.
fn split(text: &str) -> Vec<String> {
    let (mut out, mut depth, mut quoted) = (vec![String::new()], 0, false);
    for c in text.chars() {
        match c {
            '\'' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        out.last_mut().unwrap().push(c);
    }
    out
}

fn list(text: &str) -> Vec<String> {
    split(text.strip_prefix('(').unwrap().strip_suffix(')').unwrap())
}

fn real(text: &str) -> f64 {
    text.parse().unwrap()
}

/// The IFC4 file's structural analysis model.
fn from_ifc(text: &str) -> FromFile {
    let f = Step::read(text);
    let name = |n: &str| f.at(n).1[2].trim_matches('\'').to_owned();
    // The item of a topology representation: its vertex or edge.
    let item = |shape: &str| -> String {
        let rep = &list(&f.at(shape).1[2])[0];
        list(&f.at(rep).1[3])[0].clone()
    };
    // Sections: the profile properties by profile, the material's by it.
    let sets = |kind: &'static str, on: &str| -> Vec<&Vec<String>> {
        f.of(kind).map(|(_, a)| a).filter(|a| a[3] == on).collect()
    };
    let section = |curve: &str| -> [f64; 7] {
        let (_, rel) = (f.of("IFCRELASSOCIATESMATERIAL"))
            .find(|(_, a)| list(&a[4]).iter().any(|c| c == curve))
            .unwrap();
        let set = &f.at(&rel[5]).1[0];
        let part = &f.at(&list(&f.at(set).1[2])[0]).1;
        let profile = sets("IFCPROFILEPROPERTIES", &part[3]);
        let material = sets("IFCMATERIALPROPERTIES", &part[2]);
        [
            f.property(&profile, "CrossSectionArea"),
            f.property(&profile, "SecondMomentLocalY"),
            f.property(&profile, "SecondMomentLocalZ"),
            f.property(&profile, "TorsionalConstantX"),
            f.property(&material, "YoungModulus"),
            f.property(&material, "ShearModulus"),
            f.property(&material, "MassDensity"),
        ]
    };
    let connections: Vec<_> = f.of("IFCSTRUCTURALPOINTCONNECTION").collect();
    let mut out = FromFile {
        nodes: (connections.iter())
            .map(|(n, a)| (name(n), f.three(&f.at(&item(&a[6])).1[0])))
            .collect(),
        fixed: (connections.iter())
            .filter(|(_, a)| a[7] != "$")
            .filter(|(_, a)| f.at(&a[7]).1[1..7].iter().all(|d| d == "IFCBOOLEAN(.T.)"))
            .map(|(n, _)| name(n))
            .collect(),
        members: (f.of("IFCSTRUCTURALCURVEMEMBER"))
            .map(|(n, a)| {
                assert_eq!(a[7], ".RIGID_JOINED_MEMBER.");
                // Its edge's vertices are those of its joints.
                let edge = &f.at(&item(&a[6])).1;
                let joint = |v: &String| {
                    let at = connections.iter().find(|(_, c)| item(&c[6]) == *v);
                    name(at.unwrap().0)
                };
                FileMember {
                    id: name(n),
                    nodes: [joint(&edge[0]), joint(&edge[1])],
                    z: f.three(&a[8]),
                    values: section(n),
                }
            })
            .collect(),
        cases: BTreeMap::new(),
    };
    for (n, a) in f.of("IFCSTRUCTURALLOADCASE") {
        let mut case = FileCase {
            self_weight: if a[10] == "$" {
                0.0
            } else {
                -real(&list(&a[10])[2])
            },
            ..Default::default()
        };
        let group = f.of("IFCRELASSIGNSTOGROUP").find(|(_, r)| r[6] == *n);
        for action in list(&group.unwrap().1[4]) {
            let (kind, a) = f.at(&action);
            assert_eq!(kind, "IFCSTRUCTURALPOINTACTION");
            assert_eq!(a[8], ".GLOBAL_COORDS.");
            let (_, on) = (f.of("IFCRELCONNECTSSTRUCTURALACTIVITY"))
                .find(|(_, r)| r[5] == action)
                .unwrap();
            let load = &f.at(&a[7]).1;
            let sum = case.joints.entry(name(&on[4])).or_default();
            for (s, v) in sum.iter_mut().zip(&load[1..7]) {
                *s += if v == "$" { 0.0 } else { real(v) };
            }
        }
        out.cases.insert(name(n), case);
    }
    out
}

/// The structure's own run of every case.
fn own_run(text: &str, table: &LoadTable) -> BTreeMap<String, CaseResult> {
    let structure = StructureType::parse(Path::new("joint-moments.ohls"), text).unwrap();
    let cases: Vec<CaseToRun> = (table.cases().iter())
        .map(|name| CaseToRun {
            name: (*name).to_owned(),
            strength: 1.0,
            self_weight: 1.0,
        })
        .collect();
    let budget = ohl_structures_fe::default_budget();
    analyse_cases(&structure, text, None, &library(), table, &cases, &budget)
        .unwrap()
        .into_iter()
        .map(|(name, r)| (name, r.unwrap()))
        .collect()
}

/// The structure in the three formats, each read back on its own.
fn written_and_read(s: &ohl_structure_link::ExportStructure) -> [(&'static str, FromFile); 3] {
    let book = xlsx::read(&saf::workbook(s).unwrap()).unwrap();
    let ifc = ifc::ifc(s, &Default::default()).unwrap();
    [
        ("IFC4", from_ifc(&ifc)),
        ("SAF", from_saf(&book)),
        ("CSV", from_csv(&csv::tables(s))),
    ]
}

#[test]
fn a_program_reading_the_moments_finds_the_run_s_members() {
    let (text, table) = sample();
    let run = own_run(&text, &table);
    let s = ohl_structure_export::structure(&text, &library(), &Default::default(), Some(&table))
        .unwrap();
    let files = written_and_read(&s);
    let mut unlike = Vec::new();
    for (format, file) in &files {
        assert_eq!((file.nodes.len(), file.members.len()), (5, 5), "{format}");
        assert_eq!(file.fixed, ["N0"], "{format}");
        for (case, joint, force, moment) in BY_HAND {
            // By hand: the members' ends at the joint take the force and
            // the moment put on it, in the run and from the file.
            let there = file.solve(case, true);
            let ours = &run[case];
            let mut sums = [[0.0; 6]; 2];
            for m in &ours.members {
                for (e, end) in m.ends.iter().enumerate() {
                    if ours.joints[*end].id == joint {
                        for k in 0..6 {
                            sums[0][k] += m.end_forces[e][k];
                            sums[1][k] += there[&m.id][e][k];
                        }
                    }
                }
            }
            for (who, sum) in ["the run", "the file"].iter().zip(sums) {
                for (k, by_hand) in force.iter().chain(&moment).enumerate() {
                    if (sum[k] - by_hand).abs() > 1e-3 {
                        unlike.push(format!(
                            "{format}, {case}: {who} has {:.1} at {joint}, by hand {by_hand} \
                             (component {k})",
                            sum[k]
                        ));
                    }
                }
            }
            // Every member's ends as the run's.
            for m in &ours.members {
                let theirs = there[&m.id];
                for (a, b) in m.end_forces.iter().flatten().zip(theirs.iter().flatten()) {
                    if (a - b).abs() > 1e-3 {
                        unlike.push(format!("{format}, {case}: {} {a:.1}, {b:.1}", m.id));
                    }
                }
            }
        }
    }
    assert!(unlike.is_empty(), "{}", unlike.join("\n"));
}

/// What a program that drops the moments finds (so what the exports gave
/// before): under `post` no bending at all at the bracket's end L, where by
/// hand there is √(0.9² + 1.2² + 0.3²) = 1.530 kN m; under `offset` less
/// than a third of the arm's at T.
#[test]
fn a_program_dropping_the_moments_bends_the_members_too_little() {
    let (text, table) = sample();
    let s = ohl_structure_export::structure(&text, &library(), &Default::default(), Some(&table))
        .unwrap();
    let file = from_csv(&csv::tables(&s));
    let second_end = |case: &str, member: &str| {
        [true, false].map(|moments| {
            let e = file.solve(case, moments)[member][1];
            (e[3] * e[3] + e[4] * e[4] + e[5] * e[5]).sqrt()
        })
    };
    let [with, without] = second_end("post", "bracket");
    assert!(
        (with - 1529.7).abs() < 0.1 && without < 1e-3,
        "{with} {without}"
    );
    let [with, without] = second_end("offset", "arm");
    assert!(without < with / 3.0, "{with} {without}");
}

/// `[analysis] self_weight = false`: the run gives no case any self-weight,
/// so the foot N0 carries the load alone, by hand 8 kN (`offset`, a case of
/// the load table without a recipe), 5 kN (`heavy`, whose recipe asks for
/// 1.35 times the self-weight) and 3 kN (`model`, the file's own
/// `[[load]]`). The files say the same, in every format (before
/// 2026-12-25 only `model` did: the others had the members' weight × 1.2
/// on top, `heavy` × 1.62).
#[test]
fn a_self_weight_switched_off_is_off_in_every_case_of_the_files() {
    let (text, sample_table) = sample();
    let text = text.replacen(
        "[analysis]\n",
        "[analysis]\nself_weight = false\ndead_load_factor = 1.2\n",
        1,
    ) + r#"
[[load]]
node = "T"
force = ["0 kN", "0 kN", "-3 kN"]

[[load_case]]
name = "heavy"
self_weight = 1.35

[[load_case.load]]
value = "5 kN"
direction = "down"
points = ["A"]
"#;
    let (mut table, _) = ohl_structure_export::own_load_table(&text, &library()).unwrap();
    (table.rows).extend(sample_table.rows.into_iter().filter(|r| r.case == "offset"));
    let run = own_run(&text, &table);
    let s = ohl_structure_export::structure(&text, &library(), &Default::default(), Some(&table))
        .unwrap();
    let mut unlike = Vec::new();
    for (format, file) in &written_and_read(&s) {
        assert_eq!(file.cases.len(), 3, "{format}");
        for (case, by_hand) in [("offset", 8000.0), ("heavy", 5000.0), ("model", 3000.0)] {
            let there = file.solve(case, true);
            let column = run[case].members.iter().find(|m| m.id == "column");
            let ours = column.unwrap().end_forces[0][2];
            assert!(
                (ours.abs() - by_hand).abs() < 1e-3,
                "{case}: the run {ours}"
            );
            let theirs = there["column"][0][2];
            if (theirs - ours).abs() > 1e-3 {
                unlike.push(format!("{format}, {case}: {ours:.1}, {theirs:.1}"));
            }
        }
    }
    assert!(unlike.is_empty(), "{}", unlike.join("\n"));
    // No factor, so no word on what is in it.
    assert!(
        !s.notes.iter().any(|n| n.contains("dead-load factor")),
        "{:?}",
        s.notes
    );
}
