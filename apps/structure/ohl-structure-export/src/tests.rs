// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ohl_sections::{SectionLibrary, Shape};
use ohl_structure_loads::{At, LoadRow, Source};

use super::*;
use crate::ifc::{IfcOptions, Schema};
use crate::xlsx::Cell;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn type_02() -> String {
    std::fs::read_to_string(root().join("examples/synthetic-line/Structures/type-02.ohls")).unwrap()
}

fn example_library() -> SectionLibrary {
    SectionLibrary::load(&root().join("libraries/sections/example-sections.ohlsec")).unwrap()
}

/// A small invented frame using every shape of the example library. Its
/// point P1 is written along member m-EA, as files before 2026-10-21 put
/// it: read with a joint P1 inserted there, m-EA split into m-EA (N0–P1)
/// and m-EA-2 (P1–N1).
const SHAPES: &str = r#"
format = "ohl-structure"
version = 2
id = "shapes"
name = "Every profile (invented)"
kind = "other"

[[point]]
label = "P1"
member = "m-EA"
at = 0.25

[[node]]
id = "N0"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N1"
point = ["0 m", "0 m", "5 m"]

[[node]]
id = "N2"
point = ["4 m", "0 m", "5 m"]
support = ["x", "y", "z"]
spring = [0, 0, 0, 0, 0, 2000]

[[node]]
id = "N3"
point = ["4 m", "3 m", "5 m"]

[[member]]
id = "m-EA"
nodes = ["N0", "N1"]
section = "EA-61x7"
kind = "frame"

[[member]]
id = "m-UA"
nodes = ["N1", "N2"]
section = "UA-83x52x6"
kind = "frame"
roll = "30 deg"

[[member]]
id = "m-CH"
nodes = ["N2", "N3"]
section = "CH-157"
kind = "frame"

[[member]]
id = "m-IS"
nodes = ["N0", "N2"]
section = "IS-213"
kind = "frame"
reference = [0, 1, 0]

[[member]]
id = "m-RHS"
nodes = ["N1", "N3"]
section = "RHS-121x79x5"

[[member]]
id = "m-CHS"
nodes = ["N0", "N3"]
section = "CHS-167x7"

[[member]]
id = "m-RB"
nodes = ["N3", "N1"]
section = "RB-23"
kind = "cable"
pretension = "1 kN"

[[member]]
id = "m-POLE"
nodes = ["N2", "N1"]
section = "POLE-12-430"
kind = "frame"

[[member]]
id = "m-GEN"
nodes = ["N0", "N3"]
section = "GEN-1"

[[load]]
node = "N3"
force = ["1 kN", "2 kN", "-3 kN"]

[[load_case]]
name = "along"
self_weight = 1.35

[[load_case.load]]
value = "4 kN"
direction = "x"
points = ["P1"]
"#;

fn shapes() -> ExportStructure {
    let library = example_library();
    let (mut table, recipes) = own_load_table(SHAPES, &library).unwrap();
    // A surface load's total on a member (as an evaluated row with areas).
    table.rows.push(LoadRow {
        case: "along".into(),
        load: None,
        at: At::Member,
        label: "m-IS".into(),
        force: [0.0, 0.0, 800.0],
        source: Source::Typed,
        evaluated: None,
        missing: None,
        note: String::new(),
        area: Some(1.0),
        moment: [0.0; 3],
    });
    ohl_structure_link::export_structure(SHAPES, &library, Some(&table), &recipes).unwrap()
}

/// The length factor is on the exported member's own length: m-EA, 5 m, cut
/// at a quarter by point P1, buckles over its 5 m still: 5/1.25 = 4 on the
/// short piece, 5/3.75 = 4/3 on the long one (before: 1 on both).
#[test]
fn a_piece_s_length_factor_is_the_whole_member_s_length() {
    let mut k: Vec<[f64; 2]> = (shapes().members.iter())
        .filter(|m| m.id.starts_with("m-EA"))
        .map(|m| [m.length, m.k])
        .collect();
    k.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_eq!(k.len(), 2);
    for (got, by_hand) in k.iter().flatten().zip([1.25, 4.0, 3.75, 4.0 / 3.0]) {
        assert!((got - by_hand).abs() < 1e-9, "{k:?}");
    }
}

/// Only bars meet type-02's joints: a moment at a point is left out there,
/// as the run leaves it out, and said, with its size and where, by hand 3
/// and 4 kN m square to each other: 5 kN m.
#[test]
fn a_moment_where_only_bars_meet_is_said_to_be_left_out() {
    let library = SectionLibrary::default();
    let (mut table, recipes) = own_load_table(&type_02(), &library).unwrap();
    let of = |t: &_| {
        ohl_structure_link::export_structure(&type_02(), &library, Some(t), &recipes).unwrap()
    };
    let said = |s: &ExportStructure| -> Vec<String> {
        (s.notes.iter())
            .filter(|n| n.contains("the moments at"))
            .cloned()
            .collect()
    };
    assert_eq!(said(&of(&table)), Vec::<String>::new());
    let row = (table.rows.iter_mut())
        .find(|r| r.case == "ice, unbalanced" && r.at == At::Point && r.missing.is_none())
        .expect("a load at a point");
    row.moment = [3000.0, 4000.0, 0.0];
    let label = row.label.clone();
    let s = of(&table);
    assert!((s.load_cases.iter().flat_map(|c| &c.loads)).all(|l| l.moment == [0.0; 3]));
    let said = said(&s);
    assert_eq!(said.len(), 1);
    assert!(
        said[0].starts_with("NOT ON THE SAFE SIDE")
            && said[0].contains(&format!("5.00 kN m at {label} in case ice, unbalanced")),
        "{said:?}"
    );
}

/// On a frame's joint the moment is in every format, in its own place: a
/// point 0.5 m under joint N3 (a frame member ends there) under 2 kN to
/// the right, r × F = (0, −0.5 · 2, 0) = (0, −1, 0) kN m, by hand. What is
/// in the file is not said to be missing; a moment typed in `[[load]]` is.
#[test]
fn a_moment_on_a_frame_s_joint_is_in_every_format() {
    let text = SHAPES.replace(
        "[[point]]\nlabel = \"P1\"",
        "[[point]]\nlabel = \"P2\"\nnode = \"N3\"\noffset = [\"0 m\", \"0 m\", \"-0.5 m\"]\n\n\
         [[point]]\nlabel = \"P1\"",
    ) + "\n[[load_case.load]]\nvalue = \"2 kN\"\ndirection = \"x\"\npoints = [\"P2\"]\n";
    let s = structure(&text, &example_library(), &Default::default(), None).unwrap();
    let loads = &s
        .load_cases
        .iter()
        .find(|c| c.name == "along")
        .unwrap()
        .loads;
    let at = loads.iter().find(|l| l.label == "P2").unwrap();
    assert_eq!(
        (at.force, at.moment),
        ([2000.0, 0.0, 0.0], [0.0, -1000.0, 0.0])
    );
    let has = |s: &ExportStructure, what: &str| s.notes.iter().any(|n| n.contains(what));
    assert!(has(&s, "1.00 kN m at P2 in case along"), "{:?}", s.notes);
    assert!(!has(&s, "NOT ON THE SAFE SIDE"), "{:?}", s.notes);
    let file = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    assert!(file.contains("IFCSTRUCTURALLOADSINGLEFORCE('P2',2000.0,0.0,0.0,0.0,-1000.0,0.0);"));
    assert!(file.contains("IFCSTRUCTURALLOADSINGLEFORCE('P1',4000.0,0.0,0.0,$,$,$);"));
    assert!(file.contains(".TORQUEUNIT."));
    parse_step(&file).check_attributes(Schema::Ifc4);
    let book = xlsx::read(&saf::workbook(&s).unwrap()).unwrap();
    let sheet = (book.iter().find(|x| x.name == "StructuralPointMoment")).expect("the moments");
    assert_eq!(sheet.header(), saf::columns::POINT_MOMENT);
    assert_eq!(sheet.rows.len(), 2);
    for (column, value) in [
        ("Name", Cell::from("M1")),
        ("Direction", "My".into()),
        ("Force action", "In node".into()),
        ("Reference node", "N3".into()),
        ("Value [kNm]", Cell::Number(-1.0)),
        ("Load case", "along".into()),
        ("Coordinate system", "Global".into()),
    ] {
        assert_eq!(sheet.get(1, column), Some(&value), "{column}");
    }
    let tables = csv::tables(&s);
    let csv = &tables.iter().find(|t| t.0 == "loads.csv").unwrap().1;
    assert!(
        csv.starts_with("case,label,at,node,member,position,fx,fy,fz,unit,mx_nm,my_nm,mz_nm\n")
    );
    assert!(
        csv.contains("along,P2,node,N3,,,2000,0,0,N,0,-1000,0\n"),
        "{csv}"
    );
    // Typed in [[load]]: the load table has no place for it.
    let typed = SHAPES.replace(
        "force = [\"1 kN\", \"2 kN\", \"-3 kN\"]",
        "force = [\"1 kN\", \"2 kN\", \"-3 kN\"]\nmoment = [\"1 kN m\", \"0 kN m\", \"0 kN m\"]",
    );
    let s = structure(&typed, &example_library(), &Default::default(), None).unwrap();
    assert!(
        has(&s, "NOT ON THE SAFE SIDE: the moments of 1 [[load]]"),
        "{:?}",
        s.notes
    );
}

/// A STEP file read back: entities by number, (type, attributes).
struct Parsed {
    header: String,
    entities: BTreeMap<usize, (String, Vec<String>)>,
}

