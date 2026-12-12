// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Survey points from DXF, shapefiles and KML (O37 part 2), read as
//! surfaces through the survey hook of [`SurfaceImporter`]: the points
//! are kept with the surface, filtered, converted and triangulated as a
//! CSV survey's are ([`crate::surfaces::import_into`]).
//!
//! - **DXF** (`points-dxf`): every `POINT` and block insertion (`INSERT`)
//!   of the drawing's entities; the code is the layer's name (option
//!   `code_field=block`: the block's name).
//! - **Shapefile** (`points-shp`): Point(Z/M) and MultiPoint(Z/M) records
//!   of a `.shp` (its `.dbf` and `.prj` beside it) or of a zip; the code
//!   from the `.dbf` column the option `code_field` names (else a column
//!   named `code`, `pointcode`, `point_code`, `feature` or `fcode`).
//! - **KML / KMZ** (`points-kml`, `points-kmz`): every Placemark's Point
//!   in WGS 84 (KML's only system); a height only where its
//!   `altitudeMode` is `absolute`; the code is the Placemark's name
//!   (option `code_field`: an ExtendedData field).
//!
//! A point the file gives no height is never given one here: its `z` is
//! not a number, and the import refuses it unless a surface gives it one
//! (`heights_from`) or it is left out (`no_height=leave_out`), counted
//! either way. A height of exactly 0 is taken as no height (drawings and
//! globe programs put points without heights at 0) unless
//! `zero_is_height=yes`.

use std::io::Read as _;
use std::path::Path;

use ohl_terrain::SurveyPoint;
use ohl_terrain::formats::Mesh;

use crate::Options;
use crate::surfaces::{SurfaceImporter, SurveyRead};

/// The options these readers take (the host's own — `crs`, the filter,
/// `heights_from`, `no_height` — come on top).
pub const OPTIONS: [&str; 2] = ["code_field", "zero_is_height"];

/// The most bytes a KMZ's KML may unpack to.
const MAX_KML: u64 = 1 << 30;

/// Heights of exactly 0 taken as none unless `zero_is_height=yes`; the
/// note saying how many.
fn zero_heights(points: &mut [SurveyPoint], options: &Options) -> Result<Option<String>, String> {
    let keep = match options.get("zero_is_height").map(|v| v.trim()) {
        None | Some("" | "no") => false,
        Some("yes") => true,
        Some(v) => return Err(format!("zero_is_height \"{v}\": yes or no")),
    };
    if keep {
        return Ok(None);
    }
    let mut n = 0;
    for p in points.iter_mut().filter(|p| p.z == 0.0) {
        p.z = f64::NAN;
        n += 1;
    }
    Ok((n > 0).then(|| {
        format!(
            "{n} point{} at height 0 taken as without a height (drawings and globe programs \
             put points without heights at 0; option zero_is_height=yes keeps 0 as a height)",
            if n == 1 { "" } else { "s" }
        )
    }))
}

/// The surface of a survey read on its own (no project): every point
/// needs its height.
fn mesh_of(read: SurveyRead, name: &str, options: &Options) -> Result<Vec<Mesh>, String> {
    let missing = read.points.iter().filter(|p| !p.z.is_finite()).count();
    if missing > 0 {
        return Err(format!(
            "{missing} of {} points have no height: import them into a project, where a \
             surface can give them one (heights_from)",
            read.points.len()
        ));
    }
    let max_edge = options
        .get("max_edge")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|x| *x > 0.0);
    let t = ohl_terrain::Terrain::from_points(&read.points, max_edge).map_err(|e| e.to_string())?;
    Ok(vec![Mesh {
        name: name.to_owned(),
        points: t.points().to_vec(),
        triangles: t.triangles().to_vec(),
    }])
}

fn point(at: [f64; 3], code: String) -> SurveyPoint {
    SurveyPoint {
        x: at[0],
        y: at[1],
        z: at[2],
        code,
        line: String::new(),
    }
}

/// DXF points and block insertions.
pub struct DxfPoints;

