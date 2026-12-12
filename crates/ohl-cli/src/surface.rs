// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl surface`: terrain surfaces (TINs) kept in a project file.

use std::path::{Path, PathBuf};

use clap::Subcommand;
use ohl_session::Session;

/// Terrain surface commands.
#[derive(Subcommand)]
pub enum SurfaceCommand {
    /// The surfaces of a project.
    List {
        /// Project file (.ohl).
        project: PathBuf,
    },
    /// Read a file's surfaces into a project (LandXML, OBJ, survey points
    /// CSV/XYZ, DXF, shapefile or KML triangulated, or a terrain plugin's
    /// format).
    Import {
        /// File to read.
        file: PathBuf,
        /// Project file (.ohl).
        #[arg(long)]
        into: PathBuf,
        /// User (a designer of the project).
        #[arg(long)]
        user: String,
        /// Name of the surface (default: its own, else the file's); with
        /// several surfaces, the others get " 2", " 3"…
        #[arg(long)]
        name: Option<String>,
        /// Format id (default: from the file extension; see --list-formats).
        #[arg(long)]
        format: Option<String>,
        /// Format option KEY=VALUE (repeatable), e.g. max_edge=50.
        #[arg(long = "option")]
        options: Vec<String>,
        /// Terrain plugin directory (repeatable).
        #[arg(long)]
        plugin: Vec<PathBuf>,
        /// Replace a surface of the same name.
        #[arg(long)]
        replace: bool,
    },
    /// Write a surface as LandXML (.xml) or OBJ (.obj).
    Export {
        /// Project file (.ohl).
        project: PathBuf,
        /// Surface name.
        name: String,
        /// Output file (.xml or .obj).
        out: PathBuf,
    },
    /// Contour lines of a surface (O37 part 2) written as DXF (.dxf: 3D
    /// polylines on the layers CONTOUR and CONTOUR_INDEX) or a zipped
    /// shapefile (.zip: PolyLineZ, columns ELEV and INDEX, a .prj in the
    /// project's system). A drawing only, never an input to a check.
    Contours {
        /// Project file (.ohl).
        project: PathBuf,
        /// Surface name.
        name: String,
        /// Output file (.dxf or .zip).
        out: PathBuf,
        /// Levels every this many metres (multiples of it).
        #[arg(long, default_value_t = 1.0)]
        interval: f64,
        /// Every n-th level an index contour (0: none).
        #[arg(long, default_value_t = 5)]
        index: u32,
    },
    /// Rename a surface.
    Rename {
        /// Project file (.ohl).
        project: PathBuf,
        /// Surface name.
        name: String,
        /// New name.
        new_name: String,
        /// User.
        #[arg(long)]
        user: String,
    },
    /// Remove a surface from the project.
    Delete {
        /// Project file (.ohl).
        project: PathBuf,
        /// Surface name.
        name: String,
        /// User.
        #[arg(long)]
        user: String,
    },
    /// The surface formats (built-in and from plugins).
    Formats {
        /// Terrain plugin directory (repeatable).
        #[arg(long)]
        plugin: Vec<PathBuf>,
    },
}

fn open(project: &Path) -> Result<Session, String> {
    if !project.is_file() {
        return Err(format!("{}: no such project", project.display()));
    }
    Session::open(project).map_err(|e| format!("{}: {e}", project.display()))
}

