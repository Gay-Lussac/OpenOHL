// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl report`: the reports of a line as documents ([`ohl_reports`]) —
//! the line summary, the criteria report and the structure heights, as a
//! printable HTML page, their main table as CSV, and their points and
//! lines as KML and shapefiles. Reads the line and solves the one weather
//! case of the spans' points as `ohl line` does.

use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use ohl_reports::criteria::CriteriaFile;
use ohl_reports::summary::{CaseShapes, SummaryOptions};
use ohl_reports::{Ground, Run, gis};

use crate::analysis_run::{ModelArgs, load_with_structures};

/// Which report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Kind {
    /// The line summary: statistics, structures, the spans' attachment,
    /// mid and low points in one weather case with the ground under
    /// them, the sections with their sagging data and wire lengths, the
    /// circuits.
    Summary,
    /// The criteria: weather cases, final conditions, rule files, load
    /// cases, settings.
    Criteria,
    /// The structure heights, flagged above --height-limit.
    Heights,
}

/// `ohl report`.
#[derive(Args)]
pub struct ReportArgs {
    /// The report: summary, criteria or heights.
    #[arg(value_enum)]
    pub kind: Kind,
    #[command(flatten)]
    pub model: ModelArgs,
    /// Weather case file (.ohlwc): the cases (summary: of the spans'
    /// points; criteria: listed).
    #[arg(long)]
    pub weather: Option<PathBuf>,
    /// Summary: the weather case of the spans' points, by name (default:
    /// the first of --weather).
    #[arg(long)]
    pub case: Option<String>,
    /// A section of the summary, by id (repeatable; with --circuit: every
    /// section either takes; none: every section).
    #[arg(long)]
    pub section: Vec<String>,
    /// The sections of a circuit, by name (repeatable).
    #[arg(long)]
    pub circuit: Vec<String>,
    /// Survey points (CSV / XYZ) for the ground (default for a project:
    /// its surface of the checks, else its active surface; none: no
    /// ground).
    #[arg(long)]
    pub terrain: Option<PathBuf>,
    /// A terrain surface stored in the project, by name, as the ground.
    #[arg(long, conflicts_with = "terrain")]
    pub surface: Option<String>,
    /// Summary: leave out the sagging data (one Sagging panel table per
    /// section).
    #[arg(long)]
    pub no_sagging: bool,
    /// Summary: leave out the wire lengths (one still-air solve per
    /// section).
    #[arg(long)]
    pub no_wire_lengths: bool,
    /// Heights: the limit above the ground, m, above which a structure is
    /// flagged (aviation marking; none: not checked, said).
    #[arg(long)]
    pub height_limit: Option<f64>,
    /// Criteria: a rule file (.ohlr; repeatable; default: every .ohlr
    /// file next to the line or project file).
    #[arg(long)]
    pub rules: Vec<PathBuf>,
    /// Criteria: the load case file (.ohllc; default: the one .ohllc file
    /// next to the line, if there is one).
    #[arg(long)]
    pub load_cases: Option<PathBuf>,
    /// Write the report as a printable HTML page here.
    #[arg(long)]
    pub html: Option<PathBuf>,
    /// Write its main table as CSV here (summary: the spans, else the
    /// sections; heights: the structures).
    #[arg(long)]
    pub csv: Option<PathBuf>,
    /// Write its points and lines as KML here (WGS84, from the line's
    /// coordinate system).
    #[arg(long)]
    pub kml: Option<PathBuf>,
    /// Write its points and lines as zipped shapefiles here (the line's
    /// coordinates).
    #[arg(long)]
    pub shapefile: Option<PathBuf>,
    /// Threads (sections side by side; default: half the computer's).
    #[arg(long)]
    pub threads: Option<usize>,
}

/// Writes `bytes` to `path`, said.
fn write(path: &Option<PathBuf>, bytes: &[u8]) -> Result<(), String> {
    if let Some(p) = path {
        std::fs::write(p, bytes).map_err(|e| format!("{}: {e}", p.display()))?;
        println!("wrote {}", p.display());
    }
    Ok(())
}

/// The files next to `file` ending in `.ext`, sorted.
fn next_to(file: &Path, ext: &str) -> Vec<PathBuf> {
    let dir = ohl_core::files::dir_of(file);
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|r| {
            r.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ext))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// The ground: survey points, a surface named, or the project's surface