/// The attributes of `args` at the top level (quotes and lists kept).
fn split_args(args: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth, mut quoted) = (Vec::new(), String::new(), 0, false);
    for c in args.chars() {
        match c {
            '\'' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out.push(cur);
    out
}

/// Structural check of a STEP file: header, numbering from 1 without
/// gaps, every reference to an entity of the file, balanced quotes.
fn parse_step(text: &str) -> Parsed {
    assert!(text.starts_with("ISO-10303-21;\nHEADER;\n"));
    assert!(text.ends_with("ENDSEC;\nEND-ISO-10303-21;\n"));
    let (header, data) = text.split_once("DATA;\n").unwrap();
    assert!(header.contains("FILE_DESCRIPTION(("));
    assert!(header.contains("FILE_NAME("));
    assert!(header.contains("FILE_SCHEMA(('IFC"));
    let data = data.strip_suffix("ENDSEC;\nEND-ISO-10303-21;\n").unwrap();
    let mut entities = BTreeMap::new();
    for (k, line) in data.lines().enumerate() {
        let (number, rest) = line.split_once('=').unwrap();
        let n: usize = number.strip_prefix('#').unwrap().parse().unwrap();
        assert_eq!(n, k + 1, "entities numbered in order: {line}");
        let rest = rest.strip_suffix(';').unwrap();
        let open = rest.find('(').unwrap();
        let kind = &rest[..open];
        assert!(
            kind.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        );
        let args = rest[open + 1..].strip_suffix(')').unwrap();
        assert_eq!(args.matches('\'').count() % 2, 0, "{line}");
        entities.insert(n, (kind.to_owned(), split_args(args)));
    }
    let count = entities.len();
    for (n, (_, args)) in &entities {
        for a in args {
            let mut quoted = false;
            for (i, c) in a.char_indices() {
                if c == '\'' {
                    quoted = !quoted;
                }
                if c == '#' && !quoted {
                    let digits: String = a[i + 1..]
                        .chars()
                        .take_while(char::is_ascii_digit)
                        .collect();
                    let r: usize = digits.parse().unwrap();
                    assert!(r >= 1 && r <= count, "#{n} refers to #{r}");
                    assert_ne!(r, *n);
                }
            }
        }
    }
    Parsed {
        header: header.to_owned(),
        entities,
    }
}

impl Parsed {
    fn count(&self, kind: &str) -> usize {
        self.entities.values().filter(|(k, _)| k == kind).count()
    }

    /// The entity `#n` a reference names.
    fn at(&self, r: &str) -> &(String, Vec<String>) {
        &self.entities[&r.trim_start_matches('#').parse::<usize>().unwrap()]
    }

    /// The coordinates of the point `#n`.
    fn coordinates(&self, r: &str) -> Vec<f64> {
        let (kind, a) = self.at(r);
        assert_eq!(kind, "IFCCARTESIANPOINT");
        a[0].trim_matches(|c| c == '(' || c == ')')
            .split(',')
            .map(|x| x.parse().unwrap())
            .collect()
    }

    fn of(&self, kind: &str) -> Vec<&Vec<String>> {
        self.entities
            .values()
            .filter(|(k, _)| k == kind)
            .map(|(_, a)| a)
            .collect()
    }

    /// Every entity has the number of attributes of its schema
    /// (`ADD2 TC1` / `TC1` EXPRESS, inherited ones included); GlobalIds
    /// unique.
    fn check_attributes(&self, schema: Schema) {
        let ifc4 = schema == Schema::Ifc4;
        let expected: BTreeMap<&str, usize> = [
            ("IFCCARTESIANPOINT", 1),
            ("IFCDIRECTION", 1),
            ("IFCAXIS2PLACEMENT3D", 3),
            ("IFCAXIS2PLACEMENT2D", 2),
            ("IFCGEOMETRICREPRESENTATIONCONTEXT", 6),
            ("IFCGEOMETRICREPRESENTATIONSUBCONTEXT", 10),
            ("IFCSIUNIT", 4),
            ("IFCDERIVEDUNITELEMENT", 2),
            ("IFCDERIVEDUNIT", 3),
            ("IFCUNITASSIGNMENT", 1),
            ("IFCPROJECT", 9),
            ("IFCLOCALPLACEMENT", 2),
            ("IFCSITE", 14),
            ("IFCBUILDING", 12),
            ("IFCBUILDINGSTOREY", 10),
            ("IFCRELAGGREGATES", 6),
            ("IFCMATERIAL", if ifc4 { 3 } else { 1 }),
            ("IFCPROPERTYSINGLEVALUE", 4),
            ("IFCMATERIALPROPERTIES", 4),
            ("IFCPROFILEPROPERTIES", 4),
            ("IFCLSHAPEPROFILEDEF", if ifc4 { 9 } else { 11 }),
            ("IFCUSHAPEPROFILEDEF", if ifc4 { 10 } else { 11 }),
            ("IFCISHAPEPROFILEDEF", if ifc4 { 10 } else { 8 }),
            ("IFCRECTANGLEHOLLOWPROFILEDEF", 8),
            ("IFCCIRCLEHOLLOWPROFILEDEF", 5),
            ("IFCCIRCLEPROFILEDEF", 4),
            ("IFCARBITRARYPROFILEDEFWITHVOIDS", 4),
            ("IFCPROFILEDEF", 2),
            ("IFCPOLYLINE", 1),
            ("IFCMATERIALPROFILE", 6),
            ("IFCMATERIALPROFILESET", 4),
            ("IFCMATERIALPROFILESETUSAGE", 3),
            ("IFCEXTRUDEDAREASOLID", 4),
            ("IFCSHAPEREPRESENTATION", 4),
            ("IFCTOPOLOGYREPRESENTATION", 4),
            ("IFCPRODUCTDEFINITIONSHAPE", 3),
            ("IFCMEMBER", if ifc4 { 9 } else { 8 }),
            ("IFCPROPERTYSET", 5),
            ("IFCRELDEFINESBYPROPERTIES", 6),
            ("IFCRELCONTAINEDINSPATIALSTRUCTURE", 6),
            ("IFCVERTEXPOINT", 1),
            ("IFCEDGE", 2),
            ("IFCBOUNDARYNODECONDITION", 7),
            ("IFCSTRUCTURALPOINTCONNECTION", 9),
            ("IFCSTRUCTURALCURVEMEMBER", 9),
            ("IFCRELCONNECTSSTRUCTURALMEMBER", 10),
            ("IFCRELASSIGNSTOPRODUCT", 7),
            ("IFCSTRUCTURALLOADCASE", 11),
            ("IFCSTRUCTURALLOADSINGLEFORCE", 7),
            ("IFCSTRUCTURALLOADLINEARFORCE", 7),
            ("IFCSTRUCTURALPOINTACTION", 10),
            ("IFCSTRUCTURALCURVEACTION", 12),
            ("IFCRELCONNECTSSTRUCTURALACTIVITY", 6),
            ("IFCRELASSIGNSTOGROUP", 7),
            ("IFCSTRUCTURALANALYSISMODEL", 10),
            ("IFCRELSERVICESBUILDINGS", 6),
            ("IFCRELASSOCIATESMATERIAL", 6),
            ("IFCPERSON", 8),
            ("IFCORGANIZATION", 5),
            ("IFCPERSONANDORGANIZATION", 3),
            ("IFCAPPLICATION", 4),
            ("IFCOWNERHISTORY", 8),
            ("IFCELEMENTASSEMBLY", 10),
            ("IFCMECHANICALFASTENER", if ifc4 { 11 } else { 10 }),
            ("IFCPLATE", if ifc4 { 9 } else { 8 }),
            ("IFCARBITRARYCLOSEDPROFILEDEF", 3),
        ]
        .into_iter()
        .collect();
        let rooted = [
            "IFCPROJECT",
            "IFCSITE",
            "IFCBUILDING",
            "IFCBUILDINGSTOREY",
            "IFCRELAGGREGATES",
            "IFCMEMBER",
            "IFCPROPERTYSET",
            "IFCRELDEFINESBYPROPERTIES",
            "IFCRELCONTAINEDINSPATIALSTRUCTURE",
            "IFCSTRUCTURALPOINTCONNECTION",
            "IFCSTRUCTURALCURVEMEMBER",
            "IFCRELCONNECTSSTRUCTURALMEMBER",
            "IFCRELASSIGNSTOPRODUCT",
            "IFCSTRUCTURALLOADCASE",
            "IFCSTRUCTURALPOINTACTION",
            "IFCSTRUCTURALCURVEACTION",
            "IFCRELCONNECTSSTRUCTURALACTIVITY",
            "IFCRELASSIGNSTOGROUP",
            "IFCSTRUCTURALANALYSISMODEL",
            "IFCRELSERVICESBUILDINGS",
            "IFCRELASSOCIATESMATERIAL",
            "IFCELEMENTASSEMBLY",
            "IFCMECHANICALFASTENER",
            "IFCPLATE",
        ];
        let mut ids = BTreeSet::new();
        for (n, (kind, args)) in &self.entities {
            let want = expected
                .get(kind.as_str())
                .unwrap_or_else(|| panic!("#{n}: {kind} not expected"));
            assert_eq!(args.len(), *want, "#{n} {kind}({})", args.join(","));
            if rooted.contains(&kind.as_str()) {
                let g = &args[0];
                assert_eq!(g.len(), 24, "#{n} GlobalId {g}");
                assert!(ids.insert(g.clone()), "#{n}: GlobalId {g} twice");
                if !ifc4 {
                    assert!(
                        args[1].starts_with('#'),
                        "#{n}: IFC2x3 needs an owner history"
                    );
                }
            }
        }
    }
}

#[test]
fn type_02_as_export_data() {
    let s = structure(
        &type_02(),
        &SectionLibrary::default(),
        &Default::default(),
        None,
    )
    .unwrap();
    assert_eq!(s.id, "type-02");
    assert_eq!(s.nodes.len(), 46);
    assert_eq!(s.members.len(), 178);
    assert_eq!(s.sections.len(), 3);
    assert_eq!(s.materials.len(), 1);
    assert_eq!(s.materials[0].id, "steel");
    assert_eq!(material_kind(&s.materials[0]), "Steel");
    assert_eq!(s.nodes.iter().filter(|n| n.is_support()).count(), 4);
    assert!(s.sections.iter().all(|x| x.shape.is_none()));
    let names: Vec<&str> = s.load_cases.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "wind",
            "ice, unbalanced",
            "body wind",
            "high wind, from the left",
            "model"
        ]
    );
    let model = &s.load_cases[4];
    assert_eq!(model.loads.len(), 2);
    assert_eq!(model.loads[0].force, [4000.0, 0.0, -9000.0]);
    assert!(matches!(model.loads[0].place, LoadPlace::Node(_)));
    // 2 kN ahead at set 1 (point A1, on joint A1).
    let ice = &s.load_cases[1];
    assert_eq!(ice.loads.len(), 1);
    assert_eq!(ice.loads[0].force, [0.0, 2000.0, 0.0]);
    // Its own factor 1 × the structure's dead-load factor 1.2, as the run
    // weighs it: 1.2 × the steel.
    assert_eq!(ice.self_weight, 1.2);
    assert!(
        s.notes
            .iter()
            .any(|n| n.contains("dead-load factor in it, \u{d7} 1.2000")),
        "{:?}",
        s.notes
    );
    // The line's values and the members' areas are missing on their own.
    assert!(s.notes.iter().any(|n| n.contains("without a value")));
    // Local axes are unit and orthogonal.
    for m in &s.members {
        let [x, y, z] = m.axes;
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        for (a, b) in [(x, y), (y, z), (x, z)] {
            assert!(dot(a, b).abs() < 1e-12);
        }
        assert!((dot(z, z) - 1.0).abs() < 1e-12);
    }
}