/// Runs a surface command.
pub fn run(command: SurfaceCommand) -> Result<(), String> {
    match command {
        SurfaceCommand::List { project } => {
            let s = crate::project::open_read_only(&project)?;
            let list = s.surfaces().map_err(|e| e.to_string())?;
            if list.is_empty() {
                println!("no surface");
            }
            for i in list {
                println!(
                    "{:<30} {:>10} points {:>10} triangles  {}  {} ({})",
                    i.name,
                    i.points,
                    i.triangles,
                    i.source,
                    i.time.get(..19).unwrap_or(&i.time),
                    i.user
                );
            }
            Ok(())
        }
        SurfaceCommand::Formats { plugin } => {
            let r = crate::io_run::registry(&plugin)?;
            for i in r.surface_importers() {
                println!(
                    "{:<20} {:<6} {:<22} {}",
                    i.id(),
                    i.extension(),
                    i.origin(),
                    i.description()
                );
            }
            Ok(())
        }
        SurfaceCommand::Import {
            file,
            into,
            user,
            name,
            format,
            options,
            plugin,
            replace,
        } => {
            let started = std::time::Instant::now();
            let mut r = crate::io_run::registry(&plugin)?;
            let options = crate::io_run::options(&options)?;
            let s = open(&into)?;
            let stored = ohl_io::surfaces::import_into(
                &mut r,
                &file,
                format.as_deref(),
                &options,
                &s,
                &user,
                name.as_deref(),
                if replace {
                    ohl_io::surfaces::WhenTaken::Replace
                } else {
                    ohl_io::surfaces::WhenTaken::Refuse
                },
            )?;
            for t in &stored {
                println!(
                    "  {}: {} points, {} triangles",
                    t.name, t.points, t.triangles
                );
                for n in &t.notes {
                    eprintln!("warning: {}: {n}", t.name);
                }
            }
            println!("stored in {} in {:.1?}", into.display(), started.elapsed());
            Ok(())
        }
        SurfaceCommand::Export { project, name, out } => {
            let s = crate::project::open_read_only(&project)?;
            let (points, triangles) = s.surface(&name).map_err(|e| e.to_string())?;
            let t =
                ohl_terrain::Terrain::from_mesh(points, triangles).map_err(|e| e.to_string())?;
            let text = match out.extension().and_then(|e| e.to_str()) {
                Some("obj") => ohl_terrain::formats::write_obj(&name, &t),
                Some("xml") => ohl_terrain::formats::write_landxml(&[(&name, &t)]),
                _ => return Err("write .xml (LandXML) or .obj".into()),
            };
            std::fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
            println!("{name} → {}", out.display());
            Ok(())
        }
        SurfaceCommand::Contours {
            project,
            name,
            out,
            interval,
            index,
        } => {
            let s = crate::project::open_read_only(&project)?;
            let (points, triangles) = s.surface(&name).map_err(|e| e.to_string())?;
            let t =
                ohl_terrain::Terrain::from_mesh(points, triangles).map_err(|e| e.to_string())?;
            let t0 = std::time::Instant::now();
            let lines = t.contours(interval, index).map_err(|e| e.to_string())?;
            let made = t0.elapsed().as_secs_f64();
            let bytes = match out.extension().and_then(|e| e.to_str()) {
                Some("dxf") => ohl_io::contours::dxf(&lines).into_bytes(),
                Some("zip") => {
                    let crs = if s.has_line() {
                        ohl_lidar::crs::ProjectCrs::of_line(Some(s.line()), "").horizontal
                    } else {
                        String::new()
                    };
                    let (zipped, prj) = ohl_io::contours::shapefile_zip(&lines, &crs)?;
                    if !prj {
                        println!(
                            "no .prj written: the project names no coordinate system with a \
                             known WKT"
                        );
                    }
                    zipped
                }
                _ => return Err("write .dxf (DXF) or .zip (a zipped shapefile)".into()),
            };
            std::fs::write(&out, bytes).map_err(|e| format!("{}: {e}", out.display()))?;
            let points: usize = lines.iter().map(|l| l.points.len()).sum();
            println!(
                "{name}: {} contour lines every {interval} m ({} index), {points} points, made \
                 in {made:.2} s → {}",
                lines.len(),
                lines.iter().filter(|l| l.index).count(),
                out.display()
            );
            Ok(())
        }
        SurfaceCommand::Rename {
            project,
            name,
            new_name,
            user,
        } => open(&project)?
            .rename_surface(&user, &name, &new_name)
            .map_err(|e| e.to_string()),
        SurfaceCommand::Delete {
            project,
            name,
            user,
        } => open(&project)?
            .delete_surface(&user, &name)
            .map_err(|e| e.to_string()),
    }
}
