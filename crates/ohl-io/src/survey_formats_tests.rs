// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Survey points from DXF, shapefiles and KML (O37 part 2). Invented
//! coordinates.

use std::path::{Path, PathBuf};

use crate::surfaces::{Stored, WhenTaken, import_into};
use crate::{Options, Registry};

fn project(tag: &str, crs: Option<&str>) -> (PathBuf, ohl_session::Session) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-io-survey-{tag}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = ohl_session::Session::open(&dir.join("p.ohl")).unwrap();
    s.set_user("ann", "ann", ohl_session::Role::Admin).unwrap();
    if let Some(crs) = crs {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut line =
            ohl_line::Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json"))
                .unwrap();
        line.crs = crs.into();
        s.import(&line, "ann").unwrap();
    }
    (dir, s)
}

fn import(
    r: &mut Registry,
    s: &ohl_session::Session,
    file: &Path,
    name: &str,
    options: &[(&str, &str)],
) -> Result<Vec<Stored>, String> {
    let o: Options = options
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    import_into(r, file, None, &o, s, "ann", Some(name), WhenTaken::Replace)
}

/// A DXF of (group code, value) pairs.
fn dxf(entities: &[(i32, String)]) -> String {
    let mut out = String::from("  0\nSECTION\n  2\nENTITIES\n");
    for (c, v) in entities {
        out.push_str(&format!("{c:>3}\n{v}\n"));
    }
    out.push_str("  0\nENDSEC\n  0\nEOF\n");
    out
}

/// A 4 × 4 grid of points 10 m apart at 400 m (layer GND), a block
/// insertion on layer ROAD at 401 m, and `extra`.
fn grid_dxf(extra: &[(i32, String)]) -> String {
    let mut e = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            for (c, v) in [
                (0, "POINT".to_owned()),
                (8, "GND".into()),
                (10, format!("{}", 10 * i)),
                (20, format!("{}", 10 * j)),
                (30, "400".into()),
            ] {
                e.push((c, v));
            }
        }
    }
    for (c, v) in [
        (0, "INSERT"),
        (8, "ROAD"),
        (2, "MARK"),
        (10, "15"),
        (20, "15"),
        (30, "401"),
    ] {
        e.push((c, v.to_owned()));
    }
    e.extend(extra.iter().cloned());
    dxf(&e)
}