impl SurfaceImporter for DxfPoints {
    fn id(&self) -> &str {
        "points-dxf"
    }
    fn description(&self) -> &str {
        "survey points of a DXF drawing (POINT and INSERT; code = layer, option \
         code_field=block)"
    }
    fn extension(&self) -> &str {
        "dxf"
    }
    fn import(&mut self, data: &[u8], name: &str, options: &Options) -> Result<Vec<Mesh>, String> {
        let read = self
            .survey_at(Path::new(name), data, options)
            .expect("a survey format")?;
        mesh_of(read, name, options)
    }
    fn survey_at(
        &mut self,
        _: &Path,
        data: &[u8],
        options: &Options,
    ) -> Option<Result<SurveyRead, String>> {
        Some((|| {
            let by_block = match options.get("code_field").map(|v| v.trim()) {
                None | Some("" | "layer") => false,
                Some("block") => true,
                Some(v) => return Err(format!("code_field \"{v}\": layer or block")),
            };
            let marks = ohl_background::dxf::read_survey_marks(data)?;
            let inserts = marks.iter().filter(|m| m.block.is_some()).count();
            let mut points: Vec<SurveyPoint> = marks
                .into_iter()
                .map(|m| {
                    let code = match (by_block, m.block) {
                        (true, Some(b)) => b,
                        _ => m.layer,
                    };
                    point(m.at, code)
                })
                .collect();
            if points.is_empty() {
                return Err("no POINT or INSERT among the drawing's entities".into());
            }
            let mut notes = vec![format!(
                "{} points read: {} POINT, {inserts} block insertions (INSERT); codes from \
                 the {}",
                points.len(),
                points.len() - inserts,
                if by_block {
                    "block names (POINT: layer names)"
                } else {
                    "layer names"
                }
            )];
            notes.extend(zero_heights(&mut points, options)?);
            Ok(SurveyRead {
                points,
                crs: None,
                notes,
            })
        })())
    }
}

/// The column names a code is looked for in when `code_field` is not
/// given (case not minded).
const CODE_COLUMNS: [&str; 5] = ["code", "pointcode", "point_code", "feature", "fcode"];

/// Shapefile points.
pub struct ShpPoints;

impl ShpPoints {
    fn read(path: &Path, data: &[u8], options: &Options) -> Result<SurveyRead, String> {
        let mut notes = Vec::new();
        let mut crs = None;
        let (shp, dbf): (Vec<u8>, Vec<u8>) = if data.starts_with(b"PK") {
            let files = crate::shapefile::zip_members(data, 2 << 30, 300)?;
            let mut stems: Vec<&str> = files
                .keys()
                .filter_map(|n| n.strip_suffix(".shp"))
                .collect();
            stems.sort_unstable();
            let stem = *stems.first().ok_or("no .shp in the zip")?;
            if stems.len() > 1 {
                notes.push(format!(
                    "{} shapefiles in the zip: the points of {stem}.shp read",
                    stems.len()
                ));
            }
            let get = |ext: &str| files.get(&format!("{stem}.{ext}")).cloned();
            if let Some(prj) = get("prj") {
                let spec = ohl_crs::from_prj(&String::from_utf8_lossy(&prj)).map_err(|e| {
                    format!(
                        "{stem}.prj: {e} — not imported: no conversion is defined for a \
                         system not identified (give the option crs=EPSG:<code>)"
                    )
                })?;
                crs = Some((spec, "the .prj file in the zip"));
            }
            (
                get("shp").unwrap_or_default(),
                get("dbf").unwrap_or_default(),
            )
        } else {
            let beside = ["dbf", "DBF"]
                .iter()
                .map(|e| path.with_extension(e))
                .find(|p| p.is_file());
            let dbf = match beside {
                Some(p) => std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?,
                None => Vec::new(),
            };
            (data.to_vec(), dbf)
        };
        let (found, other) = crate::shapefile::read_shp_points(&shp)?;
        if found.is_empty() {
            return Err("no point records (Point, PointZ, MultiPoint…) in the shapefile".into());
        }
        if other > 0 {
            notes.push(format!(
                "{other} records of lines or polygons not read (survey points come from point \
                 records)"
            ));
        }
        let (columns, rows) = if dbf.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            crate::shapefile::read_dbf(&dbf)?
        };
        let find = |name: &str| columns.iter().position(|c| c.eq_ignore_ascii_case(name));
        let column = match options
            .get("code_field")
            .map(|v| v.trim())
            .filter(|v| !v.is_empty())
        {
            Some(f) => Some(find(f).ok_or_else(|| {
                if columns.is_empty() {
                    format!("code_field \"{f}\": no .dbf file with the shapefile")
                } else {
                    format!(
                        "code_field \"{f}\": no such column (columns: {})",
                        columns.join(", ")
                    )
                }
            })?),
            None => CODE_COLUMNS.iter().find_map(|c| find(c)),
        };
        match column {
            Some(c) => notes.push(format!("codes from the column {}", columns[c])),
            None if columns.is_empty() => {
                notes.push("no .dbf file: the points have no codes (ground)".into());
            }
            None => notes.push(format!(
                "no code column: the points have no codes (ground); give code_field=<column> \
                 (columns: {})",
                columns.join(", ")
            )),
        }
        let mut points: Vec<SurveyPoint> = found
            .into_iter()
            .map(|(record, at)| {
                let code = column
                    .and_then(|c| rows.get(record).and_then(|r| r.get(c)))
                    .cloned()
                    .unwrap_or_default();
                point(at, code)
            })
            .collect();
        notes.extend(zero_heights(&mut points, options)?);
        Ok(SurveyRead { points, crs, notes })
    }
}

