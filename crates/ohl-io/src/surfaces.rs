// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Terrain surface (TIN) formats: built-in readers (LandXML, OBJ, survey
//! points triangulated) and those of terrain plugins (`terrain-plugin`
//! world) — to the rest of OpenOHL both look the same.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use ohl_plugins::{WasmHost, WasmTerrainPlugin};
use ohl_terrain::Progress;
use ohl_terrain::formats::Mesh;

use crate::{Options, Registry};

/// Reads terrain surfaces from a file.
pub trait SurfaceImporter {
    /// Unique id, e.g. `"landxml"`.
    fn id(&self) -> &str;
    /// One-line description.
    fn description(&self) -> &str;
    /// File extension, without the dot.
    fn extension(&self) -> &str;
    /// Where it comes from.
    fn origin(&self) -> String {
        "built-in".into()
    }
    /// The surfaces of `data`; `name`: the file's name (for surfaces
    /// without their own).
    fn import(&mut self, data: &[u8], name: &str, options: &Options) -> Result<Vec<Mesh>, String>;
    /// The survey points of `data` when the format holds points (none: a
    /// mesh format): [`import_into`] filters them, converts them into the
    /// project's system, triangulates them and keeps them with the surface
    /// (O28 question 1).
    fn survey(
        &mut self,
        _data: &[u8],
        _options: &Options,
    ) -> Option<Result<Vec<ohl_terrain::SurveyPoint>, String>> {
        None
    }
    /// The survey points of the file at `path` (its content `data`), with
    /// what the reader has to say (O37 part 2: a shapefile's `.dbf` is
    /// read beside it, a KML's system is its own). By default
    /// [`SurfaceImporter::survey`]'s points.
    fn survey_at(
        &mut self,
        _path: &Path,
        data: &[u8],
        options: &Options,
    ) -> Option<Result<SurveyRead, String>> {
        self.survey(data, options).map(|r| {
            r.map(|points| SurveyRead {
                points,
                crs: None,
                notes: Vec::new(),
            })
        })
    }
    /// [`SurfaceImporter::import`] saying in `progress` how much of
    /// `data` is read ([`Progress::measure`]) and stopping when asked. By
    /// default the stage is not measured: the reader does not say (a
    /// plugin's, DXF, shapefile, KML); a Stop asked meanwhile takes effect
    /// once it is done.
    fn import_watched(
        &mut self,
        data: &[u8],
        name: &str,
        options: &Options,
        _progress: &Progress,
    ) -> Result<Vec<Mesh>, String> {
        self.import(data, name, options)
    }
    /// [`SurfaceImporter::survey_at`] with its progress, like
    /// [`SurfaceImporter::import_watched`].
    fn survey_at_watched(
        &mut self,
        path: &Path,
        data: &[u8],
        options: &Options,
        _progress: &Progress,
    ) -> Option<Result<SurveyRead, String>> {
        self.survey_at(path, data, options)
    }
}

/// Survey points as a reader gives them (O37 part 2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurveyRead {
    /// The points, in the file's system; `z` not a number where the file
    /// gives no height ([`import_into`] refuses such a point unless a
    /// surface gives it one, or it is left out — counted either way).
    pub points: Vec<ohl_terrain::SurveyPoint>,
    /// The system the format itself names (KML: WGS 84; a zipped
    /// shapefile's `.prj`), and where it was read; the option `crs` comes
    /// before it.
    pub crs: Option<(String, &'static str)>,
    /// What the reader says: points read by kind, where the codes come
    /// from, records not read.
    pub notes: Vec<String>,
}

/// The options of a survey import on points without a height (O37 part
/// 2): `heights_from` (a surface of the project gives them their height
/// at their place), `no_height` (`refuse`, the default, or `leave_out`).
pub const HEIGHT_OPTIONS: [&str; 2] = ["heights_from", "no_height"];

fn text(data: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(data).map_err(|e| format!("not UTF-8 text: {e}"))
}

/// The maximum triangle side option (`max_edge`, m), if given.
fn max_edge(options: &Options) -> Result<Option<f64>, String> {
    options
        .get("max_edge")
        .map(|v| {
            v.parse::<f64>()
                .ok()
                .filter(|x| *x > 0.0)
                .ok_or_else(|| format!("max_edge \"{v}\": a length in m"))
        })
        .transpose()
}

struct LandXml;

impl SurfaceImporter for LandXml {
    fn id(&self) -> &str {
        "landxml"
    }
    fn description(&self) -> &str {
        "LandXML TIN surfaces (all those of the file)"
    }
    fn extension(&self) -> &str {
        "xml"
    }
    fn import(&mut self, data: &[u8], name: &str, options: &Options) -> Result<Vec<Mesh>, String> {
        self.import_watched(data, name, options, &Progress::default())
    }
    fn import_watched(
        &mut self,
        data: &[u8],
        _: &str,
        _: &Options,
        progress: &Progress,
    ) -> Result<Vec<Mesh>, String> {
        ohl_terrain::formats::read_landxml_watched(&crate::xml::decode(data)?, progress)
            .map_err(|e| e.to_string())
    }
}

