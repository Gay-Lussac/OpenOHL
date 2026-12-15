// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The coordinate systems a LAS/LAZ file names, checked against the
//! project's before its points are imported (help review 2026-12-06,
//! question 13: "heights and coordinates are not converted on import").
//!
//! A file names its system in its header's records: LAS 1.4 by a WKT
//! record (`LASF_Projection`, record 2112), older files by GeoTIFF keys
//! (`LASF_Projection`, record 34735: the projected system 3072, else the
//! geographic one 2048, and the vertical system 4096). Each part —
//! horizontal and vertical — is compared with the project's:
//!
//! - **the same**: imported;
//! - **another horizontal system**: converted into the project's
//!   (decided 2026-12-08: "It should be converted to the current system if
//!   coordinates are detected from another system"), the result saying
//!   from which to which and the largest shift ([`largest_shift`]); exact
//!   to the millimetre within one datum ([`ohl_crs::same_datum`]), else
//!   through the systems' Helmert parameters (said); refused only where
//!   no conversion is defined (a system the registry does not hold);
//! - **another height system**: refused with the reason — no
//!   transformation between two height systems is defined offline
//!   (heights above a geoid ↔ ellipsoidal heights need a geoid model, not
//!   included);
//! - **not given** (or not identified): imported, with a warning — "taken
//!   as the project's".

use std::path::{Path, PathBuf};

use las::Reader;
use ohl_crs::wkt::Part;

use crate::LidarError;

/// A file without a system: the warning, in the result and the cloud's
/// notes.
pub const NOT_GIVEN: &str = "coordinate system not given in the file — taken as the project's";

/// A file naming its plan system but not its heights: the warning.
pub const HEIGHTS_NOT_GIVEN: &str = "height system not given in the file — taken as the project's";

/// The coordinate systems a file names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileCrs {
    /// Its plan coordinates' system.
    pub horizontal: Option<Part>,
    /// Its heights' system.
    pub vertical: Option<Part>,
    /// Where it was read: `WKT` or `GeoTIFF keys` (none: names none).
    pub record: Option<&'static str>,
}

/// The project's systems the files must be in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectCrs {
    /// Plan coordinates: as [`ohl_crs::Crs::parse`] takes it (empty: not
    /// given).
    pub horizontal: String,
    /// The heights' EPSG code (none: not given).
    pub vertical: Option<u32>,
    /// The heights' system in words (empty: not given).
    pub vertical_name: String,
}

impl ProjectCrs {
    /// The systems of a project's line: its `crs` (else `cloud`, the
    /// point cloud's own label, when the line names none) and its height
    /// datum.
    /// A compound `EPSG:2056+5728` gives both parts (its vertical code
    /// when the line gives no height datum's).
    pub fn of_line(line: Option<&ohl_line::Line>, cloud: &str) -> Self {
        let given = line
            .map(|l| l.crs.trim().to_owned())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| cloud.trim().to_owned());
        let (horizontal, compound_vertical) = split_compound(&given);
        let datum = line.and_then(|l| l.height_datum.as_ref());
        Self {
            horizontal,
            vertical: datum.and_then(|d| d.epsg).or(compound_vertical),
            vertical_name: datum.map(|d| d.name.clone()).unwrap_or_default(),
        }
    }
}

/// `EPSG:2056+5728` → (`EPSG:2056`, 5728); anything else as it is.
fn split_compound(spec: &str) -> (String, Option<u32>) {
    let lower = spec.to_ascii_lowercase();
    if let Some(codes) = lower.strip_prefix("epsg:")
        && let Some((h, v)) = codes.split_once('+')
        && let (Ok(h), Ok(v)) = (h.trim().parse::<u32>(), v.trim().parse::<u32>())
    {
        return (format!("EPSG:{h}"), Some(v));
    }
    (spec.to_owned(), None)
}

/// What the check found: the warnings, and the conversion to make.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checked {
    /// Warnings ("FILES: coordinate system not given in the file — taken
    /// as the project's"), each once with the files it is about.
    pub notes: Vec<String>,
    /// The files' plan system to convert from (`EPSG:<code>`), into the
    /// project's (decided 2026-12-08: whenever a conversion is defined).
    pub convert_from: Option<String>,
    /// The conversion is within one datum (exact to the millimetre);
    /// false: a datum shift through the Helmert parameters.
    pub convert_exact: bool,
    /// The files' plan system, when the project names none: the label a
    /// new point cloud may take.
    pub files_system: Option<String>,
}