impl SurfaceImporter for ShpPoints {
    fn id(&self) -> &str {
        "points-shp"
    }
    fn description(&self) -> &str {
        "survey points of a shapefile (PointZ, MultiPointZ; code from the .dbf column \
         code_field)"
    }
    fn extension(&self) -> &str {
        "shp"
    }
    fn import(&mut self, data: &[u8], name: &str, options: &Options) -> Result<Vec<Mesh>, String> {
        mesh_of(Self::read(Path::new(name), data, options)?, name, options)
    }
    fn survey_at(
        &mut self,
        path: &Path,
        data: &[u8],
        options: &Options,
    ) -> Option<Result<SurveyRead, String>> {
        Some(Self::read(path, data, options))
    }
}

/// KML or KMZ placemarks' points.
pub struct KmlPoints {
    /// KMZ: a zip holding the KML.
    pub zipped: bool,
}

/// The value of ExtendedData field `field` of a placemark: `<Data
/// name="…"><value>` or `<SimpleData name="…">`.
fn extended<'a>(placemark: &'a crate::xml::Element, field: &str) -> Option<&'a str> {
    let data = placemark.child("ExtendedData")?;
    let mut found = Vec::new();
    data.descendants("Data", &mut found);
    if let Some(v) = found
        .iter()
        .find(|d| d.attr("name") == Some(field))
        .and_then(|d| d.child("value"))
    {
        return Some(v.text.trim());
    }
    found.clear();
    data.descendants("SimpleData", &mut found);
    found
        .iter()
        .find(|d| d.attr("name") == Some(field))
        .map(|d| d.text.trim())
}

/// The KML text of a KMZ: its `doc.kml`, else its first `.kml`.
fn kmz_text(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| format!("not a zip: {e}"))?;
    let mut names = Vec::new();
    for k in 0..zip.len() {
        let f = zip.by_index(k).map_err(|e| e.to_string())?;
        names.push(f.name().map_err(|e| e.to_string())?.to_string());
    }
    let name = names
        .iter()
        .find(|n| n.eq_ignore_ascii_case("doc.kml"))
        .or_else(|| {
            names
                .iter()
                .find(|n| n.to_ascii_lowercase().ends_with(".kml"))
        })
        .ok_or("no .kml in the KMZ")?
        .clone();
    let f = zip.by_name(&name).map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    f.take(MAX_KML + 1)
        .read_to_end(&mut v)
        .map_err(|e| e.to_string())?;
    if v.len() as u64 > MAX_KML {
        return Err(format!("{name} in the KMZ is larger than 1 GiB"));
    }
    Ok(v)
}

