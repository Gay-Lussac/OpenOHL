// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::io::Read as _;
use std::path::Path;

use ohl_core::units::Temperature;
use ohl_line::jumper::solve_jumpers;
use ohl_line::solve::solve_line;
use ohl_weather::WeatherCase;

use super::*;
use crate::formats::{StructuresCsv, WiresCsv};

pub(crate) fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The synthetic example line, moved to LV95 around (2 600 000,
/// 1 200 000), solved at 15 °C.
pub(crate) fn model() -> ExportModel {
    let mut line =
        Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
    line.transform_coordinates(|pts| {
        for p in pts {
            p[0] += 2_600_000.0;
            p[1] += 1_200_000.0;
        }
        Ok(())
    })
    .unwrap();
    line.crs = "EPSG:2056".into();
    let lib = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    let case = WeatherCase::still("15C", Temperature::from_celsius(15.0));
    let shapes: Vec<_> = solve_line(&line, &lib, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let jumpers: Vec<_> = solve_jumpers(&line, &lib, &case, &shapes)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    ExportModel::new(
        &line,
        &[(case.name.clone(), case.summary(), shapes, jumpers)],
    )
}

#[test]
fn registry_lists_and_finds_formats() {
    let mut r = Registry::with_builtin();
    let ex: Vec<&str> = r.exporters().map(|e| e.id()).collect();
    assert_eq!(
        ex,
        [
            "structures-csv",
            "wires-csv",
            "kml",
            "kmz",
            "spans-csv",
            "ohl-xml",
            "landxml",
            "geojson",
            "shapefile",
            "gpkg",
            "ifc",
            "xlsx"
        ]
    );
    let im: Vec<&str> = r.importers().map(|i| i.id()).collect();
    assert_eq!(
        im,
        [
            "structures-csv",
            "ohl-xml",
            "structures-geojson",
            "structures-shp"
        ]
    );
    assert_eq!(r.exporter("xml").unwrap().id(), "ohl-xml");
    assert_eq!(r.importer("shp").unwrap().id(), "structures-shp");
    assert_eq!(r.exporter("KMZ").unwrap().id(), "kmz");
    // By extension: the first exporter for it.
    assert_eq!(r.exporter("csv").unwrap().id(), "structures-csv");
    assert!(r.exporter("dxf").is_none());
}

#[test]
fn model_json_has_every_wire_and_the_line() {
    let m = model();
    let v: serde_json::Value = serde_json::from_str(&m.to_json()).unwrap();
    assert_eq!(v["format"], "ohl-export-model");
    assert_eq!(v["version"], 1);
    assert_eq!(v["crs"], "EPSG:2056");
    let spans: usize = m.line.sections.iter().map(|s| s.points.len() - 1).sum();
    let wires = v["cases"][0]["wires"].as_array().unwrap();
    assert_eq!(wires.len(), spans + m.line.jumpers.len());
    assert!(
        wires
            .iter()
            .any(|w| w["section"].as_str().unwrap().starts_with("jumper:"))
    );
    assert!(
        wires
            .iter()
            .all(|w| w["color"].as_str().unwrap().starts_with('#'))
    );
    // The line inside is a valid line file.
    let back = Line::from_json(&v["line"].to_string()).unwrap();
    assert_eq!(back, m.line);
}

/// The export model gives plugins each string as solved with its limits
/// (OpenOHL checks none): given ones in the case's strings and in the
/// line, absent ones null in the strings and absent in the line.
#[test]
fn model_json_has_the_strings_and_their_limits() {
    let mut line =
        Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
    let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
    let label = t2.strings[0].label.clone();
    t2.strings[0].max_load = Some(120_000.0);
    t2.strings[0].max_swing_across_deg = Some(55.0);
    line.validate().unwrap();
    let lib = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    let case = WeatherCase::still("15C", Temperature::from_celsius(15.0));
    let shapes: Vec<_> = solve_line(&line, &lib, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let jumpers: Vec<_> = solve_jumpers(&line, &lib, &case, &shapes)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let m = ExportModel::new(
        &line,
        &[(case.name.clone(), case.summary(), shapes, jumpers)],
    );
    let v: serde_json::Value = serde_json::from_str(&m.to_json()).unwrap();
    let strings = v["cases"][0]["strings"].as_array().unwrap();
    assert!(!strings.is_empty());
    // Each string once.
    let mut keys: Vec<(String, String)> = strings
        .iter()
        .map(|x| (x["structure"].to_string(), x["label"].to_string()))
        .collect();
    let n = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), n);
    let x = strings
        .iter()
        .find(|x| x["structure"] == "T2" && x["label"] == label.as_str())
        .expect("T2's string");
    assert_eq!(x["max_load_n"], 120_000.0);
    assert_eq!(x["max_swing_across_deg"], 55.0);
    assert!(x["max_swing_deg"].is_null() && x["max_swing_along_deg"].is_null());
    assert!(x["force_n"].as_f64().unwrap() > 0.0);
    assert!(x["swing_deg"].as_f64().unwrap() >= 0.0);
    assert!(x["swing_across_deg"].is_f64() && x["swing_along_deg"].is_f64());
    assert!(
        strings
            .iter()
            .filter(|y| *y != x)
            .all(|y| y["max_load_n"].is_null())
    );
    // The line: the given limits, nothing for the others.
    let t2 = v["line"]["structures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "T2")
        .unwrap();
    assert_eq!(t2["strings"][0]["max_load"], 120_000.0);
    assert_eq!(t2["strings"][0]["max_swing_across_deg"], 55.0);
    assert!(t2["strings"][0].get("max_swing_deg").is_none());
    assert_eq!(v["line"].to_string().matches("max_load").count(), 1);
}

#[test]
fn kml_is_in_wgs84_and_kmz_holds_it() {
    let m = model();
    let mut r = Registry::with_builtin();
    let kml = String::from_utf8(
        r.exporter("kml")
            .unwrap()
            .export(&m, &Options::new())
            .unwrap(),
    )
    .unwrap();
    // The first structure is at LV95 (2 600 000, 1 200 000, 500): swisstopo
    // REFRAME gives 7.438632420871814 E, 46.9510827728495 N.
    assert!(
        kml.contains("<coordinates>7.43863242,46.95108277,500.000</coordinates>"),
        "{}",
        &kml[..kml.len().min(1500)]
    );
    let lines = kml.matches("<LineString>").count();
    assert_eq!(lines, m.cases[0].wires.len());
    // Colours as aabbggrr.
    let c = &m.cases[0].wires[0].color;
    assert!(kml.contains(
        &format!("<color>ff{}{}{}</color>", &c[5..7], &c[3..5], &c[1..3]).to_ascii_lowercase()
    ));

    let kmz = r
        .exporter("kmz")
        .unwrap()
        .export(&m, &Options::new())
        .unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(kmz)).unwrap();
    let mut doc = String::new();
    zip.by_name("doc.kml")
        .unwrap()
        .read_to_string(&mut doc)
        .unwrap();
    assert_eq!(doc, kml);
}

#[test]
fn kml_needs_a_coordinate_system() {
    let mut m = model();
    m.line.crs = "local (invented)".into();
    let mut r = Registry::with_builtin();
    let k = r.exporter("kml").unwrap();
    assert!(k.export(&m, &Options::new()).is_err());
    m.line.crs = String::new();
    assert!(k.export(&m, &Options::new()).unwrap_err().contains("crs"));
    let opts = Options::from([("crs".to_owned(), "EPSG:2056".to_owned())]);
    assert!(k.export(&m, &opts).is_ok());
}

#[test]
fn wires_csv_has_a_row_per_point() {
    let m = model();
    let csv = String::from_utf8(WiresCsv.export(&m, &Options::new()).unwrap()).unwrap();
    let points: usize = m.cases[0].wires.iter().map(|w| w.points.len()).sum();
    assert_eq!(csv.lines().count(), points + 1);
    assert!(csv.starts_with("case,section,span,circuit,phase,index,x,y,z\n15C,"));
}

#[test]
fn structures_csv_round_trips_and_moves_attachments() {
    let m = model();
    let csv = StructuresCsv.export(&m, &Options::new()).unwrap();
    // Re-importing the export into the line changes nothing (to the 0.1 mm
    // of the file).
    let same = StructuresCsv
        .import(&csv, Some(&m.line), &Options::new())
        .unwrap();
    for (a, b) in same.structures.iter().zip(&m.line.structures) {
        assert!((0..3).all(|k| (a.position[k] - b.position[k]).abs() < 1e-4));
        assert!((0..3).all(|k| { (a.wires[0].position[k] - b.wires[0].position[k]).abs() < 1e-4 }));
    }
    // Move the first structure 2 m east and turn it by 90°.
    let first = &m.line.structures[0];
    let text = format!(
        "structure,x,y,z,orientation_deg\n\"{}\",{},{},{},{}\nNEW,1,2,3,\n",
        first.id,
        first.position[0] + 2.0,
        first.position[1],
        first.position[2],
        first.orientation_deg + 90.0
    );
    let moved = StructuresCsv
        .import(text.as_bytes(), Some(&m.line), &Options::new())
        .unwrap();
    let s = &moved.structures[0];
    let (a0, a1) = (first.wires[0].position, s.wires[0].position);
    let (dx, dy) = (a0[0] - first.position[0], a0[1] - first.position[1]);
    assert!(
        (a1[0] - (s.position[0] - dy)).abs() < 1e-9 && (a1[1] - (s.position[1] + dx)).abs() < 1e-9
    );
    assert_eq!(a1[2], a0[2]);
    assert_eq!(moved.structures.len(), m.line.structures.len() + 1);
    assert_eq!(moved.structures.last().unwrap().position, [1.0, 2.0, 3.0]);
    // Errors name the line.
    let bad = StructuresCsv.import(b"structure,x,y,z\nT1,1,two,3\n", None, &Options::new());
    assert!(bad.unwrap_err().contains("line 2"));
    assert!(
        StructuresCsv
            .import(b"id,x\n", None, &Options::new())
            .is_err()
    );
}

/// The example GeoJSON plugin, when built (CI builds it; see
/// CONTRIBUTING.md): its formats join the registry and run like built-in
/// ones.
#[test]
fn plugin_formats_export_and_import() {
    let dir = root().join("plugins/examples/geojson");
    if !dir
        .join("target/wasm32-wasip2/release/geojson.wasm")
        .exists()
    {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "plugin not built: {}",
            dir.display()
        );
        eprintln!("skipping: geojson plugin not built");
        return;
    }
    let host = ohl_plugins::WasmHost::new().unwrap();
    let mut r = Registry::with_builtin();
    assert_eq!(r.add_plugin(&host, &dir).unwrap(), "geojson");
    let m = model();
    let exporter = r.exporter("example-geojson").unwrap();
    assert_eq!(exporter.origin(), "plugin geojson");
    let bytes = exporter.export(&m, &Options::new()).unwrap();
    // The built-in GeoJSON stays (the example does not replace it).
    assert_ne!(r.exporter("geojson").unwrap().origin(), "plugin geojson");
    let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let features = doc["features"].as_array().unwrap();
    assert_eq!(
        features.len(),
        m.line.structures.len() + m.cases[0].wires.len()
    );
    assert_eq!(doc["crs"]["properties"]["name"], "EPSG:2056");

    // Import the structures back into the line, one moved 5 m east.
    let mut points = doc.clone();
    points["features"] = features
        .iter()
        .filter(|f| f["geometry"]["type"] == "Point")
        .cloned()
        .collect();
    let x = points["features"][1]["geometry"]["coordinates"][0]
        .as_f64()
        .unwrap();
    points["features"][1]["geometry"]["coordinates"][0] = (x + 5.0).into();
    let data = serde_json::to_vec(&points).unwrap();
    let line = r
        .importer("geojson-structures")
        .unwrap()
        .import(&data, Some(&m.line), &Options::new())
        .unwrap();
    assert_eq!(line.structures.len(), m.line.structures.len());
    assert_eq!(
        line.structures[1].position[0],
        m.line.structures[1].position[0] + 5.0
    );
    assert_eq!(line.sections, m.line.sections);
    // The plugin's own errors come back as the format's error.
    let err = r
        .importer("geojson-structures")
        .unwrap()
        .import(b"{\"features\": []}", None, &Options::new())
        .unwrap_err();
    assert!(err.contains("plugin geojson: no Point features"), "{err}");
}