#[test]
fn ifc4_of_type_02() {
    let s = structure(
        &type_02(),
        &SectionLibrary::default(),
        &Default::default(),
        None,
    )
    .unwrap();
    let text = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    let p = parse_step(&text);
    assert!(p.header.contains("FILE_SCHEMA(('IFC4'))"));
    assert!(p.header.contains("StructuralAnalysisView"));
    p.check_attributes(Schema::Ifc4);
    assert_eq!(p.count("IFCPROJECT"), 1);
    assert_eq!(p.count("IFCMEMBER"), 178);
    assert_eq!(p.count("IFCSTRUCTURALCURVEMEMBER"), 178);
    assert_eq!(p.count("IFCSTRUCTURALPOINTCONNECTION"), 46);
    assert_eq!(p.count("IFCBOUNDARYNODECONDITION"), 4);
    assert_eq!(p.count("IFCRELCONNECTSSTRUCTURALMEMBER"), 2 * 178);
    assert_eq!(p.count("IFCSTRUCTURALANALYSISMODEL"), 1);
    assert_eq!(p.count("IFCSTRUCTURALLOADCASE"), 5);
    assert_eq!(p.count("IFCSTRUCTURALPOINTACTION"), 4);
    // [[section]] tables: profiles by name only, no solids.
    assert_eq!(p.count("IFCPROFILEDEF"), 3);
    assert_eq!(p.count("IFCEXTRUDEDAREASOLID"), 0);
    assert_eq!(p.count("IFCMATERIALPROFILESETUSAGE"), 3);
    // Pinned feet: translations held, rotations free.
    for c in p.of("IFCBOUNDARYNODECONDITION") {
        assert_eq!(c[1..4], ["IFCBOOLEAN(.T.)"; 3]);
        assert_eq!(c[4..7], ["IFCBOOLEAN(.F.)"; 3]);
    }
    // Truss members.
    assert!(
        p.of("IFCSTRUCTURALCURVEMEMBER")
            .iter()
            .all(|a| a[7] == ".PIN_JOINED_MEMBER.")
    );
    // Self-weight with every case, down: factor 1, the high wind's 1.2
    // (its loads on the structure itself), × the dead-load factor 1.2.
    let weights: Vec<String> = p
        .of("IFCSTRUCTURALLOADCASE")
        .iter()
        .map(|c| c[10].clone())
        .collect();
    assert_eq!(
        weights,
        [
            "(0.,0.,-1.2)",
            "(0.,0.,-1.2)",
            "(0.,0.,-1.2)",
            "(0.,0.,-1.44)",
            "(0.,0.,-1.2)"
        ]
    );
}

#[test]
fn ifc_members_and_ifc2x3() {
    let s = shapes();
    let members = ifc::ifc(
        &s,
        &IfcOptions {
            analysis: false,
            ..Default::default()
        },
    )
    .unwrap();
    let p = parse_step(&members);
    assert!(p.header.contains("ReferenceView_V1.2"));
    p.check_attributes(Schema::Ifc4);
    assert_eq!(p.count("IFCSTRUCTURALCURVEMEMBER"), 0);
    assert_eq!(p.count("IFCMEMBER"), 10);
    let old = ifc::ifc(
        &s,
        &IfcOptions {
            schema: Schema::Ifc2x3,
            analysis: false,
            ..Default::default()
        },
    )
    .unwrap();
    let p = parse_step(&old);
    assert!(p.header.contains("FILE_SCHEMA(('IFC2X3'))"));
    assert!(p.header.contains("CoordinationView_V2.0"));
    p.check_attributes(Schema::Ifc2x3);
    assert_eq!(p.count("IFCMEMBER"), 10);
    assert_eq!(p.count("IFCBUILDINGSTOREY"), 1);
    // IfcPerson WR1: a family or a given name (IfcOpenShell's rule check).
    let person = &p.of("IFCPERSON")[0];
    assert!(person[1] != "$" || person[2] != "$", "{person:?}");
    // Every profile with geometry is a solid; "general" has none.
    assert_eq!(p.count("IFCEXTRUDEDAREASOLID"), 9);
    assert_eq!(p.count("IFCPROFILEDEF"), 0);
    assert!(
        ifc::ifc(
            &s,
            &IfcOptions {
                schema: Schema::Ifc2x3,
                ..Default::default()
            }
        )
        .is_err()
    );
}

#[test]
fn profiles_per_shape() {
    let s = shapes();
    let entity = |id: &str| {
        s.sections
            .iter()
            .find(|x| x.id == id)
            .and_then(|x| x.shape.as_ref())
            .and_then(ifc::profile_entity)
    };
    assert_eq!(entity("EA-61x7"), Some("IFCLSHAPEPROFILEDEF"));
    assert_eq!(entity("UA-83x52x6"), Some("IFCLSHAPEPROFILEDEF"));
    assert_eq!(entity("CH-157"), Some("IFCUSHAPEPROFILEDEF"));
    assert_eq!(entity("IS-213"), Some("IFCISHAPEPROFILEDEF"));
    assert_eq!(entity("RHS-121x79x5"), Some("IFCRECTANGLEHOLLOWPROFILEDEF"));
    assert_eq!(entity("CHS-167x7"), Some("IFCCIRCLEHOLLOWPROFILEDEF"));
    assert_eq!(entity("RB-23"), Some("IFCCIRCLEPROFILEDEF"));
    assert_eq!(
        entity("POLE-12-430"),
        Some("IFCARBITRARYPROFILEDEFWITHVOIDS")
    );
    assert_eq!(entity("GEN-1"), None);

    let text = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    let p = parse_step(&text);
    p.check_attributes(Schema::Ifc4);
    for kind in [
        "IFCUSHAPEPROFILEDEF",
        "IFCISHAPEPROFILEDEF",
        "IFCRECTANGLEHOLLOWPROFILEDEF",
        "IFCCIRCLEHOLLOWPROFILEDEF",
        "IFCCIRCLEPROFILEDEF",
        "IFCARBITRARYPROFILEDEFWITHVOIDS",
        "IFCPROFILEDEF",
    ] {
        assert_eq!(p.count(kind), 1, "{kind}");
    }
    assert_eq!(p.count("IFCLSHAPEPROFILEDEF"), 2);
    assert_eq!(p.count("IFCEXTRUDEDAREASOLID"), 9);
    // The equal angle: 61 × 61 × 7, root radius 8 mm; its centroid on the
    // axis (the position moves the box centre off it).
    let l = p
        .of("IFCLSHAPEPROFILEDEF")
        .into_iter()
        .find(|a| a[1] == "'EA-61x7'")
        .unwrap();
    assert_eq!(l[3..6], ["0.061", "0.061", "0.007"]);
    assert_eq!(l[6], "0.008");
    let ea = s.sections.iter().find(|x| x.id == "EA-61x7").unwrap();
    assert!(ea.centroid[0] < 0.0 && (ea.centroid[0] - ea.centroid[1]).abs() < 1e-12);
    // I section: width first.
    let i = p.of("IFCISHAPEPROFILEDEF")[0].clone();
    let Shape::ISection { h, b, .. } = s
        .sections
        .iter()
        .find(|x| x.id == "IS-213")
        .unwrap()
        .shape
        .clone()
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(i[3], step::real(b));
    assert_eq!(i[4], step::real(h));
    // Supports: fixed foot; the hinge with a rotational spring about z.
    let conds = p.of("IFCBOUNDARYNODECONDITION");
    assert_eq!(conds.len(), 2);
    assert!(conds.iter().any(|c| c[1..7] == ["IFCBOOLEAN(.T.)"; 6]));
    assert!(
        conds
            .iter()
            .any(|c| c[6] == "IFCROTATIONALSTIFFNESSMEASURE(2000.0)" && c[4] == "IFCBOOLEAN(.F.)")
    );
    // Loads: N3 (model), P1 along m-EA, the uniform load on m-IS.
    assert_eq!(p.count("IFCSTRUCTURALPOINTACTION"), 2);
    assert_eq!(p.count("IFCSTRUCTURALCURVEACTION"), 1);
    let line = p.of("IFCSTRUCTURALLOADLINEARFORCE")[0].clone();
    let len = s.members.iter().find(|m| m.id == "m-IS").unwrap().length;
    assert_eq!(line[3], step::real(-800.0 / len));
    // The case's own self-weight factor.
    assert!(
        p.of("IFCSTRUCTURALLOADCASE")
            .iter()
            .any(|c| c[2] == "'along'" && c[10] == "(0.,0.,-1.35)")
    );
    // Frame, truss and cable members.
    let kinds: BTreeSet<&str> = p
        .of("IFCSTRUCTURALCURVEMEMBER")
        .iter()
        .map(|a| a[7].as_str())
        .collect();
    assert_eq!(
        kinds,
        BTreeSet::from([".CABLE.", ".PIN_JOINED_MEMBER.", ".RIGID_JOINED_MEMBER."])
    );
}