struct Obj;

impl SurfaceImporter for Obj {
    fn id(&self) -> &str {
        "obj"
    }
    fn description(&self) -> &str {
        "Wavefront OBJ mesh (x east, y north, z up)"
    }
    fn extension(&self) -> &str {
        "obj"
    }
    fn import(&mut self, data: &[u8], name: &str, options: &Options) -> Result<Vec<Mesh>, String> {
        self.import_watched(data, name, options, &Progress::default())
    }
    fn import_watched(
        &mut self,
        data: &[u8],
        name: &str,
        _: &Options,
        progress: &Progress,
    ) -> Result<Vec<Mesh>, String> {
        ohl_terrain::formats::read_obj_watched(text(data)?, name, progress)
            .map(|m| vec![m])
            .map_err(|e| e.to_string())
    }
}

/// Survey points (CSV / XYZ, codes and breaklines) triangulated.
struct Points {
    id: &'static str,
    extension: &'static str,
}

impl SurfaceImporter for Points {
    fn id(&self) -> &str {
        self.id
    }
    fn description(&self) -> &str {
        "survey points triangulated (breaklines kept; option max_edge = longest side, m)"
    }
    fn extension(&self) -> &str {
        self.extension
    }
    fn import(&mut self, data: &[u8], name: &str, options: &Options) -> Result<Vec<Mesh>, String> {
        let points = ohl_terrain::read_points(text(data)?).map_err(|e| e.to_string())?;
        let t = ohl_terrain::Terrain::from_points(&points, max_edge(options)?)
            .map_err(|e| e.to_string())?;
        Ok(vec![Mesh {
            name: name.to_owned(),
            points: t.points().to_vec(),
            triangles: t.triangles().to_vec(),
        }])
    }
    fn survey(
        &mut self,
        data: &[u8],
        _: &Options,
    ) -> Option<Result<Vec<ohl_terrain::SurveyPoint>, String>> {
        Some(text(data).and_then(|t| ohl_terrain::read_points(t).map_err(|e| e.to_string())))
    }
    fn survey_at_watched(
        &mut self,
        _: &Path,
        data: &[u8],
        _: &Options,
        progress: &Progress,
    ) -> Option<Result<SurveyRead, String>> {
        Some(
            text(data)
                .and_then(|t| {
                    ohl_terrain::read_points_watched(t, progress).map_err(|e| e.to_string())
                })
                .map(|points| SurveyRead {
                    points,
                    crs: None,
                    notes: Vec::new(),
                }),
        )
    }
}

/// The options of a survey import's filter (O37): points left out are
/// kept in the project, filtered out ([`ohl_session::survey::State`]), and
/// counted; turned on later like a point turned off.
pub const FILTER_OPTIONS: [&str; 5] = ["codes_only", "codes_out", "area", "z_min", "z_max"];

/// Which survey points an import leaves out (O37): by code, by a plan
/// area, by a height range. A point is left out for the first reason that
/// holds, in that order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurveyFilter {
    /// Only points whose code matches one of these patterns (`*`, `?`,
    /// case-insensitive) are kept; a point without a code is left out
    /// too. Empty: no such filter.
    pub codes_only: Vec<String>,
    /// Points whose code matches one of these are left out.
    pub codes_out: Vec<String>,
    /// Only points inside this plan rectangle (lowest x, y, highest x, y,
    /// m, in the project's system) are kept.
    pub area: Option<[f64; 4]>,
    /// Lowest elevation kept, m.
    pub z_min: Option<f64>,
    /// Highest elevation kept, m.
    pub z_max: Option<f64>,
}

/// How many points a [`SurveyFilter`] left out, by reason.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Filtered {
    /// Points read.
    pub read: usize,
    /// Left out by their code.
    pub by_code: usize,
    /// Left out: outside the area.
    pub by_area: usize,
    /// Left out: outside the height range.
    pub by_height: usize,
}

impl Filtered {
    /// Points left out in all.
    pub fn total(&self) -> usize {
        self.by_code + self.by_area + self.by_height
    }

    /// In words (none: nothing left out).
    pub fn words(&self) -> Option<String> {
        if self.total() == 0 {
            return None;
        }
        let mut why = Vec::new();
        for (n, reason) in [
            (self.by_code, "by their code"),
            (self.by_area, "outside the area"),
            (self.by_height, "outside the height range"),
        ] {
            if n > 0 {
                why.push(format!("{n} {reason}"));
            }
        }
        Some(format!(
            "{} of {} survey points filtered out on import ({}) — kept in the project, \
             turned off: in neither the terrain nor the targets; turned on again in \
             Terrain › Survey points",
            self.total(),
            self.read,
            why.join(", ")
        ))
    }
}