impl KmlPoints {
    fn read(&self, data: &[u8], options: &Options) -> Result<SurveyRead, String> {
        let unzipped;
        let data = if self.zipped {
            unzipped = kmz_text(data)?;
            &unzipped[..]
        } else {
            data
        };
        let field = options
            .get("code_field")
            .map(|v| v.trim())
            .filter(|v| !v.is_empty());
        let root = crate::xml::parse(&crate::xml::decode(data)?)?;
        let mut placemarks = Vec::new();
        root.descendants("Placemark", &mut placemarks);
        let mut points = Vec::new();
        // Points by their altitude mode: absolute, on the ground (the
        // default), relative to the ground; codes missing.
        let (mut absolute, mut clamped, mut relative, mut no_code) = (0, 0, 0, 0);
        for pm in placemarks {
            let code = match field {
                Some(f) => extended(pm, f),
                None => pm.child("name").map(|n| n.text.trim()),
            }
            .unwrap_or("");
            let mut found = Vec::new();
            pm.descendants("Point", &mut found);
            for pt in found {
                let Some(c) = pt.child("coordinates") else {
                    continue;
                };
                let Some(tuple) = c.text.split_whitespace().next() else {
                    continue;
                };
                let v: Vec<f64> = tuple
                    .split(',')
                    .map(|x| x.trim().parse::<f64>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| {
                        format!("Placemark \"{code}\": coordinates \"{tuple}\" not numbers")
                    })?;
                let (lon, lat) = match v[..] {
                    [lon, lat, ..] if lon.is_finite() && lat.is_finite() => (lon, lat),
                    _ => {
                        return Err(format!(
                            "Placemark \"{code}\": coordinates \"{tuple}\": longitude,latitude[,altitude]"
                        ));
                    }
                };
                let mode = pt
                    .child("altitudeMode")
                    .map(|m| m.text.trim())
                    .unwrap_or("clampToGround");
                let z = match (mode, v.get(2)) {
                    ("absolute", Some(z)) if z.is_finite() => {
                        absolute += 1;
                        *z
                    }
                    ("relativeToGround" | "relativeToSeaFloor", _) => {
                        relative += 1;
                        f64::NAN
                    }
                    _ => {
                        clamped += 1;
                        f64::NAN
                    }
                };
                if code.is_empty() {
                    no_code += 1;
                }
                points.push(point([lon, lat, z], code.to_owned()));
            }
        }
        if points.is_empty() {
            return Err("no Placemark with a Point in the KML".into());
        }
        let mut notes = vec![format!(
            "{} points read (WGS 84): {absolute} with an absolute altitude taken as their \
             height, {clamped} on the ground and {relative} relative to the ground without a \
             height of their own; codes from the {}",
            points.len(),
            field.map_or_else(
                || "Placemark names".to_owned(),
                |f| format!("ExtendedData field {f}")
            )
        )];
        if absolute > 0 {
            notes.push(
                "KML altitudes are above mean sea level (EGM96): taken as heights in the \
                 project's height system without conversion — the two can differ by a metre \
                 or more; check against a known point"
                    .into(),
            );
        }
        if no_code > 0 {
            notes.push(format!("{no_code} points without a code (ground)"));
        }
        notes.extend(zero_heights(&mut points, options)?);
        Ok(SurveyRead {
            points,
            crs: Some(("EPSG:4326".into(), "KML (always WGS 84)")),
            notes,
        })
    }
}

impl SurfaceImporter for KmlPoints {
    fn id(&self) -> &str {
        if self.zipped {
            "points-kmz"
        } else {
            "points-kml"
        }
    }
    fn description(&self) -> &str {
        if self.zipped {
            "survey points of a KMZ (zipped KML) — Placemark points with an absolute altitude"
        } else {
            "survey points of a KML — Placemark points with an absolute altitude (code = name, \
             option code_field = an ExtendedData field)"
        }
    }
    fn extension(&self) -> &str {
        if self.zipped { "kmz" } else { "kml" }
    }
    fn import(&mut self, data: &[u8], name: &str, options: &Options) -> Result<Vec<Mesh>, String> {
        mesh_of(self.read(data, options)?, name, options)
    }
    fn survey_at(
        &mut self,
        _: &Path,
        data: &[u8],
        options: &Options,
    ) -> Option<Result<SurveyRead, String>> {
        Some(self.read(data, options))
    }
}

#[cfg(test)]
#[path = "survey_formats_tests.rs"]
mod tests;