/// Built-in surface formats: LandXML (several surfaces), points
/// triangulated with a longest side; by id or extension.
#[test]
fn surface_formats_read_meshes() {
    let mut r = Registry::with_builtin();
    let t = ohl_terrain::Terrain::from_mesh(
        vec![[0.0, 0.0, 1.0], [10.0, 0.0, 2.0], [0.0, 10.0, 3.0]],
        vec![[0, 1, 2]],
    )
    .unwrap();
    let xml = ohl_terrain::formats::write_landxml(&[("a", &t), ("b", &t)]);
    let s = r
        .surface_importer("xml")
        .unwrap()
        .import(xml.as_bytes(), "f", &Options::new())
        .unwrap();
    assert_eq!(s.len(), 2);
    assert_eq!(s[1].name, "b");
    let csv = "x,y,z\n0,0,1\n10,0,2\n0,10,3\n10,10,4\n100,100,9\n";
    let mut options = Options::new();
    let all = r
        .surface_importer("points-csv")
        .unwrap()
        .import(csv.as_bytes(), "pts", &options)
        .unwrap();
    options.insert("max_edge".into(), "20".into());
    let near = r
        .surface_importer("csv")
        .unwrap()
        .import(csv.as_bytes(), "pts", &options)
        .unwrap();
    assert_eq!(near[0].name, "pts");
    assert!(near[0].triangles.len() < all[0].triangles.len());
    // Four mesh and CSV formats, and the survey points of DXF,
    // shapefiles, KML and KMZ.
    assert_eq!(r.surface_importers().count(), 8);
    for id in ["points-dxf", "points-shp", "points-kml", "points-kmz"] {
        assert!(r.surface_importer(id).is_some(), "{id}");
    }
}

