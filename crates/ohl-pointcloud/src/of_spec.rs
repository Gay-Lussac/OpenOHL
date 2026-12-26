// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a check must know of a point cloud beside its points: whether the
//! project has one, how many of its points are withheld, what its classes
//! mean. What does not read is an error, never taken for "none": a check
//! would leave something out and not say so (2026-12-26).

use std::path::Path;

use ohl_lidar::ClassScheme;

use crate::{PointSource, Store};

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

/// The withheld points per class of the cloud `spec` ([`crate::open_source`];
/// a COPC file has none).
pub fn withheld_of(spec: &str) -> Result<Vec<(u8, u64)>, String> {
    let (file, name) = ohl_lidar::cloud_spec(spec);
    if crate::copc::is_copc(file) {
        return Ok(Vec::new());
    }
    Store::open(file)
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