/// The systems named in a file's header ([`FileCrs`]).
pub fn file_crs(path: &Path) -> Result<FileCrs, LidarError> {
    let reader =
        Reader::from_path(path).map_err(|e| LidarError::File(path.into(), e.to_string()))?;
    of_header(reader.header()).map_err(|e| LidarError::File(path.into(), e))
}

/// The systems named in a header: its WKT record, else its GeoTIFF keys.
pub fn of_header(header: &las::Header) -> Result<FileCrs, String> {
    if let Some(bytes) = header.get_wkt_crs_bytes() {
        let text = String::from_utf8_lossy(bytes);
        let parts = ohl_crs::wkt::parts(&text).unwrap_or_default();
        // A WKT record that cannot be read names a system all the same:
        // never taken as "not given".
        let unread = || Part {
            name: text.chars().take(60).collect::<String>(),
            epsg: None,
        };
        return Ok(FileCrs {
            horizontal: parts
                .horizontal
                .or_else(|| parts.vertical.is_none().then(unread)),
            vertical: parts.vertical,
            record: Some("WKT"),
        });
    }
    let Some(keys) = header.get_geotiff_crs().map_err(|e| e.to_string())? else {
        return Ok(FileCrs::default());
    };
    let value = |id: u16| {
        keys.entries
            .iter()
            .find(|k| k.id == id)
            .and_then(|k| match &k.data {
                las::crs::GeoTiffData::U16(v) => Some(*v),
                _ => None,
            })
    };
    let text = |id: u16| {
        keys.entries
            .iter()
            .find(|k| k.id == id)
            .and_then(|k| match &k.data {
                las::crs::GeoTiffData::String(s) => {
                    Some(s.trim_end_matches(['|', '\0']).trim().to_owned())
                }
                _ => None,
            })
    };
    // 0: omitted; 32767: user-defined (named by its citation); codes of
    // the registry from 1024.
    let part = |code: Option<u16>, citations: &[u16]| -> Option<Part> {
        let code = code.filter(|&c| c != 0)?;
        let name = citations.iter().find_map(|&k| text(k)).unwrap_or_default();
        Some(if (1024..32767).contains(&code) {
            Part {
                name: ohl_crs::known_code(code).map_or(name, |k| k.name.to_owned()),
                epsg: Some(u32::from(code)),
            }
        } else {
            Part {
                name: if name.is_empty() {
                    "user-defined".into()
                } else {
                    name
                },
                epsg: None,
            }
        })
    };
    let horizontal = part(value(3072), &[3073, 1026]).or_else(|| part(value(2048), &[2049, 1026]));
    let vertical = part(value(4096), &[4097]);
    Ok(FileCrs {
        record: (horizontal.is_some() || vertical.is_some()).then_some("GeoTIFF keys"),
        horizontal,
        vertical,
    })
}

/// A part in words: `EPSG:2056 (CH1903+ / LV95)`, or its name.
fn words(p: &Part) -> String {
    match (p.epsg, p.name.is_empty()) {
        (Some(c), true) => format!("EPSG:{c}"),
        (Some(c), false) => format!("EPSG:{c} ({})", p.name),
        (None, _) => format!("\"{}\" (no EPSG code)", p.name),
    }
}

/// The EPSG code of a part: given, else found by its name among the
/// registry's systems.
fn code_of(p: &Part) -> Option<u32> {
    p.epsg.or_else(|| {
        ohl_crs::from_prj(&format!("PROJCS[\"{}\"]", p.name))
            .ok()
            .and_then(|s| s.strip_prefix("EPSG:")?.parse().ok())
    })
}

/// What one file's plan system is to the project's.
enum Plan {
    Same,
    NotGiven,
    NotIdentified(String),
    /// The project names none: the file's.
    ProjectNone(String),
    /// Converted: from, within one datum.
    Convert(String, bool),
    Refused(String),
}

