// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Contour lines of a terrain surface written out (O37 part 2): a DXF
//! (R12, ASCII: a 3D `POLYLINE` per line at its height, layers
//! `CONTOUR` and `CONTOUR_INDEX`) or a zipped shapefile (`contours`:
//! PolyLineZ with the columns `ELEV` and `INDEX`, a `.prj` where the
//! project's system has one). Coordinates in the project's system, to
//! 0.1 mm. A drawing only: the heights are the levels, the lines where
//! they cut the surface's triangles ([`ohl_terrain::contours`]).

use std::fmt::Write as _;
use std::io::Write as _;

use ohl_terrain::contours::Contour;

use crate::gis::{Geometry, Kind, Layer};
use crate::tables::Cell;

/// The DXF layer of an ordinary and of an index contour.
pub const LAYERS: [&str; 2] = ["CONTOUR", "CONTOUR_INDEX"];

/// The contours as a DXF file (R12): each a 3D `POLYLINE` (closed ones
/// flagged closed, their last point not repeated), its vertices at its
/// height.
pub fn dxf(contours: &[Contour]) -> String {
    let mut out = String::new();
    let mut pair = |code: u32, value: &str| {
        let _ = write!(out, "{code:>3}\n{value}\n");
    };
    for (c, v) in [
        (0, "SECTION"),
        (2, "HEADER"),
        (9, "$ACADVER"),
        (1, "AC1009"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "TABLES"),
        (0, "TABLE"),
        (2, "LAYER"),
        (70, "2"),
    ] {
        pair(c, v);
    }
    // Ordinary contours brown (ACI 32), index contours dark red (14).
    for (name, colour) in LAYERS.iter().zip(["32", "14"]) {
        for (c, v) in [
            (0, "LAYER"),
            (2, *name),
            (70, "0"),
            (62, colour),
            (6, "CONTINUOUS"),
        ] {
            pair(c, v);
        }
    }
    for (c, v) in [
        (0, "ENDTAB"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "ENTITIES"),
    ] {
        pair(c, v);
    }
    let f = |v: f64| format!("{v:.4}");
    for line in contours {
        let layer = LAYERS[usize::from(line.index)];
        let closed = line.closed();
        let points = if closed {
            &line.points[..line.points.len() - 1]
        } else {
            &line.points[..]
        };
        let z = f(line.z);
        pair(0, "POLYLINE");
        pair(8, layer);
        pair(66, "1");
        pair(10, "0.0");
        pair(20, "0.0");
        pair(30, &z);
        // 8: a 3D polyline; 1: closed.
        pair(70, if closed { "9" } else { "8" });
        for p in points {
            pair(0, "VERTEX");
            pair(8, layer);
            pair(10, &f(p[0]));
            pair(20, &f(p[1]));
            pair(30, &z);
            pair(70, "32");
        }
        pair(0, "SEQEND");
        pair(8, layer);
    }
    pair(0, "ENDSEC");
    pair(0, "EOF");
    out
}

/// The contours as a shapefile layer `contours`: a PolyLineZ per line
/// (a closed one ending on its first point), `ELEV` its height (m) and
/// `INDEX` 1 for an index contour, else 0.
pub fn layer(contours: &[Contour]) -> Layer {
    Layer {
        name: "contours",
        columns: vec![("ELEV", Kind::Number), ("INDEX", Kind::Number)],
        features: contours
            .iter()
            .map(|c| {
                (
                    Geometry::Line(c.points.iter().map(|p| [p[0], p[1], c.z]).collect()),
                    vec![
                        Cell::Number(c.z),
                        Cell::Number(f64::from(u8::from(c.index))),
                    ],
                )
            })
            .collect(),
    }
}

/// The contours as a zipped shapefile (`contours.shp`, `.shx`, `.dbf`,
/// `.cpg`, and `.prj` when `crs` names an EPSG system OpenOHL holds the
/// WKT of). The second value: whether a `.prj` was written.
pub fn shapefile_zip(contours: &[Contour], crs: &str) -> Result<(Vec<u8>, bool), String> {
    let zipped = crate::shapefile::zip_layers(&[layer(contours)], false)?;
    let Some(wkt) = crate::safety_volume::prj(crs) else {
        return Ok((zipped, false));
    };
    // The zip written again with the .prj added.
    let mut read = zip::ZipArchive::new(std::io::Cursor::new(zipped)).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for k in 0..read.len() {
        let mut f = read.by_index(k).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| e.to_string())?.to_string();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut bytes).map_err(|e| e.to_string())?;
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    zip.start_file("contours.prj", opts)
        .map_err(|e| e.to_string())?;
    zip.write_all(wkt.as_bytes()).map_err(|e| e.to_string())?;
    Ok((zip.finish().map_err(|e| e.to_string())?.into_inner(), true))
}

#[cfg(test)]
mod tests {
    use ohl_terrain::contours::Contour;

    fn sample() -> Vec<Contour> {
        vec![
            Contour {
                z: 400.0,
                index: true,
                points: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 0.0]],
            },
            Contour {
                z: 401.0,
                index: false,
                points: vec![[1.0, 2.0], [3.0, 4.5]],
            },
        ]
    }

    /// The DXF read back by the drawings' reader: two 3D polylines on
    /// their layers at their heights, the closed one closed.
    #[test]
    fn dxf_reads_back() {
        let text = super::dxf(&sample());
        let d = ohl_background::dxf::read_dxf(text.as_bytes()).unwrap();
        assert_eq!(d.lines.len(), 2);
        let layer = |k: usize| d.layers[d.lines[k].layer as usize].name.as_str();
        assert_eq!((layer(0), layer(1)), ("CONTOUR_INDEX", "CONTOUR"));
        assert!(d.lines[0].closed && !d.lines[1].closed);
        assert_eq!(d.lines[0].points.len(), 3);
        assert!(d.lines[0].points.iter().all(|p| p[2] == 400.0));
        assert_eq!(d.lines[1].points[1], [3.0, 4.5, 401.0]);
    }

    /// The shapefile read back: polylines with their heights, the two
    /// columns, a .prj for an EPSG system and none without a system.
    #[test]
    fn shapefile_reads_back() {
        let (zipped, prj) = super::shapefile_zip(&sample(), "EPSG:2056").unwrap();
        assert!(prj);
        let files = crate::shapefile::zip_members(&zipped, 1 << 30, 10).unwrap();
        assert!(files.contains_key("contours.prj"));
        let shp = crate::shapefile::read_shp(&files["contours.shp"]).unwrap();
        match &shp[1] {
            crate::gis::Geometry::Line(l) => assert_eq!(l[1], [3.0, 4.5, 401.0]),
            other => panic!("{other:?}"),
        }
        let (columns, rows) = crate::shapefile::read_dbf(&files["contours.dbf"]).unwrap();
        assert_eq!(columns, ["ELEV", "INDEX"]);
        assert_eq!(rows[0][1].parse::<f64>().unwrap(), 1.0);
        assert_eq!(rows[1][0].parse::<f64>().unwrap(), 401.0);
        let (_, prj) = super::shapefile_zip(&sample(), "").unwrap();
        assert!(!prj);
    }
}