#[test]
fn member_axes_follow_the_model() {
    let s = shapes();
    let m = |id: &str| s.members.iter().find(|m| m.id == id).unwrap();
    // Vertical: reference global x; y ⟂ x in the x–z plane.
    let ea = m("m-EA");
    assert_eq!(ea.axes[0], [0.0, 0.0, 1.0]);
    assert!((ea.axes[1][0] - 1.0).abs() < 1e-12);
    // Horizontal along x, rolled 30°: y from global z towards local z.
    let ua = m("m-UA");
    let r = 30f64.to_radians();
    assert!((ua.axes[1][2] - r.cos()).abs() < 1e-12);
    // Reference [0, 1, 0]: y in the x–y plane.
    let is = m("m-IS");
    assert!(is.axes[1][2].abs() < 1e-12);
    assert_eq!(m("m-RB").kind, ExportKind::Cable);
    assert_eq!(m("m-RB").pretension, 1000.0);
}

#[test]
fn saf_sheets_and_round_trip() {
    let s = structure(
        &type_02(),
        &SectionLibrary::default(),
        &Default::default(),
        None,
    )
    .unwrap();
    let bytes = saf::workbook(&s).unwrap();
    let back = xlsx::read(&bytes).unwrap();
    let names: Vec<&str> = back.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Project",
            "Model",
            "StructuralMaterial",
            "StructuralCrossSection",
            "CompositeShapeDef",
            "StructuralPointConnection",
            "StructuralCurveMember",
            "StructuralPointSupport",
            "StructuralLoadGroup",
            "StructuralLoadCase",
            "StructuralPointAction",
        ]
    );
    let sheet = |n: &str| back.iter().find(|x| x.name == n).unwrap();
    for (n, cols) in [
        ("StructuralMaterial", saf::columns::MATERIAL),
        ("StructuralCrossSection", saf::columns::CROSS_SECTION),
        ("CompositeShapeDef", saf::columns::COMPOSITE_SHAPE),
        ("StructuralPointConnection", saf::columns::POINT_CONNECTION),
        ("StructuralCurveMember", saf::columns::CURVE_MEMBER),
        ("StructuralPointSupport", saf::columns::POINT_SUPPORT),
        ("StructuralLoadGroup", saf::columns::LOAD_GROUP),
        ("StructuralLoadCase", saf::columns::LOAD_CASE),
        ("StructuralPointAction", saf::columns::POINT_ACTION),
    ] {
        assert_eq!(sheet(n).header(), cols, "{n}");
    }
    let rows = |n: &str| sheet(n).rows.len() - 1;
    assert_eq!(rows("StructuralMaterial"), 1);
    assert_eq!(rows("StructuralCrossSection"), 3);
    assert_eq!(rows("CompositeShapeDef"), 3);
    assert_eq!(rows("StructuralPointConnection"), 46);
    assert_eq!(rows("StructuralCurveMember"), 178);
    assert_eq!(rows("StructuralPointSupport"), 4);
    assert_eq!(rows("StructuralLoadCase"), 5);
    // model: 2 × (x, z); ice: 1 × y; high wind: its point load, 1 × z.
    assert_eq!(rows("StructuralPointAction"), 6);
    let model = sheet("Model");
    let value = |k: &str| {
        model
            .rows
            .iter()
            .find(|r| r[0] == Cell::from(k))
            .map(|r| r[1].text())
    };
    assert_eq!(value("SAF Version").as_deref(), Some(saf::SAF_VERSION));
    assert_eq!(value("System of units").as_deref(), Some("Metric"));
    assert_eq!(
        value("Global coordinate system").as_deref(),
        Some("Z vertical")
    );
    let m = sheet("StructuralCurveMember");
    assert_eq!(m.get(1, "Nodes"), Some(&Cell::from("L0A; L1A")));
    assert_eq!(
        m.get(1, "Behaviour in analysis"),
        Some(&Cell::from("Axial force only"))
    );
    let sup = sheet("StructuralPointSupport");
    assert_eq!(sup.get(1, "Type"), Some(&Cell::from("Hinged")));
    assert_eq!(sup.get(1, "fix"), Some(&Cell::from("Free")));
    let mat = sheet("StructuralMaterial");
    assert_eq!(mat.get(1, "E modulus [MPa]"), Some(&Cell::Number(210000.0)));
    let f = sheet("StructuralPointAction");
    assert_eq!(f.get(1, "Value [kN]"), Some(&Cell::Number(2.0)));
    assert_eq!(f.get(1, "Direction"), Some(&Cell::from("Y")));
}

#[test]
fn saf_parametric_shapes() {
    let mut s = shapes();
    // A load at a place along a member (no attachment point gives one
    // since 2026-10-21: they are on joints), as the export model takes it.
    s.load_cases[0].loads.push(ExportLoad {
        label: "m-IS".into(),
        place: LoadPlace::OnMember {
            member: 3,
            at: 0.25,
        },
        force: [0.0, 0.0, -1000.0],
        moment: [0.0; 3],
    });
    let back = xlsx::read(&saf::workbook(&s).unwrap()).unwrap();
    let cs = back
        .iter()
        .find(|x| x.name == "StructuralCrossSection")
        .unwrap();
    let shape_of = |id: &str| {
        let r = (1..cs.rows.len())
            .find(|r| cs.get(*r, "Name") == Some(&Cell::from(id)))
            .unwrap();
        (
            cs.get(r, "Cross-section type").unwrap().text(),
            cs.get(r, "Shape").map(Cell::text).unwrap_or_default(),
            cs.get(r, "Parameters [mm]")
                .map(Cell::text)
                .unwrap_or_default(),
        )
    };
    assert_eq!(
        shape_of("EA-61x7"),
        (
            "Parametric".into(),
            "Angle".into(),
            "61; 61; 7; 8; 0".into()
        )
    );
    assert_eq!(shape_of("CHS-167x7").1, "Pipe");
    assert_eq!(shape_of("RB-23").1, "Circle");
    assert_eq!(shape_of("IS-213").1, "I rolled");
    assert_eq!(shape_of("CH-157").1, "Channel");
    assert_eq!(shape_of("RHS-121x79x5").1, "Tube");
    assert_eq!(shape_of("POLE-12-430").0, "General");
    let shapes = back.iter().find(|x| x.name == "CompositeShapeDef").unwrap();
    assert_eq!(shapes.rows.len(), 3);
    let pole = shapes.get(1, "Polygon contour 2").unwrap().text();
    assert_eq!(pole.split('|').count(), 12);
    // Two materials: steel and the alloy.
    let mats = back
        .iter()
        .find(|x| x.name == "StructuralMaterial")
        .unwrap();
    assert_eq!(mats.rows.len(), 3);
    assert_eq!(mats.get(2, "Type"), Some(&Cell::from("Aluminium")));
    // On-beam point load and uniform load.
    let pa = back
        .iter()
        .find(|x| x.name == "StructuralPointAction")
        .unwrap();
    assert!((1..pa.rows.len()).any(
        |r| pa.get(r, "Force action") == Some(&Cell::from("On beam"))
            && pa.get(r, "Position x [m]") == Some(&Cell::Number(0.25))
    ));
    let ca = back
        .iter()
        .find(|x| x.name == "StructuralCurveAction")
        .unwrap();
    assert_eq!(ca.header(), saf::columns::CURVE_ACTION);
    assert_eq!(ca.get(1, "Member"), Some(&Cell::from("m-IS")));
}

#[test]
fn csv_tables() {
    let s = shapes();
    let t = csv::tables(&s);
    let names: Vec<&str> = t.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        names,
        [
            "materials.csv",
            "sections.csv",
            "nodes.csv",
            "supports.csv",
            "members.csv",
            "load_cases.csv",
            "loads.csv"
        ]
    );
    let lines = |n: &str| t.iter().find(|(x, _)| *x == n).unwrap().1.lines().count() - 1;
    assert_eq!(lines("nodes.csv"), 5);
    assert_eq!(lines("members.csv"), 10);
    assert_eq!(lines("sections.csv"), 9);
    assert_eq!(lines("supports.csv"), 2);
    assert_eq!(lines("loads.csv"), 3);
    let members = &t.iter().find(|(x, _)| *x == "members.csv").unwrap().1;
    assert!(members.starts_with("id,node_i,node_j,section,kind,"));
    assert!(members.contains("m-RB,N3,N1,RB-23,cable,"));
}

#[test]
fn exports_are_deterministic() {
    let text = type_02();
    let a = structure(&text, &SectionLibrary::default(), &Default::default(), None).unwrap();
    let b = structure(&text, &SectionLibrary::default(), &Default::default(), None).unwrap();
    assert_eq!(a, b);
    let o = IfcOptions::default();
    assert_eq!(ifc::ifc(&a, &o).unwrap(), ifc::ifc(&b, &o).unwrap());
    assert_eq!(saf::workbook(&a).unwrap(), saf::workbook(&b).unwrap());
    assert_eq!(csv::tables(&a), csv::tables(&b));
    // GlobalIds follow the ids: the member m1 keeps its id when a joint
    // is renamed elsewhere.
    let renamed = text.replace("\"A2\"", "\"A2x\"");
    let c = structure(
        &renamed,
        &SectionLibrary::default(),
        &Default::default(),
        None,
    )
    .unwrap();
    let id_of = |t: &str| {
        let p = parse_step(t);
        p.of("IFCMEMBER")
            .into_iter()
            .find(|a| a[2] == "'m1'")
            .unwrap()[0]
            .clone()
    };
    assert_eq!(
        id_of(&ifc::ifc(&a, &o).unwrap()),
        id_of(&ifc::ifc(&c, &o).unwrap())
    );
}