/// of the checks or active surface; none.
fn ground(a: &ReportArgs) -> Result<Option<(ohl_terrain::Terrain, String)>, String> {
    if let Some(p) = &a.terrain {
        let t = ohl_terrain::Terrain::load(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let name = p
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        return Ok(Some((t, format!("survey file {name}"))));
    }
    let project = a.model.file.extension().and_then(|e| e.to_str()) == Some("ohl");
    if !project {
        if a.surface.is_some() {
            return Err("--surface: a project file holds the surfaces".into());
        }
        return Ok(None);
    }
    let session = crate::project::open_read_only(&a.model.file)?;
    crate::zones_run::stored_ground(&session, a.surface.as_deref())
}

/// `ohl report`.
pub fn run(a: &ReportArgs) -> Result<(), String> {
    let mut l = load_with_structures(&a.model)?;
    let cases = match &a.weather {
        Some(w) => {
            let set = ohl_weather::WeatherCases::load(w)?;
            l.line.set_weather_cases(&set.cases);
            set.cases
        }
        None => Vec::new(),
    };
    let (line, library) = (&l.line, &l.library);
    let fallback = a
        .model
        .file
        .file_name()
        .map_or("line".into(), |n| n.to_string_lossy().into_owned());
    let title = ohl_reports::title_of(line, &fallback);
    let date = ohl_drawing::today();
    let started = std::time::Instant::now();
    let (document, layers, csv) = match a.kind {
        Kind::Criteria => {
            let rules = if a.rules.is_empty() {
                next_to(&a.model.file, "ohlr")
            } else {
                a.rules.clone()
            };
            let files: Vec<CriteriaFile> = rules
                .into_iter()
                .map(|path| CriteriaFile {
                    label: "Rule file".into(),
                    path,
                })
                .collect();
            let load_cases = a.load_cases.clone().or_else(|| {
                let v = next_to(&a.model.file, "ohllc");
                (v.len() == 1).then(|| v[0].clone())
            });
            let source = a
                .weather
                .as_ref()
                .map_or("no weather case file given".into(), |w| {
                    w.display().to_string()
                });
            let d = ohl_reports::criteria::document(
                &ohl_reports::criteria::Inputs {
                    line,
                    weather: &cases,
                    weather_source: &source,
                    rule_files: &files,
                    load_cases: load_cases.as_deref(),
                },
                &title,
                &date,
            );
            println!(
                "criteria: {} weather cases, {} rule files, load cases {}",
                cases.len(),
                files.len(),
                load_cases
                    .as_ref()
                    .map_or("none".into(), |p| p.display().to_string())
            );
            (d, None, None)
        }
        Kind::Heights => {
            let g = ground(a)?;
            let h = ohl_reports::heights::heights(
                line,
                None,
                g.as_ref().map(|(t, w)| Ground {
                    terrain: t,
                    words: w,
                }),
                a.height_limit,
                "given with --height-limit",
            );
            match h.limit {
                Some(limit) => {
                    println!("{} structures, {} above {limit} m", h.rows.len(), h.above())
                }
                None => println!(
                    "{} structures; no --height-limit: not checked",
                    h.rows.len()
                ),
            }
            let csv = ohl_reports::heights::table(&h).csv();
            (
                ohl_reports::heights::document(&h, &title, &date),
                Some(gis::heights_layers(&h)),
                Some(csv),
            )
        }
        Kind::Summary => {
            let g = ground(a)?;
            let ids = chosen(a, line)?;
            let case = match (&a.case, cases.first()) {
                (Some(name), _) => Some(
                    cases
                        .iter()
                        .find(|c| &c.name == name)
                        .ok_or_else(|| format!("--case {name}: not in --weather"))?,
                ),
                (None, first) => first,
            };
            let shapes: Vec<ohl_line::solve::SectionShape> = match case {
                Some(c) => {
                    let t = std::time::Instant::now();
                    let s: Vec<_> = ohl_line::solve::solve_line(line, library, c)
                        .into_iter()
                        .filter_map(Result::ok)
                        .collect();
                    println!(
                        "solved {} of {} sections in {} in {:.1?}",
                        s.len(),
                        line.sections.len(),
                        c.name,
                        t.elapsed()
                    );
                    s
                }
                None => {
                    println!("no --weather: the spans' points are not in the summary");
                    Vec::new()
                }
            };
            let threads = a
                .threads
                .unwrap_or_else(ohl_construction::default_threads)
                .max(1);
            let s = ohl_reports::summary::summary(
                &ohl_reports::summary::Inputs {
                    line,
                    library,
                    sections: &ids,
                    case: case.map(|c| CaseShapes {
                        case: c,
                        shapes: &shapes,
                    }),
                    ground: g.as_ref().map(|(t, w)| Ground {
                        terrain: t,
                        words: w,
                    }),
                },
                SummaryOptions {
                    sagging: !a.no_sagging,
                    wire_lengths: !a.no_wire_lengths,
                },
                &Run {
                    threads,
                    ..Run::default()
                },
            );
            println!(
                "summary: {} structures, {} sections, {} spans in the case",
                s.structures.len(),
                s.sections.len(),
                s.spans.len()
            );
            for (what, value) in &s.statistics {
                println!("  {what}: {value}");
            }
            let csv = if case.is_some() {
                ohl_reports::summary::spans_table(&s).csv()
            } else {
                ohl_reports::summary::sections_table(&s).csv()
            };
            (
                ohl_reports::summary::document(&s, &title, &date),
                Some(gis::summary_layers(&s)),
                Some(csv),
            )
        }
    };
    println!("made in {:.1?}", started.elapsed());
    write(&a.html, document.html().as_bytes())?;
    if let Some(csv) = &csv {
        write(&a.csv, csv.as_bytes())?;
    } else if a.csv.is_some() {
        return Err("--csv: the criteria report has no table to write alone (--html)".into());
    }
    match &layers {
        Some(layers) => {
            if a.kml.is_some() {
                let what = format!("{} — {date}", document.what);
                write(
                    &a.kml,
                    gis::kml(layers, &line.crs, &title, &what)?.as_bytes(),
                )?;
            }
            if a.shapefile.is_some() {
                write(&a.shapefile, &gis::shapefiles(layers, &line.crs)?)?;
            }
        }
        None if a.kml.is_some() || a.shapefile.is_some() => {
            return Err("--kml, --shapefile: the criteria report has no points or lines".into());
        }
        None => {}
    }
    Ok(())
}

/// The sections asked, in the line's order.
fn chosen(a: &ReportArgs, line: &ohl_line::Line) -> Result<Vec<String>, String> {
    for id in &a.section {
        if !line.sections.iter().any(|s| &s.id == id) {
            return Err(format!("no section {id}"));
        }
    }
    let all = a.section.is_empty() && a.circuit.is_empty();
    let ids: Vec<String> = line
        .sections
        .iter()
        .filter(|s| all || a.section.contains(&s.id) || a.circuit.contains(&s.circuit_name))
        .map(|s| s.id.clone())
        .collect();
    if ids.is_empty() {
        return Err("no section taken (--section, --circuit)".into());
    }
    Ok(ids)
}