fn plan(file: &Path, f: &FileCrs, project: &ProjectCrs) -> Plan {
    let Some(h) = &f.horizontal else {
        return Plan::NotGiven;
    };
    let Some(code) = code_of(h) else {
        return Plan::NotIdentified(words(h));
    };
    let spec = format!("EPSG:{code}");
    if project.horizontal.trim().is_empty() {
        return Plan::ProjectNone(spec);
    }
    let theirs = ohl_crs::Crs::parse(&spec).ok();
    let ours = ohl_crs::Crs::parse(&project.horizontal).ok();
    let same = match (&theirs, &ours) {
        (Some(a), Some(b)) => a == b,
        (_, Some(b)) => b.epsg().map(u32::from) == Some(code),
        (_, None) => project.horizontal.trim().eq_ignore_ascii_case(&spec),
    };
    if same {
        return Plan::Same;
    }
    if let (Some(a), Some(b)) = (&theirs, &ours) {
        return Plan::Convert(spec, ohl_crs::same_datum(a, b));
    }
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    Plan::Refused(format!(
        "{name}: its coordinates are in {}, the project's in {} — not imported: no conversion \
         between the two is defined ({} not in the coordinate systems OpenOHL holds). Convert \
         the file to the project's system first, or move the project (Reproject project).",
        words(h),
        ohl_crs::describe(&project.horizontal),
        if theirs.is_none() {
            "the file's"
        } else {
            "the project's"
        }
    ))
}

/// The heights of a file in `file_heights` refused for a project in
/// `ours`: why, in words (no offline transformation between two height
/// systems; a geoid model for ellipsoidal heights).
fn heights_refused(name: &str, v: &Part, ours: u32, ours_name: &str) -> String {
    let ellipsoidal = v.name.to_ascii_lowercase().contains("ellips");
    format!(
        "{name}: its heights are in {}, the project's in EPSG:{ours}{} — not imported: no \
         transformation between the two height systems is defined offline in OpenOHL. {} \
         Convert the file's heights to the project's height system first (the surveyor's \
         software, or the national mapping agency's service).",
        words(v),
        if ours_name.is_empty() {
            String::new()
        } else {
            format!(" ({ours_name})")
        },
        if ellipsoidal {
            "Ellipsoidal heights differ from heights above a geoid by the geoid's height \
             (tens of metres, varying from place to place): a geoid model is needed, and none \
             is included."
        } else {
            "Two height systems differ by a height-reference model (a geoid model or a \
             height-reference surface, varying from place to place), and none is included."
        }
    )
}

/// The largest shift of the files' plan coordinates converted from `from`
/// to `to` (as [`ohl_crs::Crs::parse`] takes them), m: their header
/// extents' corners and middles converted (none: no file read, or either
/// system geographic — degrees and metres not compared). Cost: a header
/// read per file.
pub fn largest_shift(from: &str, to: &str, tiles: &[PathBuf]) -> Option<f64> {
    let (from, to) = (
        ohl_crs::Crs::parse(from).ok()?,
        ohl_crs::Crs::parse(to).ok()?,
    );
    if from.is_geographic() || to.is_geographic() {
        return None;
    }
    let t = ohl_crs::Transformation::new(&from, &to, ohl_crs::Heights::Keep);
    let mut largest: Option<f64> = None;
    for tile in tiles {
        let Ok(reader) = Reader::from_path(tile) else {
            continue;
        };
        let b = reader.header().bounds();
        let (xs, ys) = (
            [b.min.x, 0.5 * (b.min.x + b.max.x), b.max.x],
            [b.min.y, 0.5 * (b.min.y + b.max.y), b.max.y],
        );
        for x in xs {
            for y in ys {
                if let Ok(q) = t.point([x, y, 0.0]) {
                    let d = (q[0] - x).hypot(q[1] - y);
                    largest = Some(largest.map_or(d, |l: f64| l.max(d)));
                }
            }
        }
    }
    largest
}

/// The conversion in words: from which system to which, the largest
/// shift and how exact (decided 2026-12-08).
pub fn conversion_words(from: &str, to: &str, exact: bool, shift: Option<f64>) -> String {
    let shift = shift.map_or(String::new(), |s| {
        format!(", the largest shift {}", shift_words(s))
    });
    format!(
        "converted from {} to the project's {}{shift}; heights kept — {}",
        ohl_crs::describe(from),
        ohl_crs::describe(to),
        if exact {
            "one datum: a change of projection, exact to the millimetre"
        } else {
            "a datum shift through the two systems' Helmert parameters (no distortion grid). \
             NOT ON THE SAFE SIDE where the datum needs a grid: the grid's corrections are left \
             out, so positions can be off by up to about a metre (clearances measured to these \
             points with them); safe: datums without a grid (the Helmert parameters are their \
             definition), or files converted with the grid first — check against known points"
        }
    )
}