impl SurveyFilter {
    /// The filter the options give (`codes_only`, `codes_out`: patterns;
    /// `area`: `xmin ymin xmax ymax`, m; `z_min`, `z_max`: m). Lists are
    /// separated by `;`, spaces or commas (the window's options field
    /// keeps commas between options).
    pub fn of(options: &Options) -> Result<Self, String> {
        let sep = |c: char| c == ';' || c == ',' || c.is_whitespace();
        let list = |k: &str| -> Vec<String> {
            options.get(k).map_or_else(Vec::new, |v| {
                v.split(sep)
                    .map(|c| c.trim().to_owned())
                    .filter(|c| !c.is_empty())
                    .collect()
            })
        };
        let number = |k: &str| -> Result<Option<f64>, String> {
            options
                .get(k)
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
                .map(|v| {
                    v.parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                        .ok_or_else(|| format!("{k} \"{v}\": a height in m"))
                })
                .transpose()
        };
        let area = match options.get("area").map(|v| v.trim()) {
            None | Some("") => None,
            Some(v) => {
                let n: Vec<f64> = v
                    .split(sep)
                    .filter(|x| !x.trim().is_empty())
                    .map(|x| x.trim().parse::<f64>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| format!("area \"{v}\": xmin ymin xmax ymax in m"))?;
                match n[..] {
                    [a, b, c, d] if a < c && b < d && n.iter().all(|x| x.is_finite()) => {
                        Some([a, b, c, d])
                    }
                    _ => {
                        return Err(format!(
                            "area \"{v}\": xmin ymin xmax ymax in m, the lowest first"
                        ));
                    }
                }
            }
        };
        let f = Self {
            codes_only: list("codes_only"),
            codes_out: list("codes_out"),
            area,
            z_min: number("z_min")?,
            z_max: number("z_max")?,
        };
        if let (Some(lo), Some(hi)) = (f.z_min, f.z_max)
            && lo > hi
        {
            return Err(format!("z_min {lo} above z_max {hi}"));
        }
        Ok(f)
    }

    /// Whether it leaves anything out.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Why `p` is left out: 0 kept, 1 its code, 2 the area, 3 the height.
    fn reason(&self, p: &ohl_terrain::SurveyPoint) -> u8 {
        let code = p.code.trim();
        let any = |list: &[String]| list.iter().any(|c| ohl_core::pattern::matches(c, code));
        if (!self.codes_only.is_empty() && (code.is_empty() || !any(&self.codes_only)))
            || (!code.is_empty() && any(&self.codes_out))
        {
            return 1;
        }
        if let Some([a, b, c, d]) = self.area
            && !(p.x >= a && p.x <= c && p.y >= b && p.y <= d)
        {
            return 2;
        }
        if self.z_min.is_some_and(|z| p.z < z) || self.z_max.is_some_and(|z| p.z > z) {
            return 3;
        }
        0
    }

    /// The points as kept (filtered ones marked so), and the counts.
    pub fn apply(
        &self,
        points: &[ohl_terrain::SurveyPoint],
    ) -> (Vec<ohl_session::survey::SurveyRow>, Filtered) {
        let mut n = Filtered {
            read: points.len(),
            ..Filtered::default()
        };
        let rows = points
            .iter()
            .map(|p| {
                let mut row = ohl_session::survey::SurveyRow::of(p);
                match self.reason(p) {
                    0 => {}
                    r => {
                        row.state = ohl_session::survey::State::Filtered;
                        *[&mut n.by_code, &mut n.by_area, &mut n.by_height][usize::from(r - 1)] +=
                            1;
                    }
                }
                row
            })
            .collect();
        (rows, n)
    }
}

/// The built-in surface formats.
pub fn register(r: &mut Registry) {
    r.add_surface_importer(Box::new(LandXml));
    r.add_surface_importer(Box::new(Obj));
    r.add_surface_importer(Box::new(Points {
        id: "points-csv",
        extension: "csv",
    }));
    r.add_surface_importer(Box::new(Points {
        id: "points-xyz",
        extension: "xyz",
    }));
    r.add_surface_importer(Box::new(crate::survey_formats::DxfPoints));
    r.add_surface_importer(Box::new(crate::survey_formats::ShpPoints));
    r.add_surface_importer(Box::new(crate::survey_formats::KmlPoints { zipped: false }));
    r.add_surface_importer(Box::new(crate::survey_formats::KmlPoints { zipped: true }));
}

