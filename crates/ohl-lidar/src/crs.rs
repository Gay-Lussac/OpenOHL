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
//! - **another horizontal system**: refused with the reason, unless the
//!   two are one datum (a change of projection only, exact to the
//!   millimetre, [`ohl_crs::same_datum`]) and the conversion is asked for;
//! - **another height system**: refused (heights are never converted: no
//!   geoid model);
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
    /// project's: same datum, asked for.
    pub convert_from: Option<String>,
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
    Convert(String),
    Refused(String),
}

fn plan(file: &Path, f: &FileCrs, project: &ProjectCrs, convert: bool) -> Plan {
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
    let exact = matches!((&theirs, &ours), (Some(a), Some(b)) if ohl_crs::same_datum(a, b));
    if exact && convert {
        return Plan::Convert(spec);
    }
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    Plan::Refused(format!(
        "{name}: its coordinates are in {}, the project's in {} — not imported: points are \
         not converted unless asked. {}",
        words(h),
        ohl_crs::describe(&project.horizontal),
        if exact {
            "The two share one datum (a change of projection, exact to the millimetre): tick \
             Convert to the project's system to convert them."
        } else {
            "No exact conversion between the two (a datum shift): convert the file to the \
             project's system first, or move the project (Reproject project)."
        }
    ))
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
/// refused, with the reason (another system, no exact conversion or not
/// asked for; other heights; files in different systems to convert).
pub fn check<'a>(
    files: &'a [(PathBuf, FileCrs)],
    project: &ProjectCrs,
    convert: bool,
) -> Result<Checked, String> {
    let mut out = Checked::default();
    let mut groups: Vec<(String, Vec<&'a Path>)> = Vec::new();
    let mut note = |text: String, file: &'a Path| match groups.iter_mut().find(|g| g.0 == text) {
        Some(g) => g.1.push(file),
        None => groups.push((text, vec![file])),
    };
    for (path, f) in files {
        let path: &'a Path = path.as_path();
        match plan(path, f, project, convert) {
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
            Plan::Convert(spec) => match &out.convert_from {
                Some(s) if *s != spec => {
                    return Err(format!(
                        "the files are in different coordinate systems ({} and {}): import them \
                         separately",
                        ohl_crs::describe(s),
                        ohl_crs::describe(&spec)
                    ));
                }
                _ => out.convert_from = Some(spec),
            },
            Plan::Refused(why) => return Err(why),
        }
        if f.horizontal.is_none() && f.vertical.is_none() {
            continue;
        }
        // Heights: never converted.
        match (&f.vertical, project.vertical) {
            (None, _) => note(HEIGHTS_NOT_GIVEN.into(), path),
            (Some(v), Some(ours)) => match code_of(v) {
                Some(c) if c == ours => {}
                Some(_) => {
                    let name = path
                        .file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                    return Err(format!(
                        "{name}: its heights are in {}, the project's in EPSG:{ours}{} — not \
                         imported: heights are never converted (no geoid model); convert the \
                         file's heights to the project's height system first",
                        words(v),
                        if project.vertical_name.is_empty() {
                            String::new()
                        } else {
                            format!(" ({})", project.vertical_name)
                        }
                    ));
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
                    "heights in {}; the project names no height datum (Line › Terrain \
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
    /// to be converted (heights kept: never converted).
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
pub fn check_tiles(
    tiles: &[PathBuf],
    project: &ProjectCrs,
    convert: bool,
) -> Result<Checked, String> {
    let files = tiles
        .iter()
        .map(|t| file_crs(t).map(|c| (t.clone(), c)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    check(&files, project, convert)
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
        let dir = std::env::temp_dir().join(format!("ohl-lidar-crs-{}", std::process::id()));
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
        let run = |names: &[&str], p: &ProjectCrs, convert: bool| {
            check_tiles(&names.iter().map(|n| f(n)).collect::<Vec<_>>(), p, convert)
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
        // Another plan system, another datum: refused even when asked.
        for convert in [false, true] {
            let e = run(&["utm.las"], &project(), convert).unwrap_err();
            assert!(
                e.contains("EPSG:32632") && e.contains("not imported"),
                "{e}"
            );
            assert!(e.contains("No exact conversion"), "{e}");
        }
        // One datum (a WGS 84 project): refused unless asked, then converted.
        let wgs = ProjectCrs {
            horizontal: "EPSG:4326".into(),
            vertical: None,
            vertical_name: String::new(),
        };
        let e = run(&["utm.las"], &wgs, false).unwrap_err();
        assert!(e.contains("tick Convert"), "{e}");
        let c = run(&["utm.las"], &wgs, true).unwrap();
        assert_eq!(c.convert_from.as_deref(), Some("EPSG:32632"));
        // Other heights: refused, never converted.
        let e = run(&["ellipsoidal.las"], &project(), true).unwrap_err();
        assert!(e.contains("heights are never converted"), "{e}");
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