#[test]
fn options_are_parsed_or_refused() {
    let o = parse_options(" crs = EPSG:2056,\nmax_edge=50\n\n").unwrap();
    assert_eq!(o["crs"], "EPSG:2056");
    assert_eq!(o["max_edge"], "50");
    assert!(parse_options("").unwrap().is_empty());
    assert_eq!(
        parse_options("a=1,oops").unwrap_err(),
        "option \"oops\": use KEY=VALUE"
    );
    assert!(parse_option("=1").is_err());
    assert_eq!(parse_option("crs=a,b").unwrap().1, "a,b");
    assert_eq!(format_of(Path::new("g.XML"), None), "xml");
    assert_eq!(format_of(Path::new("g.XML"), Some(" obj ")), "obj");
}

/// Surfaces stored under free names: within one file and beside those
/// the project holds (renamed, replaced or refused).
#[test]
fn surfaces_are_stored_under_free_names() {
    use crate::surfaces::{WhenTaken, free_name, import_into};
    assert_eq!(free_name("g", &["g".into(), "g (2)".into()]), "g (3)");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-io-surfaces-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let t = ohl_terrain::Terrain::from_mesh(
        vec![[0.0, 0.0, 1.0], [10.0, 0.0, 2.0], [0.0, 10.0, 3.0]],
        vec![[0, 1, 2]],
    )
    .unwrap();
    let file = dir.join("ground.xml");
    std::fs::write(
        &file,
        ohl_terrain::formats::write_landxml(&[("a", &t), ("b", &t)]),
    )
    .unwrap();
    let s = ohl_session::Session::open(&dir.join("p.ohl")).unwrap();
    s.set_user("ann", "ann", ohl_session::Role::Admin).unwrap();
    let mut r = Registry::with_builtin();
    let o = Options::new();
    let mut store = |name: Option<&str>, when: WhenTaken| {
        import_into(&mut r, &file, None, &o, &s, "ann", name, when)
            .map(|v| v.into_iter().map(|s| s.name).collect::<Vec<_>>().join("|"))
    };
    assert_eq!(store(None, WhenTaken::Refuse).unwrap(), "a|b");
    assert_eq!(store(Some("g"), WhenTaken::Rename).unwrap(), "g|g (2)");
    assert_eq!(store(Some("g"), WhenTaken::Rename).unwrap(), "g (3)|g (4)");
    assert!(
        store(None, WhenTaken::Refuse)
            .unwrap_err()
            .contains("\"a\"")
    );
    assert_eq!(store(None, WhenTaken::Replace).unwrap(), "a|b");
    assert_eq!(s.surfaces().unwrap().len(), 6);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A surface import says the file names no coordinate system (help
/// review 2026-12-06, Q13), reports triangles overlapping in plan at the
/// same heights and refuses those more than 1 cm apart (Q16).
#[test]
fn surface_imports_warn_and_refuse_overlaps() {
    use crate::surfaces::{NOT_GIVEN, WhenTaken, import_into};
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-io-overlaps-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = ohl_session::Session::open(&dir.join("p.ohl")).unwrap();
    s.set_user("ann", "ann", ohl_session::Role::Admin).unwrap();
    let mut r = Registry::with_builtin();
    let o = Options::new();
    let square = "v 0 0 0\nv 10 0 0\nv 10 10 0\nv 0 10 0\nf 1 2 3\nf 1 3 4\n";
    let mut import = |name: &str, text: &str| {
        let file = dir.join(format!("{name}.obj"));
        std::fs::write(&file, text).unwrap();
        import_into(&mut r, &file, None, &o, &s, "ann", None, WhenTaken::Rename)
    };
    // One height per place: only the coordinate system said.
    let one = import("one", square).unwrap();
    assert_eq!(one[0].notes, vec![NOT_GIVEN.to_owned()]);
    // A triangle given twice: kept, said (and, over "one", kept apart).
    let twice = import("twice", &format!("{square}f 1 2 3\n")).unwrap();
    assert_eq!(twice[0].notes.len(), 3, "{:?}", twice[0].notes);
    assert!(twice[0].notes[1].contains("overlap in plan") && twice[0].notes[1].contains("kept"));
    assert!(twice[0].notes[2].contains("overlaps in plan the surface(s) \"one\""));
    // A deck 6 m above: refused, nothing stored.
    let before = s.surfaces().unwrap().len();
    let e = import(
        "deck",
        &format!("{square}v 2 2 6\nv 8 2 6\nv 5 8 6\nf 5 6 7\n"),
    )
    .unwrap_err();
    assert!(e.contains("not imported") && e.contains("6.000 m"), "{e}");
    assert_eq!(s.surfaces().unwrap().len(), before);
    // Several grounds (decided 2026-12-08): an excavation 3 m below the
    // first surface, over the same place, is another surface — imported,
    // kept apart under its own name, the overlap said; the check of
    // overlaps is within one surface.
    let below = "v 2 2 -3\nv 8 2 -3\nv 8 8 -3\nv 2 8 -3\nf 1 2 3\nf 1 3 4\n";
    let pit = import("excavation", below).unwrap();
    assert_eq!(pit[0].name, "excavation");
    let said = pit[0].notes.join(" | ");
    assert!(
        said.contains("overlaps in plan the surface(s) \"one\"")
            && said.contains("\"twice\"")
            && said.contains("kept apart"),
        "{said}"
    );
    assert!(!said.contains("not imported"));
    let names: Vec<String> = s.surfaces().unwrap().into_iter().map(|i| i.name).collect();
    assert_eq!(names.len(), before + 1, "{names:?}");
    assert!(names.contains(&"one".to_owned()) && names.contains(&"excavation".to_owned()));
    // Elsewhere: nothing said.
    let far = "v 100 100 0\nv 110 100 0\nv 110 110 0\nf 1 2 3\n";
    let apart = import("apart", far).unwrap();
    assert!(
        !apart[0]
            .notes
            .iter()
            .any(|n| n.contains("overlaps in plan the surface"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A surface in another coordinate system (decided 2026-12-08): converted
/// into the project's, from which to which and the largest shift said;
/// the same system: nothing said; a system without a conversion: refused.
/// Invented coordinates.
#[test]
fn surface_imports_convert_coordinates() {
    use crate::surfaces::{WhenTaken, import_into};
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-io-crs-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = ohl_session::Session::open(&dir.join("p.ohl")).unwrap();
    s.set_user("ann", "ann", ohl_session::Role::Admin).unwrap();
    let mut line =
        ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json"))
            .unwrap();
    line.crs = "EPSG:2056".into();
    s.import(&line, "ann").unwrap();
    assert!(s.has_line());
    let mut r = Registry::with_builtin();
    // An invented square in UTM 32N numbers, given by the option crs.
    let utm = "v 381000 5200000 500\nv 381010 5200000 500\nv 381010 5200010 500\n\
               v 381000 5200010 500\nf 1 2 3\nf 1 3 4\n";
    let file = dir.join("utm.obj");
    std::fs::write(&file, utm).unwrap();
    let mut o = Options::new();
    o.insert("crs".into(), "EPSG:32632".into());
    let got = import_into(&mut r, &file, None, &o, &s, "ann", None, WhenTaken::Rename).unwrap();
    let said = got[0].notes.join(" | ");
    assert!(
        said.contains("converted from EPSG:32632") && said.contains("EPSG:2056"),
        "{said}"
    );
    assert!(
        said.contains("the largest shift") && said.contains("km"),
        "{said}"
    );
    assert!(
        said.contains("heights kept") && said.contains("Helmert"),
        "{said}"
    );
    assert!(!said.contains("not given"), "{said}");
    // Stored in LV95 numbers, as the transformation gives them (near
    // Bern), the heights as given.
    let (points, _) = s.surface(&got[0].name).unwrap();
    let want = ohl_crs::Transformation::new(
        &ohl_crs::Crs::parse("EPSG:32632").unwrap(),
        &ohl_crs::Crs::parse("EPSG:2056").unwrap(),
        ohl_crs::Heights::Keep,
    )
    .point([381_000.0, 5_200_000.0, 500.0])
    .unwrap();
    let p = points[0];
    assert!(
        (p[0] - want[0]).abs() < 1e-6 && (p[1] - want[1]).abs() < 1e-6,
        "{p:?}"
    );
    assert!(
        (p[0] - 2_600_000.0).abs() < 5_000.0 && (p[1] - 1_200_000.0).abs() < 5_000.0,
        "{p:?}"
    );
    assert_eq!(p[2], 500.0);
    // The project's own system in a LandXML file: nothing said of it.
    let xml = r#"<?xml version="1.0"?>
<LandXML><CoordinateSystem name="LV95" epsgCode="2056"/>
<Surfaces><Surface name="same"><Definition surfType="TIN"><Pnts>
<P id="1">1200000 2600000 500</P><P id="2">1200000 2600010 500</P><P id="3">1200010 2600010 500</P>
</Pnts><Faces><F>1 2 3</F></Faces></Definition></Surface></Surfaces></LandXML>"#;
    let file = dir.join("same.xml");
    std::fs::write(&file, xml).unwrap();
    let got = import_into(
        &mut r,
        &file,
        None,
        &Options::new(),
        &s,
        "ann",
        None,
        WhenTaken::Rename,
    )
    .unwrap();
    assert!(got[0].notes.is_empty(), "{:?}", got[0].notes);
    // A .prj naming no system the registry holds: refused, said why.
    let file = dir.join("odd.obj");
    std::fs::write(&file, utm).unwrap();
    std::fs::write(dir.join("odd.prj"), "PROJCS[\"nowhere grid\"]").unwrap();
    let e = import_into(
        &mut r,
        &file,
        None,
        &Options::new(),
        &s,
        "ann",
        None,
        WhenTaken::Rename,
    )
    .unwrap_err();
    assert!(
        e.contains("not imported") && e.contains("no conversion"),
        "{e}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The example terrain plugin (ESRI ASCII grid) once built: its format
/// next to the built-in ones; a point per cell, no data left out.
#[test]
fn terrain_plugin_reads_a_grid() {
    let dir = root().join("plugins/examples/esri-grid");
    if !dir
        .join("target/wasm32-wasip2/release/esri_grid.wasm")
        .exists()
    {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "esri-grid plugin not built"
        );
        eprintln!("skipping: esri-grid plugin not built");
        return;
    }
    let host = ohl_plugins::WasmHost::new().unwrap();
    let mut r = Registry::with_builtin();
    assert_eq!(r.add_plugin(&host, &dir).unwrap(), "esri-grid");
    let asc = "ncols 3\nnrows 2\nxllcorner 1000\nyllcorner 2000\ncellsize 10\nNODATA_value -9999\n\
               5 6 7\n1 2 -9999\n";
    let i = r.surface_importer("asc").unwrap();
    assert_eq!(i.origin(), "plugin esri-grid");
    let s = i.import(asc.as_bytes(), "dem", &Options::new()).unwrap();
    assert_eq!(s[0].points.len(), 5);
    // Lower-left cell centre, from the southern row.
    assert_eq!(s[0].points[3], [1005.0, 2005.0, 1.0]);
    assert_eq!(s[0].triangles.len(), 2);
    assert!(
        r.surface_importer("asc")
            .unwrap()
            .import(b"ncols 3\n", "x", &Options::new())
            .unwrap_err()
            .contains("plugin esri-grid")
    );
}

/// The example project plugin once built: a bundle becomes a line and its
/// library files; clipping in fixes each span's length.
#[test]
fn project_plugin_reads_a_bundle() {
    let dir = root().join("plugins/examples/project-bundle");
    if !dir
        .join("target/wasm32-wasip2/release/project_bundle.wasm")
        .exists()
    {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "project-bundle plugin not built"
        );
        eprintln!("skipping: project-bundle plugin not built");
        return;
    }
    let ex = root().join("examples/synthetic-line");
    let line: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ex.join("synthetic-line.ohl.json")).unwrap())
            .unwrap();
    let cables =
        std::fs::read_to_string(root().join("libraries/cables/acsr-examples.ohlw")).unwrap();
    let bundle = serde_json::json!({
        "line": line,
        "libraries": [{"kind": "cables", "name": "acsr-examples.ohlw", "text": cables}],
    });
    let host = ohl_plugins::WasmHost::new().unwrap();
    let mut r = Registry::with_builtin();
    assert_eq!(r.add_plugin(&host, &dir).unwrap(), "project-bundle");
    let i = r.project_importer("ohlb").unwrap();
    assert_eq!(i.origin(), "plugin project-bundle");
    let mut options = Options::new();
    options.insert("name".into(), "Bundled".into());
    let mut p = i.import(bundle.to_string().as_bytes(), &options).unwrap();
    assert_eq!(p.line.name, "Bundled");
    assert_eq!(p.libraries.len(), 1);
    assert_eq!(p.notes, ["1 library files"]);
    let before = p
        .line
        .sections
        .iter()
        .filter(|s| s.stringing.clipped())
        .count();
    let (n, failed) = p.clip_in();
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(n, p.line.sections.len() - before);
    assert!(p.line.sections.iter().all(|s| s.stringing.clipped()));
    assert!(
        r.project_importer("ohlb")
            .unwrap()
            .import(b"{}", &Options::new())
            .unwrap_err()
            .contains("no line")
    );
}

/// An import that clips in leaves a section in the blocks whose lengths are
/// less wire than it is strung with (2026-12-29): clipped in with them,
/// nothing would tell the missing wire any more.
#[test]
fn a_section_that_lost_wire_is_not_clipped_in() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = root.join("examples/synthetic-line/synthetic-line.ohl.json");
    let mut line = ohl_line::Line::load(&example).unwrap();
    let typed = ohl_line::Stringing::tension(2000.0, 15.0);
    line.sections[0].stringing = typed.clone();
    let mut wires: Vec<std::path::PathBuf> = std::fs::read_dir(root.join("libraries/cables"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|f| {
            f.extension()
                .is_some_and(|e| e == ohl_cables::WIRE_FILE_EXTENSION)
        })
        .collect();
    wires.sort();
    let mut p = crate::projects::ImportedProject {
        line,
        libraries: crate::projects::read_library_files(&wires).unwrap(),
        notes: Vec::new(),
    };
    let (n, failed) = p.clip_in();
    assert_eq!(n, 1, "S3; S2 is clipped in already");
    assert_eq!(p.line.sections[0].stringing, typed);
    let said = |f: &String| f.starts_with("S1: no usable solution") && f.contains("equal H");
    assert!(failed.len() == 1 && said(&failed[0]), "{failed:?}");
}

/// A survey file imported as a surface keeps its points with their codes
/// (O28 question 1); the import's filter (O37) marks the points left out,
/// counts them by reason and keeps them; a mesh format refuses the filter.
#[test]
fn survey_points_are_kept_with_their_surface_and_filtered() {
    use crate::surfaces::{WhenTaken, import_into};
    use ohl_session::survey::State;
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-io-survey-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = ohl_session::Session::open(&dir.join("p.ohl")).unwrap();
    s.set_user("ann", "ann", ohl_session::Role::Admin).unwrap();
    let mut r = Registry::with_builtin();
    // A 5 × 5 grid, 10 m apart, at 400 m; a tree at 425 m, a road at 401 m.
    let mut csv = String::from("x,y,z,code\n");
    for i in 0..5 {
        for j in 0..5 {
            let (z, code) = match (i, j) {
                (2, 2) => (425.0, "TREE"),
                (1, 3) => (401.0, "ROAD12"),
                _ => (400.0, "GND"),
            };
            csv.push_str(&format!("{},{},{z},{code}\n", 10 * i, 10 * j));
        }
    }
    let file = dir.join("survey.csv");
    std::fs::write(&file, &csv).unwrap();
    // No filter: all kept, on, codes as read.
    let got = import_into(
        &mut r,
        &file,
        None,
        &Options::new(),
        &s,
        "ann",
        None,
        WhenTaken::Rename,
    )
    .unwrap();
    assert_eq!(got[0].survey, Some([25, 0, 0]));
    let kept = s.surface_survey(&got[0].name).unwrap().unwrap();
    assert_eq!(kept.points.len(), 25);
    assert_eq!(kept.points[12].code, "TREE");
    assert!(got[0].notes.iter().all(|n| !n.contains("filtered")));
    // Filtered: trees out by code, x > 35 m out by the area, z > 420 m
    // out by height (the tree is counted once, by its code).
    let mut o = Options::new();
    o.insert("codes_out".into(), "tree*".into());
    o.insert("area".into(), "-1,-1,35,100".into());
    o.insert("z_max".into(), "420".into());
    let got = import_into(
        &mut r,
        &file,
        None,
        &o,
        &s,
        "ann",
        Some("filtered"),
        WhenTaken::Rename,
    )
    .unwrap();
    assert_eq!(got[0].survey, Some([19, 0, 6]));
    assert_eq!(got[0].points, 19, "the mesh: the points kept");
    let said = got[0].notes.join(" | ");
    assert!(
        said.contains(
            "6 of 25 survey points filtered out on import (1 by their code, 5 outside the area)"
        ),
        "{said}"
    );
    let kept = s.surface_survey("filtered").unwrap().unwrap();
    assert_eq!(kept.points[12].state, State::Filtered);
    assert_eq!(kept.points[0].state, State::On);
    // Only some codes: a point without one is left out too.
    let mut o = Options::new();
    o.insert("codes_only".into(), "GND, road*".into());
    let got = import_into(
        &mut r,
        &file,
        None,
        &o,
        &s,
        "ann",
        Some("only"),
        WhenTaken::Rename,
    )
    .unwrap();
    assert_eq!(got[0].survey, Some([24, 0, 1]));
    // Refused: a bad area, heights the wrong way round, a mesh format.
    for (k, v) in [("area", "1,2,3"), ("area", "5,0,1,9"), ("z_min", "abc")] {
        let mut o = Options::new();
        o.insert(k.into(), v.into());
        assert!(import_into(&mut r, &file, None, &o, &s, "ann", None, WhenTaken::Rename).is_err());
    }
    let mut o = Options::new();
    o.insert("z_min".into(), "500".into());
    o.insert("z_max".into(), "400".into());
    assert!(import_into(&mut r, &file, None, &o, &s, "ann", None, WhenTaken::Rename).is_err());
    let obj = dir.join("m.obj");
    std::fs::write(&obj, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let mut o = Options::new();
    o.insert("z_min".into(), "1".into());
    let err = import_into(&mut r, &obj, None, &o, &s, "ann", None, WhenTaken::Rename).unwrap_err();
    assert!(err.contains("apply to survey points"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A reader that asks Stop while it works (as a user would, from the
/// window) and then reads its square anyway.
struct StoppedWhileReading;

impl crate::surfaces::SurfaceImporter for StoppedWhileReading {
    fn id(&self) -> &str {
        "stopped-obj"
    }
    fn description(&self) -> &str {
        "an OBJ reader stopped while it reads"
    }
    fn extension(&self) -> &str {
        "sobj"
    }
    fn import(
        &mut self,
        data: &[u8],
        name: &str,
        _: &Options,
    ) -> Result<Vec<ohl_terrain::formats::Mesh>, String> {
        ohl_terrain::formats::read_obj(std::str::from_utf8(data).unwrap(), name)
            .map(|m| vec![m])
            .map_err(|e| e.to_string())
    }
    fn import_watched(
        &mut self,
        data: &[u8],
        name: &str,
        options: &Options,
        progress: &ohl_terrain::Progress,
    ) -> Result<Vec<ohl_terrain::formats::Mesh>, String> {
        assert!(progress.stop());
        self.import(data, name, options)
    }
}

/// A surface import says its stages in order, the file's bytes and the
/// reader's measured to the whole; stopped (before reading, or while the
/// reader works), it keeps nothing: the project's surfaces stay as they
/// were.
#[test]
fn surface_import_progress_and_stop() {
    use crate::surfaces::{WhenTaken, import_into_watched, stage};
    use ohl_terrain::Progress;
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-io-progress-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = ohl_session::Session::open(&dir.join("p.ohl")).unwrap();
    s.set_user("ann", "ann", ohl_session::Role::Admin).unwrap();
    let mut r = Registry::with_builtin();
    r.add_surface_importer(Box::new(StoppedWhileReading));
    let o = Options::new();
    let square = "v 0 0 0\nv 10 0 0\nv 10 10 0\nv 0 10 0\nf 1 2 3\nf 1 3 4\n";
    let obj = dir.join("square.obj");
    std::fs::write(&obj, square).unwrap();
    let p = Progress::default();
    let kept = import_into_watched(
        &mut r,
        &obj,
        None,
        &o,
        &s,
        "ann",
        None,
        WhenTaken::Rename,
        &p,
    )
    .unwrap();
    assert_eq!(kept.len(), 1);
    let stages: Vec<String> = p.stages().into_iter().map(|s| s.0).collect();
    assert_eq!(
        stages,
        [
            stage::FILE.to_owned(),
            stage::DATA.to_owned(),
            format!("{} \"square\"", stage::CHECKING),
            stage::STORING.to_owned(),
        ]
    );
    let surfaces = |s: &ohl_session::Session| -> Vec<(String, u64)> {
        s.surfaces()
            .unwrap()
            .into_iter()
            .map(|i| (i.name, i.triangles))
            .collect()
    };
    let before = surfaces(&s);
    // Stopped before it starts: the file is not even read through.
    let p = Progress::default();
    assert!(p.stop());
    let e = import_into_watched(
        &mut r,
        &obj,
        None,
        &o,
        &s,
        "ann",
        None,
        WhenTaken::Rename,
        &p,
    )
    .unwrap_err();
    assert!(e.contains(ohl_terrain::progress::STOPPED), "{e}");
    assert_eq!(p.stages().last().unwrap().0, stage::FILE);
    // Stopped while the reader works: what it read is not kept.
    let stopped = dir.join("square.sobj");
    std::fs::write(&stopped, square).unwrap();
    let p = Progress::default();
    let e = import_into_watched(
        &mut r,
        &stopped,
        None,
        &o,
        &s,
        "ann",
        None,
        WhenTaken::Rename,
        &p,
    )
    .unwrap_err();
    assert!(e.contains(ohl_terrain::progress::STOPPED), "{e}");
    assert!(p.stopped());
    assert_eq!(surfaces(&s), before);
    assert_eq!(
        surfaces(&ohl_session::Session::open(&dir.join("p.ohl")).unwrap()),
        before
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder for a project's copies is new, its owner's alone, and gone
/// when it is no longer used.
#[test]
fn a_folder_of_our_own_is_new_and_private() {
    let a = super::own_folder("ohl-own-folder-test-").unwrap();
    let b = super::own_folder("ohl-own-folder-test-").unwrap();
    assert_ne!(a.path(), b.path());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(a.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
    let path = a.path().to_owned();
    std::fs::write(path.join("line.ohl"), "x").unwrap();
    drop(a);
    assert!(!path.exists());
}
