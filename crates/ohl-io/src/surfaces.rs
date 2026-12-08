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
}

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
    fn import(&mut self, data: &[u8], _: &str, _: &Options) -> Result<Vec<Mesh>, String> {
        ohl_terrain::formats::read_landxml(&crate::xml::decode(data)?).map_err(|e| e.to_string())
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
    fn import(&mut self, data: &[u8], name: &str, _: &Options) -> Result<Vec<Mesh>, String> {
        ohl_terrain::formats::read_obj(text(data)?, name)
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
    let id = crate::format_of(path, format);
    let importer = registry
        .surface_importer(&id)
        .ok_or_else(|| format!("no surface format \"{id}\""))?;
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let stem = path
        .file_stem()
        .map_or("surface".into(), |s| s.to_string_lossy().into_owned());
    // The file's coordinate system against the project's (decided
    // 2026-12-08: converted into it where a conversion is defined).
    let file_crs = surface_file_crs(path, &data, options, importer.id())?;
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
    // The option crs is the host's, not the reader's.
    let mut reader_options = options.clone();
    reader_options.remove("crs");
    let mut meshes = importer
        .import(&data, &stem, &reader_options)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut crs_notes: Vec<Option<String>> = Vec::new();
    for m in &mut meshes {
        crs_notes.push(match &crs {
            SurfaceCrs::Note(n) => n.clone(),
            SurfaceCrs::Convert(t, from, exact) => {
                let shift = convert_points(t, from, &ours, &mut m.points)
                    .map_err(|e| format!("{}: {}: {e}", path.display(), m.name))?;
                Some(ohl_lidar::crs::conversion_words(from, &ours, *exact, shift))
            }
        });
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
    for (m, crs_note) in meshes.into_iter().zip(crs_notes) {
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
        // Checked like any surface (indices, areas).
        let t = m.terrain().map_err(|e| format!("{name}: {e}"))?;
        // Triangles overlapping in plan: two heights at one place. Said;
        // refused when the heights differ by more than 1 cm (2026-12-07).
        let overlaps = t.overlaps(OVERLAP_TOLERANCE);
        let mut notes: Vec<String> = crs_note.into_iter().collect();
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
        named.push((name, t, notes));
    }
    let mut out = Vec::new();
    for (name, t, notes) in named {
        session
            .put_surface(user, &name, &source, t.points(), t.triangles())
            .map_err(|e| e.to_string())?;
        out.push(Stored {
            name,
            points: t.num_points(),
            triangles: t.num_triangles(),
            notes,
        });
    }
    session.checkpoint().map_err(|e| e.to_string())?;
    Ok(out)
}
