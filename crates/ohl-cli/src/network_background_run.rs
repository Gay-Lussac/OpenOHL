// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl network background …`: a server's terrain background (roadmap O50),
//! made on the server's own computer from files already on its disk —
//! aerial photos ([`ohl_background::photo`]) and a height model
//! ([`ohl_background::height`]), both into one file beside the database.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ohl_background::corridor::Corridor;
use ohl_background::height::{self, HeightStore, Watch};
use ohl_background::photo::import::{PhotoFiles, Wanted, photo_files};
use ohl_background::photo::{Credit, PhotoStore};
use ohl_background::room::{self, size};

#[derive(Debug, clap::Subcommand)]
pub enum BackgroundCommand {
    /// Make the aerial photos and the height model given into tiles, in one
    /// background file: the photos in full detail in a corridor around the
    /// lines and coarse everywhere, the heights everywhere. Says how much
    /// it adds and how long it takes first, and refuses where the disk has
    /// not the room. Photos stopped half-way (Ctrl-C) go on where they
    /// were with the same command; so do further pictures and lines.
    /// Nothing is downloaded: the files are on this computer already.
    Import(ImportArgs),
    /// What a background file holds.
    Show {
        /// The background file.
        file: PathBuf,
    },
    /// Remove the photos or the heights of a background file (the file
    /// keeps its size and fills again).
    Remove {
        /// The background file.
        file: PathBuf,
        /// The aerial photos.
        #[arg(long, required_unless_present = "heights")]
        photos: bool,
        /// The height model.
        #[arg(long)]
        heights: bool,
    },
}

#[derive(Debug, clap::Args)]
pub struct ImportArgs {
    /// The background file (.ohlbg; made when it is not there).
    file: PathBuf,
    /// Aerial photos: GeoTIFF, or TIFF, JPEG, PNG with a world file; files
    /// or folders of them (and one folder down); repeatable.
    #[arg(long, value_name = "PATH", num_args = 1..)]
    photos: Vec<PathBuf>,
    /// Height files: GeoTIFF heights, ESRI ASCII grids; files or folders of
    /// them (and one folder down); repeatable.
    #[arg(long, value_name = "PATH", num_args = 1.., required_unless_present = "photos")]
    heights: Vec<PathBuf>,
    /// The network whose lines the corridor is laid around (default:
    /// OHL_DATABASE_URL).
    #[arg(long, conflicts_with = "along")]
    database: Option<String>,
    /// The corridor around the lines of these project files instead of a
    /// network's; repeatable.
    #[arg(long, value_name = "PROJECT")]
    along: Vec<PathBuf>,
    /// The corridor's width, km: half on each side of the lines.
    #[arg(long, value_name = "KM", default_value_t = 1.0)]
    corridor: f64,
    /// Full detail everywhere the files reach.
    #[arg(long, conflicts_with = "corridor")]
    everywhere: bool,
    /// Beyond the corridor: photos with pixels of about this size, heights
    /// no closer together than this, m.
    #[arg(long, value_name = "M", default_value_t = 2.0)]
    beyond: f64,
    /// JPEG quality of the photo tiles, 1 to 100.
    #[arg(long, default_value_t = ohl_background::QUALITY)]
    quality: u8,
    /// Who made the photos, as their terms ask it to be said (shown with
    /// them).
    #[arg(long, value_name = "TEXT")]
    photo_credit: Option<String>,
    /// Who made the heights.
    #[arg(long, value_name = "TEXT")]
    height_credit: Option<String>,
    /// Only say what would be read and kept.
    #[arg(long)]
    dry_run: bool,
}

/// Runs the command.
pub fn run(command: BackgroundCommand) -> Result<(), String> {
    match command {
        BackgroundCommand::Import(a) => import(&a),
        BackgroundCommand::Show { file } => show(&file),
        BackgroundCommand::Remove {
            file,
            photos,
            heights,
        } => {
            there(&file)?;
            if photos {
                let had = PhotoStore::open(&file)?.delete()?;
                println!(
                    "photos: {}",
                    if had { "removed" } else { "there were none" }
                );
            }
            if heights {
                let had = HeightStore::open(&file)?.delete()?;
                println!(
                    "heights: {}",
                    if had { "removed" } else { "there were none" }
                );
            }
            Ok(())
        }
    }
}

fn there(file: &Path) -> Result<(), String> {
    if file.is_file() {
        return Ok(());
    }
    Err(format!("{}: no such file", file.display()))
}

