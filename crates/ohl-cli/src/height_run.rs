// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl project import-height-model`: File › Import › Height model… of
//! OHL-Design without the window (2026-12-17), the same plan and the same
//! import ([`ohl_background::height`]).

use std::path::{Path, PathBuf};

use ohl_background::corridor::Corridor;
use ohl_background::height::{self, Extent, HeightStore, Watch};

/// What the command is given.
#[derive(Debug, clap::Args)]
pub struct HeightArgs {
    /// Project file (.ohl).
    project: PathBuf,
    /// Height files (GeoTIFF height tiles, ESRI ASCII grids) or folders of
    /// them (and one folder down).
    #[arg(required = true)]
    files: Vec<PathBuf>,
    /// The files' own grid is kept within this distance of the line's
    /// alignments, and of the spans of structures without one, km.
    #[arg(long, value_name = "KM", default_value_t = 2.0)]
    near: f64,
    /// Beyond it: the finest level kept (0: the files' own grid, each next
    /// one twice as coarse).
    #[arg(long, value_name = "LEVEL", default_value_t = 3)]
    far_level: u8,
    /// Nothing beyond this distance of the line, km (--everywhere: as far
    /// as the files reach).
    #[arg(long, value_name = "KM", default_value_t = 50.0)]
    far: f64,
    /// The coarser levels as far as the files reach.
    #[arg(long, conflicts_with = "far")]
    everywhere: bool,
    /// Only say what would be read and kept.
    #[arg(long)]
    dry_run: bool,
}

/// The line in plan: its alignments, and the spans of the structures that
/// stand beside none.
pub(crate) fn corridor(line: &ohl_line::Line) -> Corridor {
    let at = |p: &[f64; 3]| [p[0], p[1]];
    let views = line.alignment_views();
    let alignment = |a: &ohl_line::AlignmentView| {
        let points = a.alignment.iter();
        points.map(|p| at(&p.position)).collect()
    };
    let structures = line.structures.iter();
    let structures: Vec<_> = structures
        .map(|s| (s.id.as_str(), at(&s.position)))
        .collect();
    let sections = line.sections.iter();
    let sections = sections.map(|s| s.points.iter().map(|p| p.structure.as_str()));
    Corridor::along(views.iter().map(alignment).collect(), &structures, sections)
}

/// Refuses height files that name another system than `crs`.
pub(crate) fn same_system(sources: &[height::Source], crs: &str) -> Result<(), String> {
    let code = crs
        .strip_prefix("EPSG:")
        .and_then(|c| c.trim().parse::<u16>().ok());
    match code.and_then(|p| Some((p, sources.iter().filter_map(|s| s.epsg).find(|c| *c != p)?))) {
        Some((p, c)) => Err(format!(
            "the files are in EPSG:{c}, the project in EPSG:{p}: convert the files first"
        )),
        None => Ok(()),
    }
}

/// "12.3 MB".
fn size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.2} GB", b * 1e-9)
    } else {
        format!("{:.1} MB", b * 1e-6)
    }
}

/// Runs the command.
pub fn run(a: &HeightArgs) -> Result<(), String> {
    if !(a.near >= 0.0 && a.near.is_finite() && a.far >= 0.0 && a.far.is_finite()) {
        return Err("--near and --far: kilometres, 0 or more".into());
    }
    let session = crate::project::open_read_only(&a.project)?;
    let (crs, line) = (session.line().crs.clone(), corridor(session.line()));
    drop(session);
    let files = height::height_files(&a.files);
    if files.is_empty() {
        return Err("no height files (.tif, .tiff, .asc) among those given".into());
    }
    let sources = files
        .iter()
        .map(|f| height::scan(f))
        .collect::<Result<Vec<_>, _>>()?;
    same_system(&sources, &crs)?;
    let extent = Extent {
        near: a.near * 1e3,
        far_level: a.far_level,
        far: if a.everywhere {
            f64::INFINITY
        } else {
            a.far * 1e3
        },
    };
    let plan = height::plan(&sources, &crs, &line.lines, extent)?;
    let (bytes, took) = plan.estimate(&sources);
    println!(
        "{} files ({}), samples every {} m; {} of them read",
        sources.len(),
        size(sources.iter().map(|s| s.bytes).sum()),
        plan.model.spacing,
        plan.read.len()
    );
    if let Some(note) = line.note() {
        println!("{note}");
    }
    println!(
        "estimate: about {} added to the project, about {:.0} s ({} tiles, {} at full detail)",
        size(bytes),
        took.as_secs_f64().max(1.0),
        plan.tile_count(),
        plan.tiles.first().map_or(0, Vec::len)
    );
    if plan.tile_count() == 0 {
        return Err("none of the files is near the line: nothing to import".into());
    }
    if a.dry_run {
        println!("--dry-run: nothing written");
        return Ok(());
    }
    let source = a.files[0].display().to_string();
    let done = import(&a.project, &sources, &plan, &source)?;
    println!(
        "imported: {} tiles ({} at full detail), {} added, {} files read in {:.1} s",
        done.tiles.iter().sum::<usize>(),
        done.tiles.first().copied().unwrap_or(0),
        size(done.bytes),
        done.files,
        done.took.as_secs_f64()
    );
    Ok(())
}

fn import(
    project: &Path,
    sources: &[height::Source],
    plan: &height::Plan,
    source: &str,
) -> Result<height::Imported, String> {
    HeightStore::open(project)?.import(
        sources,
        plan,
        source,
        &Watch {
            stage: &|name, _, _| eprintln!("{name}…"),
            done: &|_| {},
            stopped: &|| false,
            keeping: &|| true,
        },
    )
}
