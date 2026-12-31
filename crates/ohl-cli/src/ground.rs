// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground of a run: what is given, else which of the project's terrain
//! surfaces ([`stored`], the one place for every command), else what is
//! made from its LiDAR points; and what is said of it.

use std::path::Path;

use ohl_terrain::Terrain;

/// The project setting naming the surface the checks use.
const CHECK_SURFACE_SETTING: &str = "app.check_surface";
/// The project setting of earlier builds with the active surface (JSON).
const SURFACES_SETTING: &str = "app.surfaces";

/// `--lidar-ground` without points to take.
pub(crate) const NO_POINTS: &str = "--lidar-ground: there is no LiDAR point cloud to take the \
                                    ground from";

/// Why a stored surface is the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// Given with `--surface`.
    Given,
    /// The project names it for the checks.
    Checks,
    /// The active one, as earlier builds kept it in the project.
    Active,
    /// Nobody chose it: it is the only one there is.
    Only,
}

/// A stored surface that is the ground of a run.
#[derive(Debug, Clone)]
pub(crate) struct Stored {
    /// Its name.
    pub name: String,
    how: How,
}

impl Stored {
    /// Whether it was taken without anybody choosing it: said on a line of
    /// its own.
    pub(crate) fn by_itself(&self) -> bool {
        self.how == How::Only
    }

    /// It in words: `surface survey`, one taken by itself with why.
    pub(crate) fn words(&self) -> String {
        self.words_with("")
    }

    /// [`Self::words`] with `more` said of the surface.
    fn words_with(&self, more: &str) -> String {
        let n = &self.name;
        match self.how {
            How::Checks if more.is_empty() => format!("the project's surface of the checks {n}"),
            How::Given | How::Checks | How::Active => format!("surface {n}{more}"),
            How::Only => format!(
                "surface {n}{more}, the only one the project keeps (none is chosen for the checks)"
            ),
        }
    }
}

/// The stored surface that is the ground: `surface`, else the project's
/// surface of the checks, else its active surface (of earlier builds), else
/// the only one it keeps, as OHL-Design takes it at a first opening. None:
/// it keeps none, or several with none chosen ([`none_chosen`]).
pub(crate) fn stored(
    s: &ohl_session::Session,
    surface: Option<&str>,
) -> Result<Option<Stored>, String> {
    let of = |name: String, how| Ok(Some(Stored { name, how }));
    let setting = |key| s.setting(key).map_err(|e| e.to_string());
    if let Some(n) = surface {
        return of(n.to_owned(), How::Given);
    }
    if let Some(n) = setting(CHECK_SURFACE_SETTING)? {
        return of(n, How::Checks);
    }
    let active = setting(SURFACES_SETTING)?
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("active")?.as_str().map(str::to_owned));
    let mut kept = names(s)?;
    if let Some(n) = active.filter(|n| kept.contains(n)) {
        return of(n, How::Active);
    }
    match kept.len() {
        1 => of(kept.remove(0), How::Only),
        _ => Ok(None),
    }
}

/// The names of the surfaces the project keeps.
fn names(s: &ohl_session::Session) -> Result<Vec<String>, String> {
    let kept = s.surfaces().map_err(|e| e.to_string())?;
    Ok(kept.into_iter().map(|i| i.name).collect())
}

/// A surface stored in the project.
pub(crate) fn mesh(s: &ohl_session::Session, name: &str) -> Result<Terrain, String> {
    let (points, triangles) = s.surface(name).map_err(|e| format!("{name}: {e}"))?;
    Terrain::from_mesh(points, triangles).map_err(|e| format!("{name}: {e}"))
}

/// The surface [`stored`] as the ground, with where it comes from in words
/// (one built from LiDAR said: help review 2026-12-06, Q12).
pub(crate) fn stored_ground(
    s: &ohl_session::Session,
    surface: Option<&str>,
) -> Result<Option<(Terrain, String)>, String> {
    let Some(g) = stored(s, surface)? else {
        return Ok(None);
    };
    let terrain = mesh(s, &g.name)?;
    let cell = (s.surfaces().ok())
        .and_then(|v| v.into_iter().find(|i| i.name == g.name))
        .and_then(|i| ohl_lidar::cell_of_source(&i.source));
    let more = cell.map_or(String::new(), |c| {
        format!(" (built from LiDAR: lowest point per {c} m cell)")
    });
    let words = match g.how {
        // (As the reports name it on their pages.)
        How::Checks => format!("surface {}{more}", g.name),
        _ => g.words_with(&more),
    };
    Ok(Some((terrain, words)))
}