#[test]
fn write_files() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-export-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = shapes();
    add_quantities(&mut s, SHAPES, &example_library(), &example_bolts());
    for f in Format::ALL {
        let out = match f.extension() {
            Some(e) => dir.join(format!("{}.{e}", f.as_str())),
            None => dir.join("csv"),
        };
        let written = write(&s, f, &out, 0).unwrap();
        assert!(written.iter().all(|p| p.exists()), "{f:?}");
        assert_eq!(Format::parse(f.as_str()), Some(f));
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(ifc::iso_time(0), "1970-01-01T00:00:00");
    assert_eq!(ifc::iso_time(1_760_659_200), "2025-10-17T00:00:00");
}

/// The report of a structure file on its own (its recipes without line
/// values, its `[[load]]`s as case `model`).
fn report_of(text: &str, dir: Option<&Path>) -> report::Report {
    let library = SectionLibrary::default();
    let (table, recipes) = own_load_table(text, &library).unwrap();
    report::from_text(&report::FromText {
        text,
        file: "type.ohls",
        dir,
        sections: &library,
        sections_from: "none",
        table: &table,
        recipes: &recipes,
        extension: None,
        case: None,
        incomplete: &[("wind".to_owned(), "S12 not solved".to_owned())],
        software: "OHL-Structure 9.9.9",
        date: Some("2026-10-19"),
    })
    .unwrap()
}

/// The report of the example lattice structure: one page without any
/// external resource, the warning, the version, every case, the members
/// by usage with their governing case, the reactions; the CSV one row
/// per case and member.
#[test]
fn the_structure_report_of_a_lattice_structure() {
    let text = type_02();
    let r = report_of(&text, None);
    let h = &r.html;
    assert!(h.starts_with("<!DOCTYPE html>"));
    for gone in [
        "http:", "https:", "<script", "<link", "<img", "src=", "@import", "url(",
    ] {
        assert!(!h.contains(gone), "{gone}");
    }
    for shown in [
        report::WARNING,
        "OHL-Structure 9.9.9",
        "2026-10-19",
        "Level</th><td>3 — full design",
        "none — as written",
        "<h2>Not covered by this run</h2>",
        "Foundation, stubs, base plates, anchor bolts",
        "<h2>Design basis</h2>",
        "member capacities: ",
        "<h2>Sections and materials</h2>",
        "<h2>Load cases</h2>",
        "<h2>Loads per point</h2>",
        "<td>point A1</td><td class=\"n\">0.00</td><td class=\"n\">2.00</td>",
        "M<sub>z</sub> kN·m",
        "The largest of each over the supports and cases",
        "<h2>Joints of the model</h2>",
        "ice, unbalanced",
        "<h2>Usage per check</h2>",
        "members (finite elements)",
        "<h2>Members — largest usage over the cases</h2>",
        "<h2>Reactions</h2>",
        "<h2>Notes and flags</h2>",
        "wind: not checked — S12 not solved",
    ] {
        assert!(h.contains(shown), "{shown}");
    }
    // The warning at the top and at the end.
    assert_eq!(h.matches(report::WARNING).count(), 2);
    // What is not covered comes before any result.
    let at = |s: &str| h.find(s).unwrap();
    assert!(at("Not covered by this run") < at("<h2>Usage per check</h2>"));
    // One member followed: its section and length beside its usage.
    use ohl_structures::LibraryItem as _;
    let t = ohl_structures::StructureType::parse(Path::new("t.ohls"), &text).unwrap();
    let m = &t.members[0];
    let p = |id: &str| {
        let n = t.nodes.iter().find(|n| n.id == *id).unwrap();
        n.point.map(|x| x.si())
    };
    let (a, b) = (p(&m.nodes[0]), p(&m.nodes[1]));
    let l = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    assert!(
        h.contains(&format!(
            "<tr><td>{}</td><td>{}</td><td class=\"n\">{l:.3}</td>",
            m.id,
            m.section.as_deref().unwrap()
        )),
        "{} {l:.3}",
        m.id
    );
    // Quotes are escaped.
    assert!(h.contains("the line&#39;s wind case"));
    assert!(!h.contains("Pole check"));
    let lines: Vec<&str> = r.csv.lines().collect();
    assert_eq!(lines[0], "case,member,axial_n,usage,governs,slack");
    let members = text.matches("[[member]]").count();
    assert_eq!(lines.len(), 1 + 5 * members);
    assert!(r.summary[0].starts_with("members: "), "{:?}", r.summary);
}

/// The report with plates (2026-11-04): the plates and welds checked per
/// case, their largest usage per part, in the usage per check and their
/// own table.
#[test]
fn the_structure_report_shows_the_plate_checks() {
    let text = format!(
        "{TOWER}{TOWER_JOINT}\n[[load]]\nnode = \"N2\"\nforce = [\"5 kN\", \"0 kN\", \"-20 kN\"]\n"
    );
    let library = example_library();
    let (table, recipes) = own_load_table(&text, &library).unwrap();
    let r = report::from_text(&report::FromText {
        text: &text,
        file: "type.ohls",
        dir: None,
        sections: &library,
        sections_from: "example",
        table: &table,
        recipes: &recipes,
        extension: None,
        case: None,
        incomplete: &[],
        software: "x",
        date: None,
    })
    .unwrap();
    for shown in [
        "joints: plates and welds, bolt groups</td>",
        "<h2>Plates and welds — largest usage over the cases</h2>",
        "D2&#39;s bolts",
        // The usage per joint (2026-11-19).
        "<h2>Joints — usage per joint, largest over the cases</h2>",
    ] {
        assert!(r.html.contains(shown), "{shown}");
    }
    // The governing check names its clause: bearing (4.4) or, since the
    // path towards the side edge is checked too (2026-11-08), block shear;
    // since 2026-11-18 a plate in compression as a strut by the column
    // curve (3.6, an assumption: said so) — D2 is compressed here.
    assert!(
        r.html.contains("ASCE 10-97 4.4")
            || r.html.contains("ASCE 10-97 Eq. 3.10-1")
            || r.html.contains("an assumption, on the safe side")
                && r.html.contains("(ASCE 10-97 3.6)"),
        "the clause {}",
        &r.html[r.html.find("Plates and welds — largest").unwrap_or(0)..]
    );
}

/// The report of the example pole structure with one case of its own:
/// the pole, its check per case and the governing case.
#[test]
fn the_structure_report_of_a_pole() {
    let dir = root().join("examples/synthetic-line/Structures");
    let text = std::fs::read_to_string(dir.join("type-05.ohls"))
        .unwrap()
        .replace("version = 2", "version = 3")
        + "\n[[load_case]]\nname = \"c1\"\n[[load_case.load]]\nvalue = \"5 kN\"\n\
           direction = \"x\"\npoints = [\"A1\"]\n";
    let r = report_of(&text, Some(&dir));
    for shown in ["<h2>Pole</h2>", "steel-pole-30m", "<h2>Pole check</h2>"] {
        assert!(r.html.contains(shown), "{shown}");
    }
    assert!(!r.html.contains("<h2>Reactions</h2>"));
    assert_eq!(r.csv.lines().count(), 1);
    assert!(
        r.summary[0].starts_with("pole: ") && r.summary[0].contains("in case c1"),
        "{:?}",
        r.summary
    );
    // An extension the structure does not have.
    let library = SectionLibrary::default();
    let (table, recipes) = own_load_table(&text, &library).unwrap();
    let e = report::from_text(&report::FromText {
        text: &text,
        file: "",
        dir: Some(&dir),
        sections: &library,
        sections_from: "none",
        table: &table,
        recipes: &recipes,
        extension: Some("+3"),
        case: None,
        incomplete: &[],
        software: "x",
        date: None,
    });
    assert!(e.unwrap_err().contains("+3"));
    assert_eq!(report::today().len(), 10);
}

/// The shapes frame with `m-RHS` a tension-only member that bends and
/// `m-GEN` a modelling member (not design-checked).
fn bending_and_unchecked() -> ExportStructure {
    let text = SHAPES
        .replace("version = 2", "version = 6")
        .replace(
            "section = \"RHS-121x79x5\"\n",
            "section = \"RHS-121x79x5\"\nkind = \"tension\"\nbending = true\n",
        )
        .replace(
            "section = \"GEN-1\"\n",
            "section = \"GEN-1\"\ncheck = false\n",
        );
    structure(&text, &example_library(), &Default::default(), None).unwrap()
}

