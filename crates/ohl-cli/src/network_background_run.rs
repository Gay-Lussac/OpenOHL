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
use ohl_background::height::{HeightStore, Watch};
use ohl_background::make::{self, Progress, Wish};
use ohl_background::photo::{Credit, PhotoStore};
use ohl_background::room::size;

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
    if a.along.is_empty() {
        let net =
            ohl_store_pg::Network::connect(&crate::network_run::database(a.database.clone())?)
                .map_err(|e| e.to_string())?;
        let crs = net.meta("crs").map_err(|e| e.to_string())?;
        for m in net.plan_lines().map_err(|e| e.to_string())? {
            all.join(Corridor::of(m.alignments, &m.structures, &m.spans));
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
        all.join(crate::height_run::corridor(session.line()));
    }
    Ok((crs.unwrap_or_default(), all))
}

fn import(a: &ImportArgs) -> Result<(), String> {
    let wish = Wish {
        file: a.file.clone(),
        photos: a.photos.clone(),
        heights: a.heights.clone(),
        corridor: (!a.everywhere).then_some(a.corridor),
        beyond: a.beyond,
        quality: a.quality,
        photo_credit: a.photo_credit.clone(),
        height_credit: a.height_credit.clone(),
    };
    wish.check()?;
    let (crs, corridor) = lines(a)?;
    let done = watched(|w| {
        make::make(&wish, &crs, corridor, w, &mut |found| {
            for l in found.describe() {
                println!("{l}");
            }
            if let Ok(Some(note)) = found.room {
                eprintln!("{note}");
            }
            if a.dry_run && found.room.is_ok() {
                println!("--dry-run: nothing written");
                return false;
            }
            true
        })
    })?;
    let Some(done) = done else {
        return Ok(());
    };
    for l in done.describe() {
        println!("{l}");
    }
    for (name, why) in done.failed() {
        eprintln!("not read: {name}: {why}");
    }
    match done.wrong() {
        Some(why) => Err(why),
        None => Ok(()),
    }
}

/// Runs `work` and says every two seconds how far it is.
fn watched<T>(work: impl FnOnce(&Watch<'_>) -> Result<T, String>) -> Result<T, String> {
    let now = Mutex::new((Progress::new("", "", 0), Instant::now()));
    work(&Watch {
        stage: &|name, unit, whole| {
            eprintln!("{name}…");
            let mut n = now.lock().unwrap_or_else(|e| e.into_inner());
            *n = (Progress::new(name, unit, whole), Instant::now());
        },
        done: &|done| {
            let mut n = now.lock().unwrap_or_else(|e| e.into_inner());
            n.0.done = done;
            if n.1.elapsed() < Duration::from_secs(2) {
                return;
            }
            n.1 = Instant::now();
            if let Some(w) = n.0.words() {
                eprintln!("  {w}");
            }
        },
        stopped: &|| false,
        keeping: &|| true,
        threads: 0,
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