/// Gives the points of `points` without a height theirs (O37 part 2): from
/// the project's surface `heights_from` (its height at the point's
/// place), else left out (`no_height=leave_out`), else refused. A point
/// outside that surface is refused too (or left out). Never a height made
/// up: the note says how many took a surface's height and how many were
/// left out.
fn give_heights(
    points: &mut Vec<ohl_terrain::SurveyPoint>,
    options: &Options,
    session: &ohl_session::Session,
) -> Result<Option<String>, String> {
    let leave_out = match options.get("no_height").map(|v| v.trim()) {
        None | Some("" | "refuse") => false,
        Some("leave_out") => true,
        Some(v) => return Err(format!("no_height \"{v}\": refuse or leave_out")),
    };
    let from = options
        .get("heights_from")
        .map(|v| v.trim())
        .filter(|v| !v.is_empty());
    let missing = points.iter().filter(|p| !p.z.is_finite()).count();
    if missing == 0 {
        return Ok(from.map(|s| {
            format!("heights_from \"{s}\" not used: every point has its height in the file")
        }));
    }
    let total = points.len();
    let mut given = 0;
    if let Some(name) = from {
        let (p, t) = session
            .surface(name)
            .map_err(|e| format!("heights_from \"{name}\": {e}"))?;
        let t = ohl_terrain::Terrain::from_mesh(p, t)
            .map_err(|e| format!("heights_from \"{name}\": {e}"))?;
        for p in points.iter_mut().filter(|p| !p.z.is_finite()) {
            if let Some(z) = t.height(p.x, p.y) {
                p.z = z;
                given += 1;
            }
        }
    }
    let left = missing - given;
    if left > 0 && !leave_out {
        return Err(match from {
            Some(name) => format!(
                "{left} of {total} points have no height and lie outside the surface \"{name}\" \
                 — not imported (no height is made up); give no_height=leave_out to import the \
                 others"
            ),
            None => format!(
                "{missing} of {total} points have no height in the file — not imported (no \
                 height is made up); give heights_from=<a surface of the project> to take the \
                 heights of that surface at their places, or no_height=leave_out to import only \
                 the points with heights"
            ),
        });
    }
    points.retain(|p| p.z.is_finite());
    if points.is_empty() {
        return Err(format!("none of the {total} points has a height"));
    }
    let mut words = Vec::new();
    if given > 0 {
        words.push(format!(
            "{given} of {total} points without a height in the file took the height of the \
             surface \"{}\" at their place",
            from.unwrap_or_default()
        ));
    }
    if left > 0 {
        words.push(format!(
            "{left} of {total} points without a height left out (not kept: no height to give \
             them)"
        ));
    }
    Ok(Some(words.join("; ")))
}

struct PluginSurfaces {
    plugin: Rc<RefCell<WasmTerrainPlugin>>,
    name: String,
    id: String,
    description: String,
    extension: String,
}

impl SurfaceImporter for PluginSurfaces {
    fn id(&self) -> &str {
        &self.id
    }
    fn description(&self) -> &str {
        &self.description
    }
    fn extension(&self) -> &str {
        &self.extension
    }
    fn origin(&self) -> String {
        format!("plugin {}", self.name)
    }
    fn import(&mut self, data: &[u8], _: &str, options: &Options) -> Result<Vec<Mesh>, String> {
        let options: Vec<(String, String)> = options
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let surfaces = self
            .plugin
            .borrow_mut()
            .import_surfaces(&self.id, data, &options)
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("plugin {}: {e}", self.name))?;
        surfaces
            .into_iter()
            .map(|s| {
                if s.points.len() % 3 != 0 || s.triangles.len() % 3 != 0 {
                    return Err(format!(
                        "plugin {}: surface {}: points or triangles not in threes",
                        self.name, s.name
                    ));
                }
                Ok(Mesh {
                    name: s.name,
                    points: s.points.as_chunks::<3>().0.to_vec(),
                    triangles: s.triangles.as_chunks::<3>().0.to_vec(),
                })
            })
            .collect()
    }
}

/// Loads the terrain plugin in `dir` and adds its formats; returns the
/// plugin's name.
pub fn register_plugin(
    registry: &mut Registry,
    host: &WasmHost,
    dir: &Path,
) -> Result<String, String> {
    let mut plugin = host.load_terrain(dir).map_err(|e| e.to_string())?;
    let name = plugin.manifest().plugin.name.clone();
    let formats = plugin.formats().map_err(|e| e.to_string())?;
    if formats.is_empty() {
        return Err(format!("plugin {name} lists no formats"));
    }
    let plugin = Rc::new(RefCell::new(plugin));
    for f in formats {
        registry.add_surface_importer(Box::new(PluginSurfaces {
            plugin: Rc::clone(&plugin),
            name: name.clone(),
            id: f.id.to_ascii_lowercase(),
            description: f.description,
            extension: f.extension.trim_start_matches('.').to_ascii_lowercase(),
        }));
    }
    Ok(name)
}

/// What [`import_into`] does with a surface whose name the project holds
/// already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhenTaken {
    /// Keep both: the new one under a free name (`name (2)`, …).
    Rename,
    /// Replace the stored one.
    Replace,
    /// Store nothing and say so.
    Refuse,
}

