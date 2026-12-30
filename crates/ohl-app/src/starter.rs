// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **starter template** (File › New project…, Starter): a new project
//! with a small set of example libraries for learning, all values
//! invented or typical, clearly marked — cables, structure types, pylon
//! templates, insulators, weather cases, load cases, clearance rules, a
//! survey of invented ground and LiDAR points on it — but no route,
//! alignment, structure or wire: you add those (the tutorial, Help › Start from scratch, docs/tutorial). The
//! files are `examples/starter/` of the source tree (its README lists
//! them).

use std::path::{Path, PathBuf};

use ohl_structures::LibraryItem;

/// The starter's folder (`examples/starter`), if this computer has it.
pub fn dir() -> Option<PathBuf> {
    crate::help::shipped("examples/starter")
}

/// The pylon templates' folder in the starter (copied beside the project,
/// into its own templates folder).
pub const PYLON_TEMPLATES: &str = "structure-templates";

/// The survey points of the invented ground (copied beside the project,
/// to import with Project › Terrain › Terrain surfaces).
pub const SURVEY: &str = "starter-survey.csv";

/// The LiDAR points on that ground, along the line the tutorial builds
/// (copied beside the project, to import with File › Import; made by
/// `ohl_synth::starter`).
pub const LIDAR: &str = "starter-lidar.laz";

/// The library files of the starter: (project library kind, file name,
/// text), from its folders named as the kinds (`cables`, `structures`,
/// `insulators`, `weather`, `loadcases`, `rules`, …).
pub fn library_files(dir: &Path) -> Result<Vec<(String, String, String)>, String> {
    let mut out = Vec::new();
    for (kind, ext) in crate::model::PROJECT_LIBRARIES {
        let folder = dir.join(kind);
        for f in ohl_core::files::files_with_extension(&folder, ext) {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let name = f
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push((kind.to_owned(), name, text));
        }
    }
    if out.is_empty() {
        return Err(format!("{}: no library file", dir.display()));
    }
    Ok(out)
}

