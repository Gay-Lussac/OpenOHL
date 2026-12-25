// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl report`: the reports of a line as documents ([`ohl_reports`]) —
//! the line summary, the criteria report, the structure heights and the
//! clearance report, as a printable HTML page, their main table as CSV,
//! and their points and lines as KML and shapefiles. Reads the line and
//! solves the one weather case of the spans' points as `ohl line` does;
//! the clearance report runs the check as `ohl zones` does, the wire
//! clearance report as `ohl line --rules` does, the internal clearance
//! report as `ohl internal` does.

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
    /// The structure heights and the wires' heights above the ground,
    /// flagged above --height-limit (else the rule files' `[aviation]`).
    Heights,
    /// The clearance report: the findings of a vertical or radial
    /// clearance check (`ohl zones`, --rules) with a cross-section drawn
    /// at each.
    Clearances,
    /// The wire clearance report: the findings of the wire clearance
    /// check (`ohl line --rules`: between the wires, to other lines
    /// (--other-line), the ground and points) with a cross-section drawn
    /// at each.
    Wires,
    /// The internal clearance report: the rows of the internal clearance
    /// check (`ohl internal`, --rules with `[[internal_rule]]`) with a
    /// view to scale at the worst.
    Internal,
}

/// `ohl report`.
#[derive(Args)]
pub struct ReportArgs {
    /// The report: summary, criteria, heights, clearances, wires or
    /// internal.
    #[arg(value_enum)]
    pub kind: Kind,
    #[command(flatten)]
    pub model: ModelArgs,
    /// Weather case file (.ohlwc): the cases (summary: of the spans'
    /// points; criteria: listed; clearances: as `ohl zones --weather`).
    #[arg(long)]
    pub weather: Option<PathBuf>,
    /// Summary: the weather case of the spans' points, by name (default:
    /// the first of --weather). Heights: the case of the wires (default:
    /// the coldest of --weather without wind and ice). Clearances: the
    /// case checked (`*` `?`; default every case of the rules).
    #[arg(long)]
    pub case: Option<String>,
    /// Wires: another line's file (.ohl.json; repeatable), its wires the
    /// targets of the rules to other lines (as `ohl line --other-line`).
    #[arg(long)]
    pub other_line: Vec<PathBuf>,
    /// clearances, wires, internal, summary: take the structures' local
    /// conditions, their factors on the wind and the ice of their spans, as
    /// **Use local conditions** in OHL-Design (also taken when the rule
    /// file says `local = true` under `[check]`).
    #[arg(long)]
    pub local: bool,
    /// Clearances: the measure checked when the rule file has both:
    /// vertical or radial.
    #[arg(long)]
    pub measure: Option<String>,
    /// Clearances: the point cloud (as `ohl zones --cloud`; default: the
    /// project's own).
    #[arg(long)]
    pub cloud: Option<String>,
    /// Clearances: read no point cloud (the ground only).
    #[arg(long, conflicts_with = "cloud")]
    pub no_cloud: bool,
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
    /// Heights: the limit above the ground, m, above which a structure or
    /// a wire is flagged (aviation marking; overrides the rule files'
    /// `[aviation]` limit; none at all: not checked, said).
    #[arg(long)]
    pub height_limit: Option<f64>,
    /// Criteria: a rule file (.ohlr; repeatable; default: every .ohlr
    /// file next to the line or project file); heights: the rule files
    /// whose `[aviation]` limit is taken (the lowest; the same default).
    /// Clearances: the one rule
    /// file checked (as `ohl zones --rules`; for a project also one of
    /// its own by name).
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
    // (The clearance check reads its weather cases itself, as `ohl
    // zones`: for a project also one of its own by name.)
    let cases = match a.weather.as_ref().filter(|_| a.kind != Kind::Clearances) {
        Some(w) => {
            let set = ohl_weather::WeatherCases::load(w)?;
            crate::reference_run::give_weather(&mut l.line, &set.cases);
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
        Kind::Clearances => {
            let c = crate::zones_run::run_full(&zones_args(a)?)?;
            let classes: Vec<(u8, String)> = c
                .scheme
                .classes
                .iter()
                .map(|d| (d.code, d.name.clone()))
                .collect();
            let source = format!("ohl zones --rules {}", a.rules[0].display());
            let inp = ohl_reports::clearances::Inputs {
                line: &c.line,
                result: &c.result,
                measure: c.measure,
                classes: &classes,
                source: &source,
            };
            let rows = ohl_reports::clearances::rows(&inp);
            println!(
                "clearances: {}; cross-sections made in {:.1?}",
                ohl_reports::clearances::verdict(&inp),
                c.result.cutting
            );
            (
                ohl_reports::clearances::document(&inp, &title, &date),
                Some(gis::clearance_layers(&rows)),
                Some(ohl_reports::clearances::table(&rows).csv()),
            )
        }
        Kind::Wires => {
            let rules = a
                .rules
                .first()
                .ok_or("--rules: the rule file of the wire clearances")?;
            let chosen: Vec<ohl_weather::WeatherCase> = match &a.case {
                Some(name) => cases
                    .iter()
                    .filter(|c| ohl_weather::name_matches(name, &c.name))
                    .cloned()
                    .collect(),
                None => cases.clone(),
            };
            if chosen.is_empty() {
                return Err("--weather (and --case): no weather case to check".into());
            }
            let libs = crate::project::Libraries::resolve(
                &a.model.file,
                crate::project::GivenLibraries {
                    cables: a.model.library.as_deref(),
                    structures: a.model.structures.as_deref(),
                    insulators: a.model.insulators.as_deref(),
                    sections: None,
                },
            )?;
            let mut p = crate::clearance_run::prepare(
                line,
                &crate::clearance_run::Options {
                    terrain: a.terrain.as_deref(),
                    lidar: None,
                    pointcloud: a.cloud.as_deref().filter(|_| !a.no_cloud),
                    lidar_classes: None,
                    ground_role: "ground",
                    corridor: 60.0,
                    max_edge: 50.0,
                    thin: None,
                    rules: Some(rules),
                    clearance: None,
                    other_lines: &a.other_line,
                    structures: &libs.structures,
                    insulators: &libs.insulators,
                    project: (a.model.file.extension().and_then(|e| e.to_str()) == Some("ohl"))
                        .then_some(a.model.file.as_path()),
                },
            )?;
            p.see_cases(&cases);
            let (checked, _, mut local) = p.take_local(line, &chosen, a.local);
            let line = &checked;
            local.extend(ohl_clearance::solve_notes::of(
                line,
                Some(library),
                [],
                ohl_clearance::solve_notes::Check {
                    every_set: true,
                    ..ohl_clearance::solve_notes::Check::below(
                        &ohl_clearance::calculation::of_rules(p.rules()),
                    )
                },
            ));
            let mut c = crate::clearance_run::check_cases(line, library, &chosen, &mut p)?;
            for n in &local {
                println!("note: {n}");
            }
            c.notes.splice(0..0, local);
            let source = format!("ohl line --rules {}", rules.display());
            let classes: Vec<(u8, String)> = p
                .scheme()
                .classes
                .iter()
                .map(|d| (d.code, d.name.clone()))
                .collect();
            let inp = ohl_reports::wire_clearances::Inputs {
                line,
                findings: &c.findings,
                rules: &c.rules,
                notes: &c.notes,
                not_all_checked: &c.not_checked.notes(),
                classes: &classes,
                cases: &c.cases,
                source: &source,
            };
            let rows = ohl_reports::wire_clearances::rows(&inp);
            println!(
                "wire clearances: {}; cross-sections made in {:.1?}",
                ohl_reports::wire_clearances::verdict(&inp),
                c.cutting
            );
            (
                ohl_reports::wire_clearances::document(&inp, &title, &date),
                Some(gis::wire_clearance_layers(&rows)),
                Some(ohl_reports::wire_clearances::table(&rows).csv()),
            )
        }
        Kind::Internal => {
            let rules = a
                .rules
                .first()
                .ok_or("--rules: the rule file with [[internal_rule]] tables")?;
            let weather = a
                .weather
                .clone()
                .ok_or("--weather: the weather cases of the internal rules")?;
            let c = crate::internal_run::check(&crate::internal_run::InternalArgs {
                model: a.model.clone(),
                cases: crate::analysis_run::CaseArgs {
                    weather,
                    case: a.case.clone().into_iter().collect(),
                    tag: Vec::new(),
                    local: a.local,
                },
                rules: rules.clone(),
                sections: None,
                csv: None,
                time_limit: 600,
            })?;
            let source = format!("ohl internal --rules {}", rules.display());
            let inp = ohl_reports::internal::Inputs {
                line: &c.line,
                report: &c.report,
                rules: &c.rules,
                views: &c.views,
                source: &source,
            };
            let drawings = ohl_reports::internal::drawings(&inp);
            println!(
                "internal clearances: {}",
                ohl_reports::internal::verdict(&inp)
            );
            (
                ohl_reports::internal::document(&inp, &title, &date),
                Some(gis::internal_layers(&inp)),
                Some(ohl_reports::internal::table(&inp, &drawings).csv()),
            )
        }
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
            let g = g.as_ref().map(|(t, w)| Ground {
                terrain: t,
                words: w,
            });
            // The limit: --height-limit, else the rule files' [aviation]
            // (the lowest), else none.
            let (limit, source) = match a.height_limit {
                Some(l) => (Some(l), "given with --height-limit".to_owned()),
                None => {
                    let files = aviation_files(a)?;
                    match ohl_reports::heights::aviation_limit(&files) {
                        Some((l, words)) => (Some(l), words),
                        None => (None, String::new()),
                    }
                }
            };
            let mut h = ohl_reports::heights::heights(line, None, g, limit, &source);
            // The wires in the case where they hang highest (or --case).
            let wire_case = match &a.case {
                Some(name) => Some(
                    cases
                        .iter()
                        .find(|c| &c.name == name)
                        .ok_or_else(|| format!("--case {name}: not in --weather"))?,
                ),
                None => ohl_reports::heights::highest_wire_case(&cases).map(|k| &cases[k]),
            };
            match (wire_case, g) {
                (Some(c), Some(g)) => {
                    let t = std::time::Instant::now();
                    let shapes: Vec<_> = ohl_line::solve::solve_line(line, library, c)
                        .into_iter()
                        .filter_map(Result::ok)
                        .collect();
                    ohl_reports::heights::add_wires(
                        &mut h,
                        line,
                        &shapes,
                        &c.name,
                        None,
                        g,
                        a.threads.unwrap_or_else(ohl_construction::default_threads),
                    );
                    println!(
                        "wires in {}: {} spans in {:.1?}",
                        c.name,
                        h.wires.len(),
                        t.elapsed()
                    );
                }
                _ => println!(
                    "the wires' heights need --weather (a case without wind and ice) and the \
                     ground: not in the report"
                ),
            }
            match h.limit {
                Some(limit) => println!(
                    "{} structures, {} above {limit} m ({}); {} spans' wires, {} above",
                    h.rows.len(),
                    h.above(),
                    h.limit_source,
                    h.wires.len(),
                    h.wires_above()
                ),
                None => println!(
                    "{} structures; no --height-limit and no [aviation] limit in the rule \
                     files: not checked",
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
            let (taken, local) = crate::local::conditions(
                line.clone(),
                ohl_line::local::Purpose::Strength,
                case.map_or(&[], std::slice::from_ref),
                a.local,
                crate::local::TO_TAKE_FLAG,
            );
            let line = &taken;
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
            let mut s = ohl_reports::summary::summary(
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
            for n in &local {
                println!("note: {n}");
            }
            s.lifted.splice(0..0, local);
            ohl_clearance::solve_notes::add(
                &mut s.lifted,
                ohl_clearance::solve_notes::of(
                    line,
                    None,
                    &shapes,
                    ohl_clearance::solve_notes::Check::FORCES,
                ),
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

/// The `[aviation]` tables of the rule files (--rules, else every .ohlr
/// next to the line), by file name.
fn aviation_files(a: &ReportArgs) -> Result<Vec<(String, ohl_clearance::rules::Aviation)>, String> {
    let files = if a.rules.is_empty() {
        next_to(&a.model.file, "ohlr")
    } else {
        a.rules.clone()
    };
    let mut out = Vec::new();
    for f in files {
        let set = ohl_clearance::RuleSet::load(&f)?;
        if let Some(av) = set.aviation {
            let name = f
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            out.push((name, av));
        }
    }
    Ok(out)
}

/// `ohl zones`' arguments of a clearance report.
fn zones_args(a: &ReportArgs) -> Result<crate::zones_run::ZonesArgs, String> {
    let [rules] = a.rules.as_slice() else {
        return Err("clearances: give the one rule file checked (--rules R.ohlr)".into());
    };
    if !a.section.is_empty() {
        return Err(
            "clearances: --section is not taken (the check takes circuits: --circuit)".into(),
        );
    }
    Ok(crate::zones_run::ZonesArgs {
        file: a.model.file.clone(),
        rules: rules.clone(),
        measure: a.measure.clone(),
        weather: a.weather.clone(),
        case: a.case.iter().cloned().collect(),
        cloud: a.cloud.clone(),
        no_cloud: a.no_cloud,
        terrain: a.terrain.clone(),
        surface: a.surface.clone(),
        lidar_classes: None,
        library: a.model.library.clone(),
        structures: a.model.structures.clone(),
        insulators: a.model.insulators.clone(),
        search_distance: None,
        circuits: a.circuit.clone(),
        routes: Vec::new(),
        local: a.local,
        alignments: Vec::new(),
        method: None,
        swing_arc: false,
        band_margin: None,
        jumper_band_margin: None,
        band_spacing: None,
        band_levels: None,
        wind_step: None,
        wind_sides: None,
        csv: None,
        time_limit: None,
    })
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