/// A surface stored by [`import_into`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// Its name in the project.
    pub name: String,
    /// Number of points.
    pub points: usize,
    /// Number of triangles.
    pub triangles: usize,
    /// The survey points kept with it (O28 question 1): on, turned off,
    /// filtered out (none: a mesh imported).
    pub survey: Option<[usize; 3]>,
    /// What the import warns about: the coordinate system not given in
    /// the file, triangles overlapping in plan at the same heights.
    pub notes: Vec<String>,
}

/// Overlapping triangles whose heights differ by more than this are
/// refused, m (help review 2026-12-06, question 16).
pub const OVERLAP_TOLERANCE: f64 = 0.01;

/// The warning of a surface import whose file names no coordinate system
/// (help review 2026-12-06, question 13).
pub const NOT_GIVEN: &str = "coordinate system not given in the file — taken as the project's";

/// The coordinate system a surface file names (decided 2026-12-08:
/// converted into the project's): the option `crs` (as
/// [`ohl_crs::Crs::parse`] takes it), else a LandXML file's
/// `<CoordinateSystem epsgCode="…">`, else a `.prj` file beside it (ESRI
/// WKT, [`ohl_crs::from_prj`]); with where it was read. `Err`: a `.prj`
/// that names no system the registry holds.
fn surface_file_crs(
    path: &Path,
    data: &[u8],
    options: &Options,
    id: &str,
) -> Result<Option<(String, &'static str)>, String> {
    if let Some(c) = options
        .get("crs")
        .map(|c| c.trim())
        .filter(|c| !c.is_empty())
    {
        return Ok(Some((c.to_owned(), "the option crs")));
    }
    if id == "landxml"
        && let Ok(text) = crate::xml::decode(data)
        && let Some(c) = landxml_epsg(&text)
    {
        return Ok(Some((c, "the file's CoordinateSystem")));
    }
    let prj = path.with_extension("prj");
    if prj.is_file() {
        let text = std::fs::read_to_string(&prj).map_err(|e| format!("{}: {e}", prj.display()))?;
        let spec = ohl_crs::from_prj(&text).map_err(|e| {
            format!(
                "{}: {e} — not imported: no conversion is defined for a system not identified \
                 (give the option crs=EPSG:<code>, or remove the .prj file if the surface is in \
                 the project's system)",
                prj.display()
            )
        })?;
        return Ok(Some((spec, "its .prj file")));
    }
    Ok(None)
}

/// The `epsgCode` of a LandXML file's `<CoordinateSystem>` (`EPSG:<code>`).
fn landxml_epsg(text: &str) -> Option<String> {
    let at = text.find("<CoordinateSystem")?;
    let tag = &text[at..at + text[at..].find('>')?];
    let rest = &tag[tag.find("epsgCode=")? + "epsgCode=".len()..];
    let quote = rest.chars().next().filter(|q| *q == '"' || *q == '\'')?;
    let code = rest[1..].split(quote).next()?.trim();
    (!code.is_empty() && code.chars().all(|c| c.is_ascii_digit())).then(|| format!("EPSG:{code}"))
}

/// What a surface file's system is to the project's: converted (the
/// transformation, within one datum), or a note (the same: none).
enum SurfaceCrs {
    Convert(Box<ohl_crs::Transformation>, String, bool),
    Note(Option<String>),
}

/// The surface file in `spec` (read from `from_where`) against the
/// project's plan system `ours` (empty: none). `Err`: no conversion
/// defined between the two.
fn surface_crs(spec: &str, from_where: &str, ours: &str) -> Result<SurfaceCrs, String> {
    if ours.trim().is_empty() {
        if ohl_crs::Crs::parse(spec).is_ok_and(|c| c.is_geographic()) {
            return Err(format!(
                "its coordinates are longitudes and latitudes in {} ({from_where}) and the \
                 project names no coordinate system to convert them into — not imported (set \
                 the project's coordinate system first)",
                ohl_crs::describe(spec)
            ));
        }
        return Ok(SurfaceCrs::Note(Some(format!(
            "in {} ({from_where}); the project names no coordinate system — not compared",
            ohl_crs::describe(spec)
        ))));
    }
    let theirs = ohl_crs::Crs::parse(spec);
    let project = ohl_crs::Crs::parse(ours);
    match (theirs, project) {
        (Ok(a), Ok(b)) if a == b => Ok(SurfaceCrs::Note(None)),
        (Ok(a), Ok(b)) => {
            let exact = ohl_crs::same_datum(&a, &b);
            Ok(SurfaceCrs::Convert(
                Box::new(ohl_crs::Transformation::new(&a, &b, ohl_crs::Heights::Keep)),
                spec.to_owned(),
                exact,
            ))
        }
        _ if spec.trim().eq_ignore_ascii_case(ours.trim()) => Ok(SurfaceCrs::Note(None)),
        (theirs, _) => Err(format!(
            "its coordinates are in {} ({from_where}), the project's in {} — not imported: no \
             conversion between the two is defined ({} not in the coordinate systems OpenOHL \
             holds); convert the file to the project's system first",
            ohl_crs::describe(spec),
            ohl_crs::describe(ours),
            if theirs.is_err() {
                "the file's"
            } else {
                "the project's"
            }
        )),
    }
}