/// The starter's files kept in the project `session` (one log entry, by
/// `user`) — with `defaults`, its weather and load case files with
/// OpenOHL's default cases they lack added ([`crate::default_cases`]) —,
/// its pylon templates, its survey and its LiDAR points copied beside the
/// project file `project` (files there already are kept). Returns what was put where,
/// in words.
pub fn fill(
    session: &mut ohl_session::Session,
    project: &Path,
    user: &str,
    dir: &Path,
    defaults: bool,
) -> Result<Vec<String>, String> {
    let mut files = library_files(dir)?;
    if defaults {
        files = crate::default_cases::with_defaults(files)?;
    }
    let changes: Vec<(String, String, Option<String>)> = files
        .iter()
        .map(|(k, n, t)| (k.clone(), n.clone(), Some(t.clone())))
        .collect();
    session
        .keep_library_files(user, &changes)
        .map_err(|e| e.to_string())?;
    let mut notes = vec![format!("{} library files kept in the project", files.len())];
    let beside = ohl_core::files::dir_of(project);
    let templates = beside.join(ohl_structures::templates::PROJECT_FOLDERS[0]);
    let from = dir.join(PYLON_TEMPLATES);
    let list = ohl_core::files::files_with_extension(
        &from,
        ohl_structures::templates::PylonTemplate::EXTENSION,
    );
    if !list.is_empty() {
        std::fs::create_dir_all(&templates).map_err(|e| format!("{}: {e}", templates.display()))?;
        for f in list {
            let to = templates.join(f.file_name().unwrap_or_default());
            if !to.exists() {
                std::fs::copy(&f, &to).map_err(|e| format!("{}: {e}", to.display()))?;
            }
        }
        notes.push(format!("structure templates in {}", templates.display()));
    }
    for (what, name) in [("survey points", SURVEY), ("LiDAR points", LIDAR)] {
        let from = dir.join(name);
        let to = beside.join(name);
        if from.is_file() && !to.exists() {
            std::fs::copy(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
            notes.push(format!("{what}: {}", to.display()));
        }
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_structures::templates::{PylonTemplate, Role};

    fn starter() -> PathBuf {
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/starter"
        ))
    }

    /// The starter's structure types: (file, template, role, name).
    const TYPES: [(&str, &str, Role, &str); 2] = [
        (
            "starter-suspension",
            "delta-1c",
            Role::Suspension,
            "Starter suspension (delta, one circuit; invented)",
        ),
        (
            "starter-tension",
            "delta-1c",
            Role::Strain,
            "Starter tension (delta, one circuit; invented)",
        ),
    ];

    /// The starter's structure types are what its pylon templates build
    /// with their defaults (`OHL_WRITE_STARTER=1` writes them again).
    #[test]
    fn starter_structure_types_are_built_from_its_templates() {
        for (id, template, role, name) in TYPES {
            let path = starter()
                .join(PYLON_TEMPLATES)
                .join(format!("{template}.{}", PylonTemplate::EXTENSION));
            let t = PylonTemplate::parse(&path, &std::fs::read_to_string(&path).unwrap()).unwrap();
            let text = t.build(&t.defaults(role), role, id, name).unwrap();
            let file = starter().join("structures").join(format!("{id}.ohls"));
            if ohl_core::env::var_os("OHL_WRITE_STARTER").is_some() {
                std::fs::write(&file, &text).unwrap();
            }
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "{id}");
        }
    }

    /// The starter's LiDAR file holds the points made on its survey
    /// (`ohl_synth::starter`; `OHL_WRITE_STARTER=1` writes it again), is
    /// small, and its ground is the survey's.
    #[test]
    fn starter_lidar_points_are_made_on_its_survey() {
        let survey = std::fs::read_to_string(starter().join(SURVEY)).unwrap();
        let made = ohl_synth::starter::starter_lidar(&survey).unwrap();
        let file = starter().join(LIDAR);
        let budget = ohl_core::budget::Budget::new();
        if ohl_core::env::var_os("OHL_WRITE_STARTER").is_some() {
            ohl_lidar::classify::write_las(&file, &made, &budget).unwrap();
        }
        let mut read = Vec::new();
        ohl_lidar::for_each_record(std::slice::from_ref(&file), None, &budget, |p| {
            read.push(*p);
        })
        .unwrap();
        assert_eq!(read.len(), made.len());
        for (a, b) in read.iter().zip(&made) {
            let near = |a: f64, b: f64| (a - b).abs() < 0.0011;
            assert!(near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z));
            assert_eq!(
                (a.class, a.intensity, a.return_number, a.number_of_returns),
                (b.class, b.intensity, b.return_number, b.number_of_returns)
            );
        }
        let size = std::fs::metadata(&file).unwrap().len();
        assert!(size < 400_000, "{size} bytes");
        let of = |class: u8| made.iter().filter(|p| p.class == class).count();
        assert!(of(2) > 15_000 && of(5) > 1_000 && of(3) > 300);
        assert_eq!(of(2) + of(3) + of(5), made.len());
    }

    /// Every library file of the starter reads (as the project would read
    /// it), and every kind the tutorial needs is there.
    #[test]
    fn starter_libraries_read() {
        let files = library_files(&starter()).unwrap();
        for kind in [
            "cables",
            "structures",
            "insulators",
            "weather",
            "loadcases",
            "rules",
        ] {
            assert!(files.iter().any(|(k, _, _)| k == kind), "{kind}");
        }
        for (kind, name, text) in &files {
            assert!(
                text.to_lowercase().contains("invented")
                    || text.to_lowercase().contains("typical")
                    || text.to_lowercase().contains("example"),
                "{kind}/{name} is not marked as an example"
            );
        }
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-starter-read-{}", std::process::id())),
        );
        std::fs::remove_dir_all(&dir).ok();
        for (kind, name, text) in &files {
            let d = dir.join(kind);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(name), text).unwrap();
        }
        ohl_cables::Library::load_dir(&dir.join("cables")).unwrap();
        ohl_weather::WeatherCases::load(&dir.join("weather/starter-weather-cases.ohlwc")).unwrap();
        ohl_clearance::RuleSet::load(&dir.join("rules/starter-clearance-rules.ohlr")).unwrap();
        for (kind, name, text) in files.iter().filter(|(k, _, _)| k == "structures") {
            ohl_structures::StructureType::parse(Path::new(name), text)
                .unwrap_or_else(|e| panic!("{kind}/{name}: {e}"));
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