/// A shift in words: `0.412 m`, `1 234.6 m`, `2 000 123 m`.
fn shift_words(s: f64) -> String {
    if s < 10.0 {
        format!("{s:.3} m")
    } else if s < 10_000.0 {
        format!("{s:.1} m")
    } else {
        format!("{:.0} km", s / 1000.0)
    }
}

/// Files in words: `a.laz` or `3 files (a.laz, b.laz, c.laz)`, `n of m
/// files (…)` when not all.
fn files_words(files: &[&Path], of: usize) -> String {
    let names: Vec<String> = files
        .iter()
        .take(3)
        .map(|f| {
            f.file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned())
        })
        .collect();
    let more = if files.len() > 3 { ", …" } else { "" };
    match (files.len(), of) {
        (1, 1) => names.join(""),
        (n, m) if n == m => format!("{n} files ({}{more})", names.join(", ")),
        (n, m) => format!("{n} of {m} files ({}{more})", names.join(", ")),
    }
}

/// Checks the files' systems against the project's ([`Checked`]); `Err`:
/// refused, with the reason (another system without a defined
/// conversion; other heights; files in different systems to convert).
pub fn check<'a>(files: &'a [(PathBuf, FileCrs)], project: &ProjectCrs) -> Result<Checked, String> {
    let mut out = Checked::default();
    let mut groups: Vec<(String, Vec<&'a Path>)> = Vec::new();
    let mut note = |text: String, file: &'a Path| match groups.iter_mut().find(|g| g.0 == text) {
        Some(g) => g.1.push(file),
        None => groups.push((text, vec![file])),
    };
    for (path, f) in files {
        let path: &'a Path = path.as_path();
        match plan(path, f, project) {
            Plan::Same => {}
            Plan::NotGiven => {
                // One warning for both parts when the file names neither.
                if f.vertical.is_none() {
                    note(NOT_GIVEN.into(), path);
                    continue;
                }
                note(
                    "plan coordinates' system not given in the file — taken as the project's"
                        .into(),
                    path,
                );
            }
            Plan::NotIdentified(w) => note(
                format!(
                    "coordinate system {w} named in the file but not identified — taken as \
                     the project's: check it"
                ),
                path,
            ),
            Plan::ProjectNone(spec) => {
                note(
                    format!(
                        "in {}; the project names no coordinate system — not compared",
                        ohl_crs::describe(&spec)
                    ),
                    path,
                );
                match &out.files_system {
                    Some(s) if *s != spec => {
                        return Err(format!(
                            "the files are in different coordinate systems ({} and {}): import \
                             them separately",
                            ohl_crs::describe(s),
                            ohl_crs::describe(&spec)
                        ));
                    }
                    _ => out.files_system = Some(spec),
                }
            }
            Plan::Convert(spec, exact) => match &out.convert_from {
                Some(s) if *s != spec => {
                    return Err(format!(
                        "the files are in different coordinate systems ({} and {}): import them \
                         separately",
                        ohl_crs::describe(s),
                        ohl_crs::describe(&spec)
                    ));
                }
                _ => {
                    out.convert_from = Some(spec);
                    out.convert_exact = exact;
                }
            },
            Plan::Refused(why) => return Err(why),
        }
        if f.horizontal.is_none() && f.vertical.is_none() {
            continue;
        }
        // Heights: kept; another height system refused (no offline
        // transformation between two, decided 2026-12-08).
        match (&f.vertical, project.vertical) {
            (None, _) => note(HEIGHTS_NOT_GIVEN.into(), path),
            (Some(v), Some(ours)) => match code_of(v) {
                Some(c) if c == ours => {}
                Some(_) => {
                    let name = path
                        .file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                    return Err(heights_refused(&name, v, ours, &project.vertical_name));
                }
                None => note(
                    format!(
                        "height system {} named in the file but not identified — taken as the \
                         project's: check it",
                        words(v)
                    ),
                    path,
                ),
            },
            (Some(v), None) => note(
                format!(
                    "heights in {}; the project names no height datum (Project › Terrain \
                     › Coordinate system › Define…) — not compared",
                    words(v)
                ),
                path,
            ),
        }
    }
    out.notes = groups
        .into_iter()
        .map(|(text, f)| format!("{}: {text}", files_words(&f, files.len())))
        .collect();
    Ok(out)
}