/// Converts `points` by `t`; the largest plan shift, m (none: either
/// system geographic — degrees and metres not compared).
fn convert_points(
    t: &ohl_crs::Transformation,
    from: &str,
    to: &str,
    points: &mut [[f64; 3]],
) -> Result<Option<f64>, String> {
    let before: Vec<[f64; 3]> = points.to_vec();
    t.points(points)?;
    let geographic = |s: &str| ohl_crs::Crs::parse(s).is_ok_and(|c| c.is_geographic());
    if geographic(from) || geographic(to) {
        return Ok(None);
    }
    Ok(before
        .iter()
        .zip(points.iter())
        .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
        .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.max(d)))))
}

/// The plan extent of `t`: lowest x, y, highest x, y (none: no point).
fn plan_extent(t: &ohl_terrain::Terrain) -> Option<[f64; 4]> {
    let mut e: Option<[f64; 4]> = None;
    for p in t.points() {
        let x = e.get_or_insert([p[0], p[1], p[0], p[1]]);
        x[0] = x[0].min(p[0]);
        x[1] = x[1].min(p[1]);
        x[2] = x[2].max(p[0]);
        x[3] = x[3].max(p[1]);
    }
    e
}

/// Whether two plan extents share an area (touching edges do not).
fn extents_meet(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// `base`, or `base (2)`, `base (3)`… whichever is not `taken`.
pub fn free_name(base: &str, taken: &[String]) -> String {
    let mut name = base.to_owned();
    let mut k = 2;
    while taken.contains(&name) {
        name = format!("{base} ({k})");
        k += 1;
    }
    name
}

/// Reads a surface file (format: `format`, else the extension) and keeps
/// its surfaces in the project. Each is named `name` if given, else its
/// own name, else the file's; surfaces of one file never share a name
/// (`name (2)`, …). Every surface is checked before any is stored.
#[allow(clippy::too_many_arguments)]
pub fn import_into(
    registry: &mut Registry,
    path: &Path,
    format: Option<&str>,
    options: &Options,
    session: &ohl_session::Session,
    user: &str,
    name: Option<&str>,
    when_taken: WhenTaken,
) -> Result<Vec<Stored>, String> {
    import_into_watched(
        registry,
        path,
        format,
        options,
        session,
        user,
        name,
        when_taken,
        &Progress::default(),
    )
}

/// The bytes of the file at `path`, read in pieces of 8 MiB: their count
/// said in `progress` (stage [`stage::FILE`]), stopping when asked.
fn read_watched(path: &Path, progress: &Progress) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    const PIECE: u64 = 8 << 20;
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    progress.stage(stage::FILE, "bytes", Some(len));
    let mut data = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
    while (&mut file).take(PIECE).read_to_end(&mut data)? > 0 {
        progress.set(data.len() as u64);
        if progress.stopped() {
            return Err(std::io::Error::other(ohl_terrain::progress::STOPPED));
        }
    }
    Ok(data)
}

/// The stages of [`import_into_watched`], in words (the window shows
/// them).
pub mod stage {
    /// The file's bytes read (measured in bytes).
    pub const FILE: &str = "reading the file";
    /// The reader at work on the bytes: the surfaces or survey points
    /// read (measured in bytes for LandXML, OBJ, CSV/XYZ; not for DXF,
    /// shapefiles, KML and the formats of plugins).
    pub const DATA: &str = "reading the data";
    /// The points converted into the project's coordinate system.
    pub const CONVERTING: &str = "converting the coordinates";
    /// Survey points given heights, filtered and triangulated.
    pub const TRIANGULATING: &str = "triangulating the points";
    /// Each surface checked (indices, areas, overlaps).
    pub const CHECKING: &str = "checking the surface";
    /// Kept in the project (Stop no longer taken).
    pub const STORING: &str = "storing in the project";
}