/// The lines the corridor is laid around and their coordinate system.
fn lines(a: &ImportArgs) -> Result<(String, Corridor), String> {
    let mut all = Corridor::default();
    let mut add = |c: Corridor| {
        all.lines.extend(c.lines);
        all.beside += c.beside;
    };
    if a.along.is_empty() {
        let net =
            ohl_store_pg::Network::connect(&crate::network_run::database(a.database.clone())?)
                .map_err(|e| e.to_string())?;
        let crs = net.meta("crs").map_err(|e| e.to_string())?;
        for m in net.plan_lines().map_err(|e| e.to_string())? {
            add(Corridor::of(m.alignments, &m.structures, &m.spans));
        }
        return Ok((crs.unwrap_or_default(), all));
    }
    let mut crs: Option<String> = None;
    for p in &a.along {
        let session = crate::project::open_read_only(p)?;
        let of = session.line().crs.clone();
        if let Some(c) = crs.as_ref().filter(|c| **c != of) {
            return Err(format!(
                "{} is in {of}, the project before it in {c}: one system only",
                p.display()
            ));
        }
        crs = Some(of);
        add(crate::height_run::corridor(session.line()));
    }
    Ok((crs.unwrap_or_default(), all))
}

/// "2 h 10 min", "45 s".
fn time(t: Duration) -> String {
    let s = t.as_secs_f64().round().max(1.0) as u64;
    match s {
        s if s >= 86_400 => format!("{} d {} h", s / 86_400, s % 86_400 / 3600),
        s if s >= 3600 => format!("{} h {} min", s / 3600, s % 3600 / 60),
        s if s >= 60 => format!("{} min {} s", s / 60, s % 60),
        s => format!("{s} s"),
    }
}

fn import(a: &ImportArgs) -> Result<(), String> {
    if !(a.corridor >= 0.0 && a.corridor.is_finite() && a.beyond > 0.0 && a.beyond.is_finite()) {
        return Err("--corridor: kilometres, 0 or more; --beyond: metres, more than 0".into());
    }
    let (crs, corridor) = lines(a)?;
    if let Some(note) = corridor.note().filter(|_| !a.everywhere) {
        println!("{note}");
    }
    let lines = corridor.lines;
    if lines.is_empty() && !a.everywhere {
        eprintln!("no lines there yet: no corridor, only the coarse tiles");
    }
    let reach = if a.everywhere {
        f64::INFINITY
    } else {
        a.corridor * 500.0
    };
    // Both are looked at first: nothing is written before the disk is known
    // to have the room for all of it.
    let heights = heights_plan(a, &crs, &lines, reach)?;
    let set = if a.photos.is_empty() {
        None
    } else {
        Some(PhotoFiles::scan(&photo_files(&a.photos), &crs)?)
    };
    let had = if a.file.is_file() {
        PhotoStore::read_only(&a.file)?
    } else {
        None
    };
    let want = Wanted {
        lines,
        reach,
        far_px: a.beyond,
        quality: a.quality,
    };
    let photos = set
        .as_ref()
        .map(|s| s.plan(had.as_ref(), &crs, &want))
        .transpose()?;
    let mut needed = 0;
    if let Some((sources, plan)) = &heights {
        let (bytes, took) = plan.estimate(sources);
        needed += bytes;
        println!(
            "heights: {} files ({}), a height every {} m; about {} and {} ({} tiles)",
            plan.read.len(),
            size(plan.source_bytes(sources)),
            plan.model.spacing,
            size(bytes),
            time(took),
            plan.tile_count()
        );
    }
    if let (Some(set), Some(plan)) = (&set, &photos) {
        let m = plan.model();
        println!(
            "photos: {} files, {} of them to read ({}), {} done before, {} older ones of the \
             same place left out",
            set.files.len() + set.older,
            plan.files(),
            size(plan.file_bytes()),
            plan.kept,
            set.older
        );
        let (near, far) = plan.tiles();
        println!(
            "        {near} tiles with pixels of {} m near the lines, {far} of {} m, {} coarser",
            m.px_of(m.finest),
            m.px_of(m.far_level),
            plan.coarser()
        );
        if plan.nothing_to_do() {
            println!("        nothing left to do");
        } else {
            let e = plan.estimate()?;
            needed += e.bytes;
            println!(
                "        about {} and {} on this computer (measured on {} of these pictures)",
                size(e.bytes),
                time(e.time),
                e.sampled
            );
        }
    }
    if let Some(note) = room::check(&a.file, needed)? {
        eprintln!("{note}");
    }
    if a.dry_run {
        println!("--dry-run: nothing written");
        return Ok(());
    }
    drop(had);
    if let Some((sources, plan)) = &heights {
        let from = plan.read.first().map(|&i| sources[i].path.as_path());
        let from = from.and_then(Path::parent).and_then(Path::file_name);
        let from = from.map(|n| n.to_string_lossy().into_owned());
        let done = watched(|w| {
            HeightStore::open(&a.file)?.import(sources, plan, &from.unwrap_or_default(), w)
        })?;
        println!(
            "heights: {} tiles, {}, in {}",
            done.tiles.iter().sum::<usize>(),
            size(done.bytes),
            time(done.took)
        );
    }
    let mut store = PhotoStore::open(&a.file)?;
    let credits = [
        (Credit::Photo, &a.photo_credit),
        (Credit::Heights, &a.height_credit),
    ];
    for (of, text) in credits {
        if let Some(t) = text {
            store.set_credit(of, t)?;
        }
    }
    let Some(plan) = photos.filter(|p| !p.nothing_to_do()) else {
        return Ok(());
    };
    let done = watched(|w| store.import(&plan, w))?;
    println!(
        "photos: {} files read, {} tiles, {}, in {} (at most {} tiles waited for a neighbour)",
        done.files,
        done.tiles.values().sum::<u64>(),
        size(done.bytes),
        time(done.took),
        done.waited
    );
    for (name, why) in &done.failed {
        eprintln!("not read: {name}: {why}");
    }
    if let Some(why) = done.stopped {
        return Err(why);
    }
    if !done.failed.is_empty() {
        return Err(format!(
            "{} pictures were not read: their place is empty or coarse. The same command tries \
             them again",
            done.failed.len()
        ));
    }
    Ok(())
}