impl Checked {
    /// The conversion into the project's plan system, when the files are
    /// to be converted (heights kept).
    pub fn conversion(
        &self,
        project: &ProjectCrs,
    ) -> Result<Option<ohl_crs::Transformation>, String> {
        let Some(from) = &self.convert_from else {
            return Ok(None);
        };
        let (from, to) = (
            ohl_crs::Crs::parse(from)?,
            ohl_crs::Crs::parse(&project.horizontal)?,
        );
        Ok(Some(ohl_crs::Transformation::new(
            &from,
            &to,
            ohl_crs::Heights::Keep,
        )))
    }

    /// The coordinate system a cloud is labelled with: the project's when
    /// the files are converted, the files' when neither the project nor
    /// `given` names one, else `given`.
    pub fn label(&self, project: &ProjectCrs, given: &str) -> String {
        if self.convert_from.is_some() {
            return project.horizontal.clone();
        }
        match &self.files_system {
            Some(s) if given.trim().is_empty() => s.clone(),
            _ => given.to_owned(),
        }
    }
}

/// Reads every tile's systems and checks them ([`check`]).
pub fn check_tiles(tiles: &[PathBuf], project: &ProjectCrs) -> Result<Checked, String> {
    let files = tiles
        .iter()
        .map(|t| file_crs(t).map(|c| (t.clone(), c)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    check(&files, project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use las::{Builder, Point, Vlr, Writer};

    /// A one-point LAS file with these records.
    fn write(path: &Path, version: (u8, u8), vlrs: Vec<Vlr>) {
        let mut b = Builder::from(version);
        b.vlrs = vlrs;
        let mut w = Writer::from_path(path, b.into_header().unwrap()).unwrap();
        w.write_point(Point {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            ..Default::default()
        })
        .unwrap();
        w.close().unwrap();
    }

    fn wkt(text: &str) -> Vlr {
        Vlr {
            user_id: "LASF_Projection".into(),
            record_id: 2112,
            description: String::new(),
            data: text.as_bytes().to_vec(),
        }
    }

    /// GeoTIFF keys: (key, value) pairs, values in the directory.
    fn geokeys(keys: &[(u16, u16)]) -> Vlr {
        let mut v: Vec<u16> = vec![1, 1, 0, keys.len() as u16];
        for (k, val) in keys {
            v.extend([*k, 0, 1, *val]);
        }
        Vlr {
            user_id: "LASF_Projection".into(),
            record_id: 34735,
            description: String::new(),
            data: v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        }
    }

    const LV95_LN02: &str = r#"COMPD_CS["LV95 + LN02",PROJCS["CH1903+ / LV95",AUTHORITY["EPSG","2056"]],VERT_CS["LN02 height",AUTHORITY["EPSG","5728"]]]"#;

    fn project() -> ProjectCrs {
        ProjectCrs {
            horizontal: "EPSG:2056".into(),
            vertical: Some(5728),
            vertical_name: "LN02".into(),
        }
    }

    /// Every case of the check on real headers: the same system, none,
    /// another (refused; converted when one datum and asked), other
    /// heights (refused), GeoTIFF keys of an older file.
    #[test]
    fn files_are_checked_against_the_project() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-lidar-crs-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = |n: &str| dir.join(n);
        write(&f("same.las"), (1, 4), vec![wkt(LV95_LN02)]);
        write(&f("none.las"), (1, 4), vec![]);
        write(
            &f("plan-only.las"),
            (1, 4),
            vec![wkt(r#"PROJCS["CH1903+ / LV95",AUTHORITY["EPSG","2056"]]"#)],
        );
        write(
            &f("utm.las"),
            (1, 4),
            vec![wkt(
                r#"PROJCS["WGS 84 / UTM zone 32N",AUTHORITY["EPSG","32632"]]"#,
            )],
        );
        write(
            &f("ellipsoidal.las"),
            (1, 4),
            vec![wkt(
                r#"COMPD_CS["x",PROJCS["CH1903+ / LV95",AUTHORITY["EPSG","2056"]],VERT_CS["other heights",AUTHORITY["EPSG","5729"]]]"#,
            )],
        );
        write(
            &f("geotiff.las"),
            (1, 2),
            vec![geokeys(&[(1024, 1), (3072, 2056), (4096, 5728)])],
        );
        // Read from the headers.
        let c = file_crs(&f("same.las")).unwrap();
        assert_eq!(c.horizontal.as_ref().unwrap().epsg, Some(2056));
        assert_eq!(c.vertical.as_ref().unwrap().epsg, Some(5728));
        assert_eq!(c.record, Some("WKT"));
        let c = file_crs(&f("geotiff.las")).unwrap();
        assert_eq!(c.horizontal.as_ref().unwrap().epsg, Some(2056));
        assert_eq!(c.horizontal.unwrap().name, "CH1903+ / LV95");
        assert_eq!(c.vertical.unwrap().epsg, Some(5728));
        assert_eq!(c.record, Some("GeoTIFF keys"));
        assert_eq!(file_crs(&f("none.las")).unwrap(), FileCrs::default());
        let run = |names: &[&str], p: &ProjectCrs, _: bool| {
            check_tiles(&names.iter().map(|n| f(n)).collect::<Vec<_>>(), p)
        };
        // The same: nothing said.
        assert_eq!(
            run(&["same.las", "geotiff.las"], &project(), false).unwrap(),
            Checked::default()
        );
        // None given: imported, warned.
        let c = run(&["none.las"], &project(), false).unwrap();
        assert_eq!(c.notes, vec![format!("none.las: {NOT_GIVEN}")]);
        // Plan given, heights not.
        let c = run(&["plan-only.las", "same.las"], &project(), false).unwrap();
        assert_eq!(
            c.notes,
            vec![format!("1 of 2 files (plan-only.las): {HEIGHTS_NOT_GIVEN}")]
        );
        // Another plan system, another datum (decided 2026-12-08):
        // converted through the Helmert parameters, said.
        let c = run(&["utm.las"], &project(), false).unwrap();
        assert_eq!(c.convert_from.as_deref(), Some("EPSG:32632"));
        assert!(!c.convert_exact);
        // The largest shift, from the header's extent: an invented point
        // at UTM 32N (1, 2) lands kilometres away in LV95's numbers.
        let s = largest_shift("EPSG:32632", "EPSG:2056", &[f("utm.las")]).unwrap();
        assert!(s > 1000.0, "{s}");
        assert_eq!(
            largest_shift("EPSG:32632", "EPSG:4326", &[f("utm.las")]),
            None
        );
        let w = conversion_words("EPSG:32632", "EPSG:2056", false, Some(s));
        assert!(
            w.contains("converted from") && w.contains("the largest shift"),
            "{w}"
        );
        assert!(
            w.contains("NOT ON THE SAFE SIDE where the datum needs a grid"),
            "{w}"
        );
        let w = conversion_words("EPSG:32632", "EPSG:4326", true, None);
        assert!(w.contains("exact to the millimetre"), "{w}");
        // One datum (a WGS 84 project): converted, exact.
        let wgs = ProjectCrs {
            horizontal: "EPSG:4326".into(),
            vertical: None,
            vertical_name: String::new(),
        };
        let c = run(&["utm.las"], &wgs, false).unwrap();
        assert_eq!(c.convert_from.as_deref(), Some("EPSG:32632"));
        assert!(c.convert_exact);
        // A system without a defined conversion: refused, said why.
        let odd = ProjectCrs {
            horizontal: "+proj=nonsense".into(),
            vertical: None,
            vertical_name: String::new(),
        };
        let e = run(&["utm.las"], &odd, false).unwrap_err();
        assert!(
            e.contains("no conversion") && e.contains("not imported"),
            "{e}"
        );
        // Other heights: refused with the reason (no offline
        // transformation; a height-reference model needed).
        let e = run(&["ellipsoidal.las"], &project(), true).unwrap_err();
        assert!(
            e.contains("no transformation between the two height systems"),
            "{e}"
        );
        assert!(e.contains("none is included"), "{e}");
        // A compound project system gives both parts.
        let p = ProjectCrs::of_line(None, "EPSG:2056+5728");
        assert_eq!(
            (p.horizontal.as_str(), p.vertical),
            ("EPSG:2056", Some(5728))
        );
        assert_eq!(run(&["same.las"], &p, false).unwrap(), Checked::default());
        assert!(run(&["ellipsoidal.las"], &p, false).is_err());
        // A project without a system: the files' taken as the label.
        let c = run(&["same.las"], &ProjectCrs::default(), false).unwrap();
        assert_eq!(c.files_system.as_deref(), Some("EPSG:2056"));
        assert!(
            c.notes[0].contains("the project names no coordinate system"),
            "{:?}",
            c.notes
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
