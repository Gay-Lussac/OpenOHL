// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a check must know of a point cloud beside its points: whether the
//! project has one, how many of its points are withheld, what its classes
//! mean. What does not read is an error, never taken for "none": a check
//! would leave something out and not say so (2026-12-26).

use std::path::Path;

use ohl_lidar::ClassScheme;

use crate::importing::Mark;
use crate::{CloudInfo, PointSource, Store};

/// The names of clouds as a message gives them: `"a", "b"`.
pub fn quoted(names: &[String]) -> String {
    let each: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    each.join(", ")
}

/// The cloud `name` of the project's `clouds`, the only one where none is
/// named. Where that does not say which: the clouds there are, and how to
/// name one.
pub(crate) fn the_one(mut clouds: Vec<CloudInfo>, name: Option<&str>) -> Result<CloudInfo, String> {
    let at = match name {
        Some(n) => clouds.iter().position(|c| c.name == n),
        None => (clouds.len() == 1).then_some(0),
    };
    if let Some(k) = at {
        return Ok(clouds.swap_remove(k));
    }
    let names: Vec<String> = clouds.into_iter().map(|c| c.name).collect();
    let there = quoted(&names);
    let what = match name {
        None if names.is_empty() => return Err("the project has no point cloud".into()),
        Some(n) if names.is_empty() => {
            return Err(format!("no point cloud \"{n}\": the project has none"));
        }
        None => format!("the project has several point clouds ({there}) and none is named"),
        Some(n) => format!("no point cloud \"{n}\" in the project, which has {there}"),
    };
    Err(format!(
        "{what}: name the one to read, FILE.ohl#NAME (`ohl pointcloud`: --name NAME)"
    ))
}

/// The point clouds in the project file at `path`, by name (none: it has
/// none). Opened to read only: the file stays as it is.
pub fn clouds_of(path: &Path) -> Result<Vec<String>, String> {
    let at = |e: String| format!("the project's point clouds could not be read: {e}");
    let conn = ohl_project_file::open_read_only(path).map_err(at)?;
    let has: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'pointcloud')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| at(e.to_string()))?;
    if !has {
        return Ok(Vec::new());
    }
    crate::clouds_in(&conn)
        .map(|all| all.into_iter().map(|c| c.name).collect())
        .map_err(|e| at(e.to_string()))
}

/// The mark of the points of the cloud `spec` now ([`crate::importing`];
/// none: a COPC file, written whole). Opened to read only: a look costs
/// about a millisecond.
pub fn mark_of(spec: &str) -> Result<Option<Mark>, String> {
    let (file, name) = ohl_lidar::cloud_spec(spec);
    if crate::copc::is_copc(file) {
        return Ok(None);
    }
    let conn = ohl_project_file::open_read_only(file)?;
    let clouds = crate::clouds_in(&conn).map_err(|e| e.to_string())?;
    let cloud = the_one(clouds, name)?;
    crate::importing::mark(&conn, cloud.id)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// As [`crate::open_source`], for what is computed with the points: refused
/// while an import into the cloud is not finished, in this program or
/// another, and each reading after one began or ended.
pub fn open_whole(spec: &str) -> Result<Box<dyn PointSource + Send>, String> {
    let (file, name) = ohl_lidar::cloud_spec(spec);
    if crate::copc::is_copc(file) {
        return crate::open_source(spec);
    }
    Ok(Box::new(crate::CloudSource::open_whole(file, name)?))
}

/// As [`crate::open_source`], the project file opened to read it only
/// ([`Store::open_read_only`]).
pub fn open_read_only(spec: &str) -> Result<Box<dyn PointSource + Send>, String> {
    let (file, name) = ohl_lidar::cloud_spec(spec);
    if crate::copc::is_copc(file) {
        return crate::open_source(spec);
    }
    let source = crate::CloudSource::open_read_only(file, name).map_err(|e| e.to_string())?;
    Ok(Box::new(source))
}

/// As [`open_whole`], the project file opened to read it only: nothing of it
/// is written ([`Store::open_read_only`]).
pub fn open_whole_read_only(spec: &str) -> Result<Box<dyn PointSource + Send>, String> {
    let (file, name) = ohl_lidar::cloud_spec(spec);
    if crate::copc::is_copc(file) {
        return crate::open_source(spec);
    }
    Ok(Box::new(crate::CloudSource::open_whole_read_only(
        file, name,
    )?))
}

/// The points of a cloud from the begin of a computation that opens it more
/// than once until its end.
pub struct Held {
    of: Option<(String, Mark)>,
}

impl Held {
    /// The cloud `spec` as it is now; refused while an import into it is not
    /// finished. (No cloud: nothing to hold.)
    pub fn of(spec: Option<&str>) -> Result<Self, String> {
        let Some(spec) = spec else {
            return Ok(Self { of: None });
        };
        let mark = mark_of(spec)?;
        if let Some(m) = &mark {
            m.whole()?;
        }
        Ok(Self {
            of: mark.map(|m| (spec.to_owned(), m)),
        })
    }

    /// Refused where points were imported or changed since.
    pub fn still(&self) -> Result<(), String> {
        let Some((spec, mark)) = &self.of else {
            return Ok(());
        };
        mark_of(spec)?.map_or(Ok(()), |now| mark.same(&now))
    }
}

/// The files of an import into the cloud `spec` that are lost, gone on
/// without ([`Store::go_on_without`]; a COPC file has none).
pub fn missing_of(spec: &str) -> Result<Vec<String>, String> {
    Ok(mark_of(spec)?.map_or_else(Vec::new, |m| m.without))
}

/// The withheld points per class of the cloud `spec` ([`crate::open_source`];
/// a COPC file has none). Opened to read only.
pub fn withheld_of(spec: &str) -> Result<Vec<(u8, u64)>, String> {
    let (file, name) = ohl_lidar::cloud_spec(spec);
    if crate::copc::is_copc(file) {
        return Ok(Vec::new());
    }
    Store::open_read_only(file)
        .and_then(|store| store.withheld_counts(&store.cloud(name)?))
        .map_err(|e| {
            format!(
                "NOT CHECKED: the withheld LiDAR points could not be read, so what would be left \
                 out cannot be said: {e}"
            )
        })
}

/// What a check that reads the classes `reads` of the cloud says of its
/// withheld points (O41: never silently gone): how many it left out, why
/// that is not on the safe side and what makes it safe; none when none of
/// those classes is withheld.
pub fn withheld_note(counts: &[(u8, u64)], reads: impl Fn(u8) -> bool) -> Option<String> {
    let n: u64 = counts.iter().filter(|c| reads(c.0)).map(|c| c.1).sum();
    if n == 0 {
        return None;
    }
    Some(format!(
        "NOT ON THE SAFE SIDE: {n} withheld LiDAR point(s) of the classes read are left out \
         (deleted as withheld: kept in the project) — a withheld point that is real (an \
         obstacle or the ground nearer the wires than checked, a point of a wire fitted) is \
         not taken into account; safe when each was a wrong point (noise, a bird, a vehicle, \
         a duplicate) — Edit › Undo restores them"
    ))
}

/// The class scheme of `source`: its own, the standard classes where it has
/// none. One that does not read is an error: by the standard classes other
/// points would be taken than those meant.
pub fn scheme_of(source: &dyn PointSource) -> Result<ClassScheme, String> {
    match source.class_scheme() {
        None => Ok(ClassScheme::asprs()),
        Some(text) => ClassScheme::parse(&text).map_err(|e| {
            format!(
                "the point cloud's class scheme does not read, so which points are meant is not \
                 known: {e}"
            )
        }),
    }
}