/// What a command says where it was given no ground and the project names
/// none, though it keeps several surfaces to choose from: `lidar`, it takes
/// the one made from the LiDAR points, else none
/// ([`ohl_session::surfaces::not_chosen_words`], OHL-Design's words).
pub(crate) fn none_chosen(s: &ohl_session::Session, lidar: bool) -> Option<String> {
    ohl_session::surfaces::not_chosen_words(
        &names(s).ok()?,
        "for this run",
        lidar,
        "give --surface NAME, or choose the surface of the checks in OHL-Design (Project › \
         Terrain › Terrain surfaces (TIN)…, column \"checks\")",
    )
}

/// The ground given with `--terrain` or `--surface`, else `else_`'s.
pub(crate) fn given_or(
    file: &Path,
    (terrain, surface): (Option<&Path>, Option<&str>),
    else_: impl FnOnce() -> Result<Option<Terrain>, String>,
) -> Result<Option<Terrain>, String> {
    match (terrain, surface) {
        (Some(path), _) => Ok(Some(Terrain::load(path).map_err(|e| e.to_string())?)),
        (None, Some(name)) => {
            let session = crate::project::open_read_only(file)?;
            Ok(Some(mesh(&session, name)?))
        }
        (None, None) => else_(),
    }
}

/// The ground of the fields, the shielding and the line parameters where
/// none is given (decided 2026-10-31: the same as OHL-Design's; across a
/// valley the straight ground between the structures' feet passed close
/// under the wires): the project's surface ([`stored`]), else its point
/// cloud's ground classes within `reach` of every span (the whole line, as
/// OHL-Design: the spans not computed carry charges too, from their own
/// cross-sections; some seconds), the lowest point per metre triangulated;
/// else none — straight between the structures' feet and level across, said
/// as a warning with what that `means` for the result. `lidar`: the point
/// cloud on purpose, whatever surfaces there are.
pub(crate) fn project_ground(
    file: &Path,
    line: &ohl_line::Line,
    reach: f64,
    lidar: bool,
    means: &str,
) -> Result<Option<Terrain>, String> {
    let project = ohl_core::files::is_project_file(file);
    // Surfaces kept, and none chosen: said, with what is taken instead.
    let mut not_chosen = [None, None];
    if project && !lidar {
        let session = crate::project::open_read_only(file)?;
        if let Some(g) = stored(&session, None)? {
            let terrain = mesh(&session, &g.name)?;
            println!("  ground: {}", g.words());
            for words in crate::zones_run::missing_points(file, &session, &[&g.name])? {
                println!("  WARNING {}", ohl_pointcloud::importing::as_note(&words));
            }
            return Ok(Some(terrain));
        }
        not_chosen = [false, true].map(|l| none_chosen(&session, l));
    }
    let [without, with_points] = not_chosen;
    let straight = |why: &str| {
        println!(
            "  WARNING ground: {why} — straight between the structures' feet and level across. \
             {means}. Give --terrain or --surface"
        );
        if let Some(n) = &without {
            println!("  WARNING {n}");
        }
        Ok(None)
    };
    let none = match without.is_some() {
        true => "none given and none chosen",
        false => "none given and none in the file",
    };
    let cloud = match project {
        true => crate::zones_run::project_cloud(file)?,
        false => None,
    };
    let Some(spec) = cloud else {
        return if lidar {
            Err(NO_POINTS.into())
        } else {
            straight(none)
        };
    };
    let source = ohl_pointcloud::of_spec::open_whole_read_only(&spec)?;
    let at = |id: &str| {
        line.structure(id)
            .map(|s| [s.position[0], s.position[1]])
            .ok_or_else(|| format!("no structure {id}"))
    };
    let lines = ohl_electrical::cross_section::line_spans(line)
        .into_iter()
        .map(|s| Ok(vec![at(&s.from)?, at(&s.to)?]))
        .collect::<Result<Vec<_>, String>>()?;
    if lines.is_empty() {
        return straight(none);
    }
    let corridor = ohl_lidar::Corridor::new(&lines, reach);
    let classes = ohl_pointcloud::of_spec::scheme_of(source.as_ref())?.codes_with_role("ground");
    let mut cells = ohl_lidar::LowestPerCell::new(Some(1.0));
    // Exit clause: decoding is about 1 s per 10⁷ points.
    let budget = ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(600));
    source.visit(
        Some(&corridor),
        Some(&classes),
        &budget,
        &mut |x, y, z, _| cells.add(x, y, z),
    )?;
    if cells.points().len() < 3 {
        return straight(if lidar {
            "no LiDAR ground points near the spans"
        } else {
            none
        });
    }
    if let Some(n) = source.missing() {
        println!("  WARNING {n}");
    }
    if let Some(n) = &with_points {
        println!("  WARNING {n}");
    }
    println!(
        "  ground: {} LiDAR ground cells of 1 m within {reach:.0} m of {} span(s)",
        cells.points().len(),
        lines.len()
    );
    Ok(Some(cells.terrain(Some(50.0)).map_err(|e| e.to_string())?))
}