#[test]
fn a_tension_member_keeps_its_bending() {
    let s = bending_and_unchecked();
    let m = |id: &str| s.members.iter().find(|m| m.id == id).unwrap();
    assert_eq!(m("m-RHS").kind, ExportKind::Tension);
    assert!(m("m-RHS").bending && m("m-RHS").is_frame() && m("m-RHS").check);
    assert!(!m("m-GEN").check && !m("m-GEN").bending && !m("m-GEN").is_frame());
    assert_eq!(member_note(m("m-RHS")), "tension only, bending");
    assert_eq!(member_note(m("m-GEN")), "not checked");
    assert_eq!(member_note(m("m-EA")), "");

    // IFC4 analysis view: a rigid-jointed analysis member with the note;
    // OHL_Member keeps the kind, Bending and Check where set.
    let text = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    let p = parse_step(&text);
    p.check_attributes(Schema::Ifc4);
    let curve = |id: &str| {
        p.of("IFCSTRUCTURALCURVEMEMBER")
            .into_iter()
            .find(|a| a[2] == format!("'{id}'"))
            .unwrap()
    };
    let rhs = curve("m-RHS");
    assert_eq!(rhs[3], "'tension only, bending'");
    assert_eq!(rhs[7], ".RIGID_JOINED_MEMBER.");
    let unchecked = curve("m-GEN");
    assert_eq!(unchecked[3], "'not checked'");
    assert_eq!(unchecked[7], ".PIN_JOINED_MEMBER.");
    assert_eq!(curve("m-EA")[3], "$");
    let props = p.of("IFCPROPERTYSINGLEVALUE");
    let named = |n: &str| {
        props
            .iter()
            .filter(|a| a[0] == format!("'{n}'"))
            .map(|a| a[2].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(named("Bending"), ["IFCBOOLEAN(.T.)"]);
    assert_eq!(named("Check"), ["IFCBOOLEAN(.F.)"]);
    assert!(named("Kind").contains(&"IFCLABEL('tension')".to_owned()));
    // The IfcMember's object type stays the kind.
    assert!(
        p.of("IFCMEMBER")
            .iter()
            .any(|a| a[2] == "'m-RHS'" && a[4] == "'tension'")
    );

    // IFC4 members only and IFC2x3: the same property values.
    for schema in [Schema::Ifc4, Schema::Ifc2x3] {
        let text = ifc::ifc(
            &s,
            &IfcOptions {
                schema,
                analysis: false,
                ..Default::default()
            },
        )
        .unwrap();
        let p = parse_step(&text);
        p.check_attributes(schema);
        let props = p.of("IFCPROPERTYSINGLEVALUE");
        let values: Vec<(&str, &str)> = props
            .iter()
            .map(|a| (a[0].as_str(), a[2].as_str()))
            .filter(|(n, _)| *n == "'Bending'" || *n == "'Check'")
            .collect();
        assert_eq!(
            values,
            [
                ("'Bending'", "IFCBOOLEAN(.T.)"),
                ("'Check'", "IFCBOOLEAN(.F.)")
            ],
            "{schema:?}"
        );
    }

    // SAF: a beam (Standard) with the tension-only behaviour in Layer.
    let back = xlsx::read(&saf::workbook(&s).unwrap()).unwrap();
    let cm = back
        .iter()
        .find(|x| x.name == "StructuralCurveMember")
        .unwrap();
    let row = |id: &str| {
        (1..cm.rows.len())
            .find(|r| cm.get(*r, "Name") == Some(&Cell::from(id)))
            .unwrap()
    };
    let r = row("m-RHS");
    assert_eq!(
        cm.get(r, "Behaviour in analysis"),
        Some(&Cell::from("Standard"))
    );
    assert_eq!(
        cm.get(r, "Layer"),
        Some(&Cell::from("OHL: tension only, bending"))
    );
    let r = row("m-GEN");
    assert_eq!(
        cm.get(r, "Behaviour in analysis"),
        Some(&Cell::from("Axial force only"))
    );
    assert_eq!(cm.get(r, "Layer"), Some(&Cell::from("OHL: not checked")));
    let r = row("m-EA");
    assert!(matches!(cm.get(r, "Layer"), None | Some(Cell::Empty)));

    // CSV: bending and check columns.
    let t = csv::tables(&s);
    let members = &t.iter().find(|(x, _)| *x == "members.csv").unwrap().1;
    assert!(members.starts_with("id,node_i,node_j,section,kind,bending,check,length_m,"));
    assert!(members.contains("\nm-RHS,N1,N3,RHS-121x79x5,tension,1,1,"));
    assert!(members.contains("\nm-GEN,N0,N3,GEN-1,truss,0,0,"));
    assert!(members.contains("\nm-EA,N0,P1,EA-61x7,frame,0,1,"));
    assert!(members.contains("\nm-EA-2,P1,N1,EA-61x7,frame,0,1,"));
}

/// The connections and plates (version 9) as two more tables, the values
/// as the file gives them; none in the file: no table.
#[test]
fn connections_and_plates_as_csv() {
    let text = format!(
        "{SHAPES}\n[[plate]]\nid = \"G1\"\njoint = \"N1\"\nthickness = \"10 mm\"\n\
         [[connection]]\nmember = \"m-EA\"\njoint = \"N1\"\nonto = \"G1\"\nleg = \"long\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\", grade = \"8.8\" }}\n\
         gauges = [\"30 mm\"]\npitch = \"50 mm\"\n"
    );
    let library = example_library();
    let s = structure(&text, &library, &Default::default(), None).unwrap();
    let t = csv::tables(&s);
    let get = |n: &str| t.iter().find(|(x, _)| *x == n).map(|x| x.1.clone());
    let c = get("connections.csv").unwrap();
    assert!(c.starts_with("member,joint,kind,onto,leg,bolts,bolt,bolt_diameter_m,"));
    assert!(
        c.contains("m-EA,N1,,G1,long,2,,0.016,,8.8,,,0.03,0.05,"),
        "{c}"
    );
    assert!(get("plates.csv").unwrap().contains("G1,N1,0.01,,"));
    assert!(get("connections.csv").is_some());
    // A plate welded to it (2026-11-04: a welded plate is several plates
    // welded together): its welded_to column.
    let welded = format!(
        "{text}[[plate]]\nid = \"G2\"\njoint = \"N1\"\nthickness = \"10 mm\"\nwelded_to = [\"G1\"]\n"
    );
    let s = structure(&welded, &library, &Default::default(), None).unwrap();
    let t = csv::tables(&s);
    let plates = &t.iter().find(|(x, _)| *x == "plates.csv").unwrap().1;
    assert!(plates.starts_with(
        "id,joint,thickness_m,material,outline_m,kind,welded_to,weld_to,weld_kind,weld_size_m,\
         weld_length_m,weld_sides"
    ));
    assert!(plates.contains("\nG2,N1,0.01,,,,G1,,,,"), "{plates}");
    // A weld with its size and length (`[[plate.weld]]`, 2026-11-04).
    let sized = format!(
        "{text}[[plate]]\nid = \"G2\"\njoint = \"N1\"\nthickness = \"10 mm\"\n\
         [[plate.weld]]\nto = \"G1\"\nsize = \"6 mm\"\nlength = \"220 mm\"\n"
    );
    let s = structure(&sized, &library, &Default::default(), None).unwrap();
    let t = csv::tables(&s);
    let plates = &t.iter().find(|(x, _)| *x == "plates.csv").unwrap().1;
    assert!(
        plates
            .lines()
            .any(|l| l == "G2,N1,0.01,,,,,G1,fillet,0.006,0.22,"),
        "{plates}"
    );
    // Its sides (2026-11-25, O44 J7b): the last column.
    let s = structure(
        &sized.replace("length = \"220 mm\"\n", "length = \"220 mm\"\nsides = 2\n"),
        &library,
        &Default::default(),
        None,
    )
    .unwrap();
    let t = csv::tables(&s);
    let plates = &t.iter().find(|(x, _)| *x == "plates.csv").unwrap().1;
    assert!(
        plates
            .lines()
            .any(|l| l == "G2,N1,0.01,,,,,G1,fillet,0.006,0.22,2"),
        "{plates}"
    );
    // A splice with two covers and a nested face (2026-11-05): a row per
    // cover; the face column last in connections.csv.
    let spliced = format!(
        "{text}[[splice]]\nid = \"S1\"\njoint = \"N1\"\nmembers = [\"m-EA\"]\n\
         [[splice.cover]]\nface = \"outer\"\nleg = \"long\"\nthickness = \"8 mm\"\n\
         [[splice.cover]]\nface = \"inner\"\nleg = \"long\"\nthickness = \"6 mm\"\n"
    )
    .replace("onto = \"G1\"\n", "onto = \"G1\"\nface = \"nested\"\n");
    let s = structure(&spliced, &library, &Default::default(), None).unwrap();
    let t = csv::tables(&s);
    let get = |n: &str| t.iter().find(|(x, _)| *x == n).map(|x| x.1.clone());
    let sp = get("splices.csv").unwrap();
    assert!(sp.starts_with("id,joint,members,cover_face,cover_leg,thickness_m,material,outline_m"));
    assert!(sp.contains("\nS1,N1,m-EA,outer,long,0.008,,"), "{sp}");
    assert!(sp.contains("\nS1,N1,m-EA,inner,long,0.006,,"), "{sp}");
    let c = get("connections.csv").unwrap();
    assert!(c.lines().next().unwrap().ends_with(",shift_m,face"));
    assert!(c.lines().nth(1).unwrap().ends_with(",nested"), "{c}");
    let none = structure(SHAPES, &library, &Default::default(), None).unwrap();
    assert!(
        csv::tables(&none)
            .iter()
            .all(|(n, _)| *n != "connections.csv" && *n != "splices.csv")
    );
}

/// A leg in two members in the face y = 1 m and two diagonals to its
/// middle N2: D1 bolted onto the leg by two library bolts, D2 onto the
/// gusset plate G1 by three typed ones, each by its short leg, which lies
/// in the face (invented).
const TOWER: &str = r#"id = "T"
name = "t"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "1 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "1 m", "5 m"]

[[node]]
id = "N3"
point = ["0 m", "1 m", "10 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["4 m", "1 m", "0 m"]
support = "fixed"

[[node]]
id = "N5"
point = ["-4 m", "1 m", "0 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "EA-61x7"

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "EA-61x7"

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "UA-83x52x6"

[[member]]
id = "D2"
nodes = ["N5", "N2"]
section = "UA-83x52x6"
"#;

const TOWER_JOINT: &str = r#"
[[connection]]
member = "D1"
joint = "N2"
onto = "L1"
leg = "short"
bolts = { count = 2, bolt = "X17-example" }
gauges = ["30 mm"]
gauge_lines = 1
pitch = "50 mm"
end_distance = "30 mm"

[[connection]]
member = "D2"
joint = "N2"
onto = "G1"
leg = "short"
bolts = { count = 3, diameter = "16 mm", grade = "8.8" }
gauges = ["30 mm"]
gauge_lines = 1
pitch = "50 mm"
end_distance = "30 mm"

[[plate]]
id = "G1"
joint = "N2"
thickness = "8 mm"
material = "plate steel"
"#;

fn example_bolts() -> ohl_structures::bolts::BoltLibrary {
    ohl_structures::bolts::BoltLibrary::load(&root().join("libraries/bolts/example-bolts.ohlb"))
        .unwrap()
}

/// The refs in a STEP list `(#1,#2)`.
fn refs(list: &str) -> Vec<&str> {
    list.trim_matches(|c| c == '(' || c == ')')
        .split(',')
        .collect()
}

/// The bolts and the plate where the joint view draws them: D1 seated on
/// the leg (its solid shifted with it), D2 on the plate; in IFC4 and
/// IFC2x3 a joint assembly with five fasteners and a plate, their
/// diameters, lengths and placements.
#[test]
fn bolts_and_plates_in_ifc() {
    let text = format!("{TOWER}{TOWER_JOINT}");
    let library = example_library();
    let s = structure(&text, &library, &example_bolts(), None).unwrap();
    assert_eq!(s.bolts.len(), 5, "{:?}", s.notes);
    assert_eq!(s.joint_plates.len(), 1);
    let d1: Vec<&ExportBolt> = s.bolts.iter().filter(|b| b.member == "D1").collect();
    let d2: Vec<&ExportBolt> = s.bolts.iter().filter(|b| b.member == "D2").collect();
    assert_eq!((d1.len(), d2.len()), (2, 3));
    // The library bolt's diameter and sizes; the typed one's proportions.
    assert!(d1.iter().all(|b| (b.diameter - 0.017).abs() < 1e-12));
    assert!((d1[0].sizes[0] - 0.025).abs() < 1e-12);
    assert!((d1[0].sizes[2] - 0.014).abs() < 1e-12);
    assert_eq!(d1[0].bolt.as_deref(), Some("X17-example"));
    assert!(d2.iter().all(|b| (b.diameter - 0.016).abs() < 1e-12));
    let [flats, _, nut, beyond] = ohl_structure_link::BOLT_DRAWN;
    assert!((d2[0].sizes[0] - flats * 0.016).abs() < 1e-12);
    // Length under the head: the diagonal's 6 mm and the leg's 7 mm (D1),
    // the plate's 8 mm (D2), the nut and the shank beyond it.
    assert!((d1[0].length() - (0.006 + 0.007 + 0.014 + beyond * 0.017)).abs() < 1e-12);
    assert!((d2[0].length() - (0.006 + 0.008 + (nut + beyond) * 0.016)).abs() < 1e-12);
    // As the joint view: D1 seated (its whole solid shifted, one end with
    // bolts), the bolts at its seated points.
    let d = ohl_structure_link::joint_details(&text, &library, &example_bolts()).unwrap();
    let n2 = d.joint("N2").unwrap();
    let a1 = n2.arrivals.iter().find(|a| a.member == "D1").unwrap();
    let k1 = s.members.iter().position(|m| m.id == "D1").unwrap();
    assert!(a1.offset.iter().any(|v| v.abs() > 1e-4), "{:?}", a1.offset);
    assert_eq!(s.body_offsets[k1], a1.offset);
    for (b, p) in d1.iter().zip(&a1.bolt_points) {
        assert!((0..3).all(|k| (b.point[k] - p[k]).abs() < 1e-12));
    }
    // D2 seated on its plate (on the leg it lies on), the legs on their
    // axes.
    for (m, o) in s.members.iter().zip(&s.body_offsets) {
        match m.id.as_str() {
            "D1" => {}
            "D2" => {
                let a2 = n2.arrivals.iter().find(|a| a.member == "D2").unwrap();
                assert!(a2.offset.iter().any(|v| v.abs() > 1e-4), "{:?}", a2.offset);
                assert_eq!(*o, a2.offset);
            }
            _ => assert_eq!(*o, [0.0; 3], "{}", m.id),
        }
    }
    // 30 and 80 mm from the joint along D1.
    let dir = a1.direction;
    for (b, along) in d1.iter().zip([0.03, 0.08]) {
        let x: f64 = (0..3).map(|k| (b.point[k] - n2.position[k]) * dir[k]).sum();
        assert!((x - along).abs() < 1e-9, "{x}");
    }
    // The plate lies in D2's bolts' face, through its thickness away from
    // the heads.
    let g = &s.joint_plates[0];
    assert!(!g.outline_given && g.outline.len() >= 3);
    for b in &d2 {
        let off: f64 = (0..3)
            .map(|k| (b.point[k] - g.outline[0][k]) * g.normal[k])
            .sum();
        assert!(off.abs() < 1e-9, "{off}");
        let side: f64 = (0..3).map(|k| b.axis[k] * g.normal[k]).sum();
        assert!(side < -0.999, "{side}");
    }

    for schema in [Schema::Ifc4, Schema::Ifc2x3] {
        let text = ifc::ifc(
            &s,
            &IfcOptions {
                schema,
                analysis: schema == Schema::Ifc4,
                ..Default::default()
            },
        )
        .unwrap();
        let p = parse_step(&text);
        p.check_attributes(schema);
        assert_eq!(p.count("IFCELEMENTASSEMBLY"), 1);
        assert_eq!(p.count("IFCMECHANICALFASTENER"), 5);
        assert_eq!(p.count("IFCPLATE"), 1);
        // Shared profiles: one shank per bolt size (the angles' are L
        // profiles), one hexagon per size and the plate's outline.
        assert_eq!(p.count("IFCCIRCLEPROFILEDEF"), 2);
        assert_eq!(p.count("IFCARBITRARYCLOSEDPROFILEDEF"), 3);
        let joint = s.nodes.iter().find(|n| n.id == "N2").unwrap().point;
        for f in p.of("IFCMECHANICALFASTENER") {
            // Name "D1 j 2": member, end, number.
            let name: Vec<&str> = f[2].trim_matches('\'').split(' ').collect();
            let b = s
                .bolts
                .iter()
                .filter(|b| b.member == name[0])
                .nth(name[2].parse::<usize>().unwrap() - 1)
                .unwrap();
            assert_eq!(f[8], crate::step::real(b.diameter));
            assert_eq!(f[9], crate::step::real(b.length()));
            if schema == Schema::Ifc4 {
                assert_eq!(f[10], ".BOLT.");
            }
            // Placed at the bolt, relative to the joint's assembly, its z
            // along the bolt's axis.
            let place = &p.at(&f[5]).1;
            let axes = &p.at(&place[1]).1;
            let at = p.coordinates(&axes[0]);
            for k in 0..3 {
                assert!((at[k] - (b.point[k] - joint[k])).abs() < 1e-9);
            }
            let z = &p.at(&axes[1]).1[0];
            let want = b.axis.map(crate::step::real).join(",");
            assert_eq!(*z, format!("({want})"));
            // Head, shank and nut.
            let shape = &p.at(&f[6]).1;
            let rep = &p.at(refs(&shape[2])[0]).1;
            assert_eq!(refs(&rep[3]).len(), 3);
        }
        // The plate: its outline extruded by 8 mm.
        let plate = &p.of("IFCPLATE")[0];
        let shape = &p.at(&plate[6]).1;
        let rep = &p.at(refs(&shape[2])[0]).1;
        let solid = &p.at(refs(&rep[3])[0]).1;
        assert_eq!(solid[3], "0.008");
        // D1's body moved by its seat, in its placement's axes (x = local
        // y, y = local z, z along); its axis line stays on the analysis axis.
        let m = p
            .of("IFCMEMBER")
            .into_iter()
            .find(|m| m[2] == "'D1'")
            .unwrap();
        let shape = &p.at(&m[6]).1;
        let reps = refs(&shape[2]);
        let body = &p.at(reps[1]).1;
        let solid = &p.at(refs(&body[3])[0]).1;
        let at = p.coordinates(&p.at(&solid[1]).1[0]);
        let ax = s.members[k1].axes;
        let want = [ax[1], ax[2], ax[0]].map(|a| (0..3).map(|k| a[k] * a1.offset[k]).sum::<f64>());
        for k in 0..3 {
            assert!((at[k] - want[k]).abs() < 1e-9, "{at:?} {want:?}");
        }
        let axis = &p.at(reps[0]).1;
        let line = &p.at(refs(&axis[3])[0]).1;
        assert_eq!(p.coordinates(refs(&line[0])[0]), [0.0; 3]);
    }
}

/// No connection and no plate: no bolts, no shift, the IFC files as
/// before (the export data without the joints).
#[test]
fn no_connections_no_change() {
    let library = example_library();
    let s = structure(TOWER, &library, &example_bolts(), None).unwrap();
    assert!(s.bolts.is_empty() && s.joint_plates.is_empty() && s.body_offsets.is_empty());
    let (table, recipes) = own_load_table(TOWER, &library).unwrap();
    let mut before =
        ohl_structure_link::export_structure(TOWER, &library, Some(&table), &recipes).unwrap();
    // Its weight and quantities: the members alone (stage 4.6).
    let q = s.quantities.as_ref().unwrap();
    assert_eq!(q.totals.len(), 1);
    assert_eq!(q.mass, q.members_mass);
    before.quantities = s.quantities.clone();
    assert_eq!(s, before);
    for schema in [Schema::Ifc4, Schema::Ifc2x3] {
        let o = IfcOptions {
            schema,
            analysis: schema == Schema::Ifc4,
            ..Default::default()
        };
        let text = ifc::ifc(&s, &o).unwrap();
        assert_eq!(text, ifc::ifc(&before, &o).unwrap());
        assert!(!text.contains("IFCMECHANICALFASTENER"));
    }
}

/// A welded plate in IFC (2026-11-04): each of its plates an `IfcPlate`
/// with the plates it is welded together with (`OHL_Plate.WeldedTo`).
#[test]
fn a_welded_plate_in_ifc() {
    let text = format!(
        "{TOWER}{TOWER_JOINT}\n[[plate]]\nid = \"G2\"\njoint = \"N2\"\nthickness = \"8 mm\"\n\
         welded_to = [\"G1\"]\n\n[[connection]]\nmember = \"L2\"\njoint = \"N2\"\nonto = \"G2\"\n"
    );
    let library = example_library();
    let s = structure(&text, &library, &example_bolts(), None).unwrap();
    assert!(
        s.joint_plates.iter().all(|p| p.assembly == ["G1", "G2"]),
        "{:?}",
        s.joint_plates
    );
    let ifc = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    assert!(ifc.contains("'WeldedTo'"), "no WeldedTo");
    assert!(ifc.contains("IFCLABEL('G1')") && ifc.contains("IFCLABEL('G2')"));
    // With the weld's size (`[[plate.weld]]`), G2 in the face x = 0 (a
    // diagonal D3 onto it, L2 no longer), meeting G1 along the leg: its
    // seam in OHL_Plate.Welds.
    let sized = format!(
        "{}\n[[node]]\nid = \"N6\"\npoint = [\"0 m\", \"5 m\", \"0 m\"]\nsupport = \"fixed\"\n\
         \n[[member]]\nid = \"D3\"\nnodes = [\"N6\", \"N2\"]\nsection = \"UA-83x52x6\"\n\
         \n[[connection]]\nmember = \"D3\"\njoint = \"N2\"\nonto = \"G2\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\" }}\n",
        text.replace(
            "welded_to = [\"G1\"]\n",
            "[[plate.weld]]\nto = \"G1\"\nsize = \"6 mm\"\n",
        )
        .replace(
            "member = \"L2\"\njoint = \"N2\"\nonto = \"G2\"\n",
            "member = \"L2\"\njoint = \"N2\"\n"
        )
    );
    let s = structure(&sized, &library, &example_bolts(), None).unwrap();
    let ifc = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    assert!(ifc.contains("'Welds'"), "no Welds");
    assert!(ifc.contains("fillet a 6 mm"), "no weld size");
    // As given: 3.5 mm was written as "a 4 mm", a weld of 14 % more throat.
    let thin = sized.replace("size = \"6 mm\"", "size = \"3.5 mm\"");
    let s = structure(&thin, &library, &example_bolts(), None).unwrap();
    let ifc = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    assert!(ifc.contains("fillet a 3.5 mm"), "the weld's size rounded");
}

/// A splice's covers in IFC (2026-11-05): each an `IfcPlate` described as
/// a splice cover, with `OHL_Splice` naming its splice, face and leg.
#[test]
fn a_splices_covers_in_ifc() {
    let text = format!(
        "{TOWER}\n[[splice]]\nid = \"S1\"\njoint = \"N2\"\nmembers = [\"L1\", \"L2\"]\n\
         [[splice.cover]]\nface = \"outer\"\nleg = \"long\"\nthickness = \"8 mm\"\n\
         [[splice.cover]]\nface = \"inner\"\nleg = \"long\"\nthickness = \"8 mm\"\n\
         \n[[connection]]\nmember = \"L1\"\njoint = \"N2\"\nonto = \"S1\"\nleg = \"long\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\" }}\n\
         \n[[connection]]\nmember = \"L2\"\njoint = \"N2\"\nonto = \"S1\"\nleg = \"long\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\" }}\n"
    );
    let library = example_library();
    let s = structure(&text, &library, &example_bolts(), None).unwrap();
    let covers: Vec<_> = s
        .joint_plates
        .iter()
        .filter(|p| p.cover.is_some())
        .collect();
    assert_eq!(covers.len(), 2, "{:?}", s.notes);
    assert_eq!(covers[0].id, "S1-outer-long");
    assert_eq!(covers[0].members, ["L1", "L2"]);
    let ifc = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    assert!(ifc.contains("'splice cover'"));
    assert!(ifc.contains("'OHL_Splice'"));
    assert!(ifc.contains("IFCLABEL('outer, long leg')"));
}

/// L1 and L2 one part through N2 (2026-11-05): one row in parts.csv, and
/// each member's `OHL_Member.Part` in IFC.
#[test]
fn a_continuous_part_in_the_exports() {
    let text = format!(
        "{TOWER}\n[[connection]]\nmember = \"L1\"\njoint = \"N2\"\nkind = \"continuous\"\n\
         onto = \"L2\"\n"
    );
    let library = example_library();
    let s = structure(&text, &library, &example_bolts(), None).unwrap();
    assert_eq!(s.parts.len(), 1, "{:?}", s.notes);
    assert_eq!(s.parts[0].members, ["L1", "L2"]);
    let t = csv::tables(&s);
    let parts = &t.iter().find(|(x, _)| *x == "parts.csv").unwrap().1;
    assert!(
        parts.starts_with("part,members,joints,length_m,steel_length_m\nL1,L1;L2,N2,"),
        "{parts}"
    );
    let ifc = ifc::ifc(&s, &IfcOptions::default()).unwrap();
    assert!(ifc.contains("'PartMembers'"));
    assert!(ifc.contains("IFCLABEL('L1, L2')"));
}

/// The run and the report carry the joints' note (2026-11-11): the
/// example tower asked for its joint details at level 3 — not applied,
/// said among the report's notes; without the key, no such note.
#[test]
fn the_report_says_when_joint_details_are_not_applied() {
    let text = type_02();
    let asked = format!("joint_details = true\n{text}");
    let h = report_of(&asked, None).html;
    assert!(
        h.contains("joint details asked for (joint_details = true) but not taken")
            && h.contains("members checked in the simple form"),
        "the note"
    );
    assert!(!report_of(&text, None).html.contains("joint details"));
}

/// The bill of materials (stage 4.6) among the CSV tables, as a workbook
/// and as the report's section; the totals the bill's.
#[test]
fn bill_of_materials_in_csv_xlsx_and_report() {
    let mut s = shapes();
    add_quantities(&mut s, SHAPES, &example_library(), &example_bolts());
    let q = s.quantities.clone().unwrap();
    let tables = csv::tables(&s);
    let bom = tables
        .iter()
        .find(|t| t.0 == "bill_of_materials.csv")
        .unwrap();
    assert!(
        bom.1
            .starts_with("kind,item,count,quantity,unit,mass_kg,light_kg")
    );
    assert_eq!(bom.1, q.csv());
    let sheets = xlsx::read(&quantities::workbook(&q).unwrap()).unwrap();
    assert_eq!(
        sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["Bill of materials", "Parts", "Not defined", "Notes"]
    );
    let bill = &sheets[0];
    let last = bill.rows.len() - 1;
    assert_eq!(bill.get(last, "kind"), Some(&Cell::Text("total".into())));
    let Some(Cell::Number(total)) = bill.get(last, "mass_kg") else {
        panic!("no total");
    };
    assert!((total - q.mass).abs() < 1e-9);
    assert_eq!(sheets[1].rows.len() - 1, q.parts.len());
    let html = quantities::report_section(&q, false);
    assert!(html.contains("<h2>Weight and quantities</h2>"));
    assert!(html.contains("Not every joint is defined"));
    assert!(html.contains("class=\"notsafe\""));
}

/// Every note of the bill that says one of the words of what is not on the
/// safe side is marked in the report, a bare NOT CHECKED too, whatever
/// stands before it (2026-12-27; before, only NOT ON THE SAFE SIDE); the
/// others are plain.
#[test]
fn a_note_of_the_bill_that_is_not_checked_is_marked() {
    let mut s = shapes();
    add_quantities(&mut s, SHAPES, &example_library(), &example_bolts());
    let mut q = s.quantities.clone().unwrap();
    q.notes = [
        "joint N1: its bolts NOT CHECKED",
        "NOT ALL CHECKED: angles alone",
        "invented: NOT ON THE SAFE SIDE",
        "the coating is counted",
    ]
    .map(str::to_owned)
    .to_vec();
    let html = quantities::report_section(&q, false);
    for (n, class) in q
        .notes
        .iter()
        .zip(["notsafe", "notsafe", "notsafe", "note"])
    {
        let line = format!("<li class=\"{class}\">{n}</li>");
        assert!(html.contains(&line), "{line}");
    }
}

/// A member whose reference lies along its axis: its axes with the
/// default reference (said in the notes), never NaN.
#[test]
fn a_reference_along_the_axis_gives_no_nan() {
    // m-RHS runs (4, 3, 0) m: its unit axis (0.8, 0.6, 0) exactly.
    let text = SHAPES.replace(
        "section = \"RHS-121x79x5\"\n",
        "section = \"RHS-121x79x5\"\nreference = [0.8, 0.6, 0]\n",
    );
    let library = example_library();
    let s = ohl_structure_link::export_structure(&text, &library, None, &[]).unwrap();
    let m = s.members.iter().find(|m| m.id == "m-RHS").unwrap();
    assert!(
        m.axes.iter().flatten().all(|x| x.is_finite()),
        "{:?}",
        m.axes
    );
    let plain = ohl_structure_link::member_axes([0.0, 0.0, 5.0], [4.0, 3.0, 5.0], None, 0.0);
    assert_eq!(m.axes, plain);
    assert!(
        s.notes
            .iter()
            .any(|n| n.starts_with("member m-RHS: its reference lies along its axis")),
        "{:?}",
        s.notes
    );
    // A member of no length: the global axes, never NaN.
    let none = ohl_structure_link::member_axes([1.0; 3], [1.0; 3], None, 0.3);
    assert!(none.iter().flatten().all(|x| x.is_finite()));
}

/// IFC refuses a member axis, a bolt axis or a plate normal of no length
/// (never a zero or NaN direction in the file).
#[test]
fn ifc_refuses_a_direction_of_no_length() {
    let mut s = shapes();
    s.members[0].axes[0] = [0.0; 3];
    let e = ifc::ifc(&s, &IfcOptions::default()).unwrap_err();
    assert!(e.contains("its axes are not valid"), "{e}");
    let text = format!("{TOWER}{TOWER_JOINT}");
    let s = structure(&text, &example_library(), &example_bolts(), None).unwrap();
    let mut b = s.clone();
    b.bolts[0].axis = [0.0; 3];
    assert!(
        ifc::ifc(&b, &IfcOptions::default())
            .unwrap_err()
            .contains("no axis")
    );
    let mut p = s;
    p.joint_plates[0].normal = [f64::NAN; 3];
    assert!(
        ifc::ifc(&p, &IfcOptions::default())
            .unwrap_err()
            .contains("no normal")
    );
}