/// [`import_into`] saying its stage and progress in `progress` and
/// stopping when asked — up to storing: once the surfaces are being kept
/// Stop is no longer taken ([`Progress::keeping`]), so a stopped import
/// keeps nothing and leaves the project as it was.
#[allow(clippy::too_many_arguments)]
pub fn import_into_watched(
    registry: &mut Registry,
    path: &Path,
    format: Option<&str>,
    options: &Options,
    session: &ohl_session::Session,
    user: &str,
    name: Option<&str>,
    when_taken: WhenTaken,
    progress: &Progress,
) -> Result<Vec<Stored>, String> {
    let id = crate::format_of(path, format);
    let importer = registry
        .surface_importer(&id)
        .ok_or_else(|| format!("no surface format \"{id}\""))?;
    let data = read_watched(path, progress).map_err(|e| format!("{}: {e}", path.display()))?;
    let stem = path
        .file_stem()
        .map_or("surface".into(), |s| s.to_string_lossy().into_owned());
    // The option crs, the filter and the heights' options are the host's,
    // not the reader's.
    let mut reader_options = options.clone();
    reader_options.remove("crs");
    for k in FILTER_OPTIONS.iter().chain(&HEIGHT_OPTIONS) {
        reader_options.remove(*k);
    }
    let at = |e: String| format!("{}: {e}", path.display());
    let stopped = || progress.check().map_err(|e| e.to_string());
    progress.stage(stage::DATA, "", None);
    let read = importer
        .survey_at_watched(path, &data, &reader_options, progress)
        .map(|r| r.map_err(at))
        .transpose()?;
    stopped()?;
    // The file's coordinate system against the project's (decided
    // 2026-12-08: converted into it where a conversion is defined); after
    // the option crs, the one the format names (KML: WGS 84).
    let own = read.as_ref().and_then(|r| r.crs.clone());
    let file_crs = match own {
        Some(c) if !options.get("crs").is_some_and(|c| !c.trim().is_empty()) => Some(c),
        _ => surface_file_crs(path, &data, options, importer.id())?,
    };
    let ours = if session.has_line() {
        ohl_lidar::crs::ProjectCrs::of_line(Some(session.line()), "").horizontal
    } else {
        String::new()
    };
    let crs = match &file_crs {
        None => SurfaceCrs::Note(Some(NOT_GIVEN.to_owned())),
        Some((spec, from_where)) => {
            surface_crs(spec, from_where, &ours).map_err(|e| format!("{}: {e}", path.display()))?
        }
    };
    let filter = SurveyFilter::of(options).map_err(at)?;
    let convert = |points: &mut [[f64; 3]]| -> Result<Option<String>, String> {
        Ok(match &crs {
            SurfaceCrs::Note(n) => n.clone(),
            SurfaceCrs::Convert(t, from, exact) => {
                progress.stage(stage::CONVERTING, "", None);
                let shift = convert_points(t, from, &ours, points)?;
                Some(ohl_lidar::crs::conversion_words(from, &ours, *exact, shift))
            }
        })
    };
    let mut meshes = Vec::new();
    let mut crs_notes: Vec<Option<String>> = Vec::new();
    // Survey points (O28 question 1): converted, filtered (O37), the mesh
    // triangulated from those kept, all of them kept with the surface.
    let mut surveys: Vec<Option<(ohl_session::survey::StoredSurvey, Filtered, Vec<String>)>> =
        Vec::new();
    match read {
        Some(read) => {
            let SurveyRead {
                mut points,
                mut notes,
                ..
            } = read;
            // "No data" written as a height (−9999): a point without one.
            let mut none = 0;
            for p in points
                .iter_mut()
                .filter(|p| p.z.is_finite() && !ohl_terrain::is_height(p.z))
            {
                p.z = f64::NAN;
                none += 1;
            }
            if none > 0 {
                notes.push(ohl_terrain::no_height_words(none));
            }
            let mut xyz: Vec<[f64; 3]> = points.iter().map(|p| [p.x, p.y, p.z]).collect();
            crs_notes.push(convert(&mut xyz).map_err(at)?);
            for (p, [x, y, z]) in points.iter_mut().zip(xyz) {
                (p.x, p.y, p.z) = (x, y, z);
            }
            stopped()?;
            progress.stage(stage::TRIANGULATING, "", None);
            // Points without a height (O37 part 2): a surface's, or left
            // out, or refused — before the filter, which reads heights.
            notes.extend(give_heights(&mut points, options, session).map_err(at)?);
            let (rows, filtered) = filter.apply(&points);
            let survey = ohl_session::survey::StoredSurvey {
                points: rows,
                max_edge: max_edge(&reader_options).map_err(at)?,
            };
            let t = survey.mesh().map_err(at)?;
            meshes.push(Mesh {
                name: String::new(),
                points: t.points().to_vec(),
                triangles: t.triangles().to_vec(),
            });
            surveys.push(Some((survey, filtered, notes)));
        }
        None => {
            if let Some(k) = HEIGHT_OPTIONS
                .iter()
                .find(|k| options.get(**k).is_some_and(|v| !v.trim().is_empty()))
            {
                return Err(at(format!(
                    "the option {k} applies to survey points; {} reads a mesh",
                    importer.id()
                )));
            }
            if !filter.is_empty() {
                return Err(at(format!(
                    "the filter options ({}) apply to survey points; {} reads a mesh",
                    FILTER_OPTIONS.join(", "),
                    importer.id()
                )));
            }
            meshes = importer
                .import_watched(&data, &stem, &reader_options, progress)
                .map_err(at)?;
            stopped()?;
            for m in &mut meshes {
                crs_notes.push(
                    convert(&mut m.points)
                        .map_err(|e| format!("{}: {}: {e}", path.display(), m.name))?,
                );
                surveys.push(None);
            }
        }
    }
    let source = format!(
        "{} ({})",
        path.file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        importer.id()
    );
    let infos = session.surfaces().map_err(|e| e.to_string())?;
    let existing: Vec<String> = infos.iter().map(|i| i.name.clone()).collect();
    // The plan extents of the surfaces kept, to say which a new one
    // overlaps (decided 2026-12-08: several surfaces may overlap — a
    // foundation excavation, a later design ground —, each kept apart).
    let mut extents: Vec<(String, [f64; 4])> = infos
        .iter()
        .filter_map(|i| {
            i.bounds
                .map(|(lo, hi)| (i.name.clone(), [lo[0], lo[1], hi[0], hi[1]]))
        })
        .collect();
    let mut taken = match when_taken {
        WhenTaken::Rename => existing.clone(),
        WhenTaken::Replace | WhenTaken::Refuse => Vec::new(),
    };
    let mut named = Vec::new();
    for ((m, crs_note), survey) in meshes.into_iter().zip(crs_notes).zip(surveys) {
        let base = match name.map(str::trim) {
            Some(n) if !n.is_empty() => n.to_owned(),
            _ if m.name.is_empty() => stem.clone(),
            _ => m.name.clone(),
        };
        let name = free_name(&base, &taken);
        if when_taken == WhenTaken::Refuse && existing.contains(&name) {
            return Err(format!(
                "a surface \"{name}\" exists already (replace it, or choose another name)"
            ));
        }
        stopped()?;
        progress.stage(format!("{} \"{name}\"", stage::CHECKING), "", None);
        // Checked like any surface (indices, areas).
        let t = m.terrain().map_err(|e| format!("{name}: {e}"))?;
        // Triangles overlapping in plan: two heights at one place. Said;
        // refused when the heights differ by more than 1 cm (2026-12-07).
        let overlaps = t.overlaps(OVERLAP_TOLERANCE);
        let mut notes: Vec<String> = crs_note.into_iter().collect();
        if t.no_heights() > 0 {
            notes.push(format!(
                "{}: left out with their triangles, there is no ground there",
                ohl_terrain::no_height_words(t.no_heights())
            ));
        }
        if let Some((_, f, read)) = &survey {
            notes.extend(read.iter().cloned());
            notes.extend(f.words());
        }
        if overlaps.differing > 0 {
            return Err(format!(
                "{name}: {} — {} with heights more than {:.0} cm apart: not imported (the \
                 ground there would be taken from one of them); remove the triangles above \
                 the ground (a bridge deck, a fold) and import it again",
                overlaps.words(),
                overlaps.differing,
                OVERLAP_TOLERANCE * 100.0
            ));
        }
        if !overlaps.is_empty() {
            notes.push(format!(
                "{} — kept: the heights agree within {:.0} cm",
                overlaps.words(),
                OVERLAP_TOLERANCE * 100.0
            ));
        }
        // Other surfaces under or over it (decided 2026-12-08): allowed,
        // kept apart and named; the overlap check above is within this
        // surface only.
        if let Some(e) = plan_extent(&t) {
            let replaced = |n: &str| when_taken == WhenTaken::Replace && n == name;
            let over: Vec<String> = extents
                .iter()
                .filter(|(n, x)| !replaced(n) && n != &name && extents_meet(x, &e))
                .map(|(n, _)| format!("\"{n}\""))
                .collect();
            if !over.is_empty() {
                notes.push(format!(
                    "overlaps in plan the surface(s) {} — kept apart as a surface of its own \
                     (each surface is checked for overlaps within itself only); the clearance \
                     checks keep measuring to the ground chosen for them",
                    over.join(", ")
                ));
            }
            extents.retain(|(n, _)| n != &name);
            extents.push((name.clone(), e));
        }
        taken.push(name.clone());
        named.push((name, t, notes, survey.map(|(s, ..)| s)));
    }
    // From here on what is read is kept: a Stop asked before ends the
    // import with nothing kept, one asked later is refused.
    progress.keeping().map_err(|e| e.to_string())?;
    progress.stage(
        stage::STORING,
        "surfaces",
        (named.len() > 1).then_some(named.len() as u64),
    );
    let mut out = Vec::new();
    for (name, t, notes, survey) in named {
        session
            .put_surface_with(
                user,
                &name,
                &source,
                t.points(),
                t.triangles(),
                survey.as_ref(),
            )
            .map_err(|e| e.to_string())?;
        out.push(Stored {
            name,
            points: t.num_points(),
            triangles: t.num_triangles(),
            survey: survey.map(|s| s.counts()),
            notes,
        });
        progress.add(1);
    }
    session.checkpoint().map_err(|e| e.to_string())?;
    Ok(out)
}