type Heights = (Vec<height::Source>, height::Plan);

fn heights_plan(
    a: &ImportArgs,
    crs: &str,
    lines: &[Vec<[f64; 2]>],
    reach: f64,
) -> Result<Option<Heights>, String> {
    if a.heights.is_empty() {
        return Ok(None);
    }
    let files = height::height_files(&a.heights);
    if files.is_empty() {
        return Err("no height files (.tif, .tiff, .asc) among those given".into());
    }
    let sources = files
        .iter()
        .map(|f| height::scan(f))
        .collect::<Result<Vec<_>, _>>()?;
    crate::height_run::same_system(&sources, crs)?;
    // Beyond the corridor: the first level not closer than asked. (No lines:
    // that level everywhere, as far as the files reach.)
    let step = sources[0].spacing;
    let far_level = (a.beyond / step).log2().ceil().clamp(0.0, 20.0) as u8;
    let extent = height::Extent {
        near: reach,
        far_level,
        far: f64::INFINITY,
    };
    let far_away = [vec![[1e12, 0.0]]];
    let lines = if lines.is_empty() { &far_away } else { lines };
    let plan = height::plan(&sources, crs, lines, extent)?;
    Ok(Some((sources, plan)))
}

/// Runs `work` and says every two seconds how far it is.
fn watched<T>(work: impl FnOnce(&Watch<'_>) -> Result<T, String>) -> Result<T, String> {
    let now = Mutex::new((String::new(), "", 0u64, Instant::now(), Instant::now()));
    work(&Watch {
        stage: &|name, unit, whole| {
            eprintln!("{name}…");
            let mut n = now.lock().unwrap_or_else(|e| e.into_inner());
            *n = (name.to_owned(), unit, whole, Instant::now(), Instant::now());
        },
        done: &|done| {
            let mut n = now.lock().unwrap_or_else(|e| e.into_inner());
            if n.4.elapsed() < Duration::from_secs(2) || n.2 == 0 {
                return;
            }
            n.4 = Instant::now();
            let part = (done as f64 / n.2 as f64).clamp(1e-6, 1.0);
            let left = n.3.elapsed().mul_f64((1.0 - part) / part);
            let of = |v: u64| {
                if n.1 == "bytes" {
                    size(v)
                } else {
                    format!("{v}")
                }
            };
            eprintln!(
                "  {:.1} % ({} of {}), about {} left",
                100.0 * part,
                of(done),
                of(n.2),
                time(left)
            );
        },
        stopped: &|| false,
        keeping: &|| true,
    })
}

fn show(file: &Path) -> Result<(), String> {
    there(file)?;
    match HeightStore::read_only(file)? {
        Some(s) => {
            let Some(m) = s.model()? else {
                return Err("the height model went away".into());
            };
            let (lo, hi) = m.bounds();
            println!(
                "heights: every {} m, {}; {:.1} × {:.1} km; {} tiles, {}",
                m.spacing,
                m.crs,
                (hi[0] - lo[0]) * 1e-3,
                (hi[1] - lo[1]) * 1e-3,
                s.index()?.len(),
                size(s.bytes()?)
            );
        }
        None => println!("heights: none"),
    }
    match PhotoStore::read_only(file)? {
        Some(s) => {
            let Some(m) = s.model()? else {
                return Err("the photos went away".into());
            };
            let near = if m.reach >= 1e300 {
                "everywhere".to_owned()
            } else {
                format!("within {} m of the lines", m.reach)
            };
            println!(
                "photos: {}; full detail {near}, pixels of {} m everywhere; {} pictures",
                m.crs,
                m.px_of(m.far_level),
                s.files()?
            );
            for (level, tiles, bytes) in s.sizes()? {
                println!(
                    "        pixels of {} m: {tiles} tiles, {}",
                    m.px_of(level),
                    size(bytes)
                );
            }
            let todo = s.todo()?;
            if todo > 0 {
                println!("        not finished: the import was stopped; the same command goes on");
            }
            for (of, what) in [(Credit::Photo, "photos"), (Credit::Heights, "heights")] {
                let c = s.credit(of)?;
                if !c.is_empty() {
                    println!("{what} by: {c}");
                }
            }
        }
        None => println!("photos: none"),
    }
    Ok(())
}