/// DXF points and insertions become survey points coded by their layer
/// (or block); a point without a height is refused, given the height of a
/// surface the user names, or left out — counted each time; a height of
/// 0 is no height unless said otherwise.
#[test]
fn dxf_points_are_a_survey_and_never_get_a_made_up_height() {
    let (dir, s) = project("dxf", None);
    let mut r = Registry::with_builtin();
    let file = dir.join("survey.dxf");
    std::fs::write(&file, grid_dxf(&[])).unwrap();
    let got = import(&mut r, &s, &file, "dxf", &[]).unwrap();
    assert_eq!(got[0].survey, Some([17, 0, 0]));
    let said = got[0].notes.join(" | ");
    assert!(
        said.contains("17 points read: 16 POINT, 1 block insertions"),
        "{said}"
    );
    let kept = s.surface_survey("dxf").unwrap().unwrap();
    assert_eq!(kept.points[16].code, "ROAD");
    let got = import(&mut r, &s, &file, "by block", &[("code_field", "block")]).unwrap();
    assert_eq!(got[0].survey, Some([17, 0, 0]));
    assert_eq!(
        s.surface_survey("by block").unwrap().unwrap().points[16].code,
        "MARK"
    );

    // One point without z, one at 0: refused, nothing stored.
    let lacking = |x: &str| {
        let mut e = vec![
            (0, "POINT".to_owned()),
            (8, "GND".into()),
            (10, x.into()),
            (20, "5".into()),
        ];
        e.extend([
            (0, "POINT".to_owned()),
            (8, "GND".into()),
            (10, "25".into()),
            (20, "25".into()),
            (30, "0".into()),
        ]);
        e
    };
    std::fs::write(&file, grid_dxf(&lacking("5"))).unwrap();
    let e = import(&mut r, &s, &file, "lacking", &[]).unwrap_err();
    assert!(
        e.contains("2 of 19 points have no height in the file — not imported"),
        "{e}"
    );
    assert!(s.surface_survey("lacking").is_err() || s.surface_survey("lacking").unwrap().is_none());
    // From the surface "dxf" (400 m at both places).
    let got = import(&mut r, &s, &file, "lacking", &[("heights_from", "dxf")]).unwrap();
    let said = got[0].notes.join(" | ");
    assert!(
        said.contains("1 point at height 0 taken as without a height"),
        "{said}"
    );
    assert!(
        said.contains(
            "2 of 19 points without a height in the file took the height of the surface \"dxf\""
        ),
        "{said}"
    );
    let kept = s.surface_survey("lacking").unwrap().unwrap();
    assert_eq!(kept.points.len(), 19);
    assert!(
        kept.points.iter().all(|p| (p.xyz[2] - 400.0).abs() < 1.01),
        "heights as the surface's"
    );
    // 0 kept as a height: one point lacking.
    let got = import(
        &mut r,
        &s,
        &file,
        "zero",
        &[("zero_is_height", "yes"), ("no_height", "leave_out")],
    )
    .unwrap();
    assert_eq!(got[0].survey, Some([18, 0, 0]));
    assert!(
        got[0]
            .notes
            .join(" | ")
            .contains("1 of 19 points without a height left out")
    );
    // Outside the surface that gives heights: refused, unless left out.
    std::fs::write(&file, grid_dxf(&lacking("500"))).unwrap();
    let e = import(&mut r, &s, &file, "far", &[("heights_from", "dxf")]).unwrap_err();
    assert!(
        e.contains("1 of 19 points have no height and lie outside the surface \"dxf\""),
        "{e}"
    );
    let got = import(
        &mut r,
        &s,
        &file,
        "far",
        &[("heights_from", "dxf"), ("no_height", "leave_out")],
    )
    .unwrap();
    assert_eq!(got[0].survey, Some([18, 0, 0]));
    // The filter of part 1 applies after the heights.
    let got = import(
        &mut r,
        &s,
        &file,
        "filtered",
        &[
            ("heights_from", "dxf"),
            ("no_height", "leave_out"),
            ("codes_out", "ROAD"),
        ],
    )
    .unwrap();
    assert_eq!(got[0].survey, Some([17, 0, 1]));
    // A mesh format refuses the heights' options.
    let obj = dir.join("m.obj");
    std::fs::write(&obj, "v 0 0 1\nv 1 0 1\nv 0 1 1\nf 1 2 3\n").unwrap();
    let e = import(&mut r, &s, &obj, "m", &[("heights_from", "dxf")]).unwrap_err();
    assert!(e.contains("heights_from applies to survey points"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A shapefile record of `shape_type` holding `content`.
fn shp_file(records: &[(i32, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (k, (t, content)) in records.iter().enumerate() {
        let len = 4 + content.len();
        body.extend(i32::try_from(k + 1).unwrap().to_be_bytes());
        body.extend(i32::try_from(len / 2).unwrap().to_be_bytes());
        body.extend(t.to_le_bytes());
        body.extend(content);
    }
    let mut out = vec![0u8; 100];
    out[0..4].copy_from_slice(&9994i32.to_be_bytes());
    out[24..28].copy_from_slice(&i32::try_from((100 + body.len()) / 2).unwrap().to_be_bytes());
    out[28..32].copy_from_slice(&1000i32.to_le_bytes());
    out.extend(body);
    out
}

fn f64s(values: &[f64]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// PointZ and MultiPointZ records with their `.dbf` codes (the column the
/// user names, else a column named code); a Point without z has no
/// height; line records are counted, not read.
#[test]
fn shapefile_points_take_their_codes_from_the_dbf() {
    use crate::gis::{Geometry, Kind, Layer};
    use crate::tables::Cell;
    // Readers alone: a multipoint's points share its record.
    let multi = {
        let mut c = f64s(&[0.0, 0.0, 10.0, 10.0]);
        c.extend(2i32.to_le_bytes());
        c.extend(f64s(&[0.0, 0.0, 10.0, 10.0, 400.0, 410.0, 400.0, 410.0]));
        c
    };
    let line = {
        let mut c = f64s(&[0.0; 4]);
        c.extend(1i32.to_le_bytes());
        c.extend(2i32.to_le_bytes());
        c.extend(0i32.to_le_bytes());
        c.extend(f64s(&[0.0, 0.0, 1.0, 1.0]));
        c
    };
    let shp = shp_file(&[(1, f64s(&[5.0, 5.0])), (18, multi), (3, line)]);
    let (points, other) = crate::shapefile::read_shp_points(&shp).unwrap();
    assert_eq!(other, 1);
    assert_eq!(points.len(), 3);
    assert!(points[0].0 == 0 && points[0].1[2].is_nan());
    assert_eq!(points[1], (1, [0.0, 0.0, 400.0]));
    assert_eq!(points[2], (1, [10.0, 10.0, 410.0]));

    // Through the import: the exporter's PointZ layer and its .dbf.
    let (dir, s) = project("shp", None);
    let mut r = Registry::with_builtin();
    let mut features = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            let code = if (i, j) == (1, 1) { "TREE" } else { "GND" };
            features.push((
                Geometry::Point([f64::from(10 * i), f64::from(10 * j), 400.0]),
                vec![Cell::Text(code.into()), Cell::Text(format!("P{i}{j}"))],
            ));
        }
    }
    let layer = Layer {
        name: "structures",
        columns: vec![("PTCODE", Kind::Text), ("NAME", Kind::Text)],
        features,
    };
    let (shp, _) = crate::shapefile::shp_shx(&layer).unwrap();
    std::fs::write(dir.join("pts.shp"), &shp).unwrap();
    std::fs::write(dir.join("pts.dbf"), crate::shapefile::dbf(&layer).unwrap()).unwrap();
    // No column named like a code: no codes, said with the columns.
    let got = import(&mut r, &s, &dir.join("pts.shp"), "plain", &[]).unwrap();
    assert_eq!(got[0].survey, Some([16, 0, 0]));
    let said = got[0].notes.join(" | ");
    assert!(
        said.contains("no code column") && said.contains("PTCODE, NAME"),
        "{said}"
    );
    let got = import(
        &mut r,
        &s,
        &dir.join("pts.shp"),
        "coded",
        &[("code_field", "ptcode")],
    )
    .unwrap();
    assert!(
        got[0]
            .notes
            .join(" | ")
            .contains("codes from the column PTCODE")
    );
    let kept = s.surface_survey("coded").unwrap().unwrap();
    assert_eq!(kept.points[5].code, "TREE");
    let e = import(
        &mut r,
        &s,
        &dir.join("pts.shp"),
        "x",
        &[("code_field", "nope")],
    )
    .unwrap_err();
    assert!(e.contains("no such column"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

const KML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<kml xmlns="http://www.opengis.net/kml/2.2"><Document>
<Placemark><name>GND</name><Point><altitudeMode>absolute</altitudeMode><coordinates>7.4400,46.9500,540.5</coordinates></Point></Placemark>
<Placemark><name>GND</name><Point><altitudeMode>absolute</altitudeMode><coordinates>7.4410,46.9500,541</coordinates></Point></Placemark>
<Placemark><name>GND</name><Point><altitudeMode>absolute</altitudeMode><coordinates>7.4405,46.9508,542</coordinates></Point></Placemark>
<Placemark><name>TREE</name><ExtendedData><Data name="kind"><value>OAK</value></Data></ExtendedData>
<Point><coordinates>7.4405,46.9503,0</coordinates></Point></Placemark>
</Document></kml>"#;

/// KML points: in WGS 84, converted into the project's system; a height
/// only from an absolute altitude (the default mode puts a point on the
/// ground: no height of its own); codes from names or an ExtendedData
/// field; refused into a project naming no system.
#[test]
fn kml_points_are_converted_and_heights_only_absolute() {
    let (dir, s) = project("kml", Some("EPSG:2056"));
    let mut r = Registry::with_builtin();
    let file = dir.join("pts.kml");
    std::fs::write(&file, KML).unwrap();
    let e = import(&mut r, &s, &file, "k", &[]).unwrap_err();
    assert!(
        e.contains("1 of 4 points have no height in the file"),
        "{e}"
    );
    let got = import(&mut r, &s, &file, "k", &[("no_height", "leave_out")]).unwrap();
    assert_eq!(got[0].survey, Some([3, 0, 0]));
    let said = got[0].notes.join(" | ");
    assert!(
        said.contains("4 points read (WGS 84): 3 with an absolute altitude")
            && said.contains("EGM96")
            && said.contains("EPSG:4326"),
        "{said}"
    );
    let kept = s.surface_survey("k").unwrap().unwrap();
    let p = kept.points[0].xyz;
    // In the national grid: about 2.60 M east, 1.20 M north.
    assert!(
        p[0] > 2_590_000.0 && p[0] < 2_610_000.0 && p[1] > 1_190_000.0 && p[1] < 1_210_000.0,
        "{p:?}"
    );
    assert_eq!(p[2], 540.5, "heights kept as given");
    // Codes from ExtendedData; the tree takes the surface's height.
    let got = import(
        &mut r,
        &s,
        &file,
        "k2",
        &[("code_field", "kind"), ("heights_from", "k")],
    )
    .unwrap();
    assert_eq!(got[0].survey, Some([4, 0, 0]));
    let kept = s.surface_survey("k2").unwrap().unwrap();
    assert_eq!(kept.points[3].code, "OAK");
    assert_eq!(kept.points[0].code, "");
    assert!(got[0].notes.join(" | ").contains("3 points without a code"));
    let _ = std::fs::remove_dir_all(&dir);
    // A project naming no system: degrees cannot be its metres.
    let (dir, s) = project("kml-none", None);
    std::fs::write(dir.join("pts.kml"), KML).unwrap();
    let e = import(
        &mut r,
        &s,
        &dir.join("pts.kml"),
        "k",
        &[("no_height", "leave_out")],
    )
    .unwrap_err();
    assert!(e.contains("longitudes and latitudes"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}
