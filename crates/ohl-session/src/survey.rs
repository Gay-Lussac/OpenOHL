// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Survey points kept with a terrain surface (O28 question 1, O37): a
//! surface imported from survey points keeps them — coordinates, feature
//! code, breakline, and whether each is on, turned off, or filtered out on
//! import — after its mesh in the surface's data (session schema 10). The
//! desktop sorts them by the class scheme's survey codes when the project
//! opens; every other reader of the surface takes its mesh, triangulated
//! from the points that are on.
//!
//! Points are changed by a command ([`crate::Command::ChangeSurvey`]):
//! logged with only the points changed (never the whole survey), undone
//! as one step, the mesh triangulated again from the points on in the
//! same transaction. Like the surfaces, the survey belongs to the project
//! file, not to a project line: a change is logged (and undone) on the
//! line it was made on, and every line sees it.

use serde::{Deserialize, Serialize};

use crate::store::{NewSurface, Store};
use crate::{SessionError, refused};

/// What a survey point is to the terrain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Used: in the terrain or a target, as its code says.
    #[default]
    On,
    /// Turned off by a user: in neither (counted and said).
    Off,
    /// Left out by the import's filter: in neither (counted and said);
    /// turned on like a point turned off.
    Filtered,
}

impl State {
    fn byte(self) -> u8 {
        match self {
            Self::On => 0,
            Self::Off => 1,
            Self::Filtered => 2,
        }
    }

    fn of(b: u8) -> Option<Self> {
        Some(match b {
            0 => Self::On,
            1 => Self::Off,
            2 => Self::Filtered,
            _ => return None,
        })
    }
}

/// A survey point as kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurveyRow {
    /// Easting, northing, elevation, m (the project's system).
    pub xyz: [f64; 3],
    /// Feature code as read (may be empty).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub code: String,
    /// Breakline id as read (may be empty).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line: String,
    /// On, turned off, or filtered out on import.
    #[serde(default)]
    pub state: State,
}

impl SurveyRow {
    /// The point as the terrain reads it.
    pub fn point(&self) -> ohl_terrain::SurveyPoint {
        ohl_terrain::SurveyPoint {
            x: self.xyz[0],
            y: self.xyz[1],
            z: self.xyz[2],
            code: self.code.clone(),
            line: self.line.clone(),
        }
    }

    /// A point read, on.
    pub fn of(p: &ohl_terrain::SurveyPoint) -> Self {
        Self {
            xyz: [p.x, p.y, p.z],
            code: p.code.clone(),
            line: p.line.clone(),
            state: State::On,
        }
    }
}

/// One survey point changed: the point at `index` (in the order kept),
/// exactly `from`, becomes `to`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurveyChange {
    /// Its place in the survey.
    pub index: u64,
    /// The point as it is.
    pub from: SurveyRow,
    /// The point as it will be.
    pub to: SurveyRow,
}

impl SurveyChange {
    fn inverse(&self) -> Self {
        Self {
            index: self.index,
            from: self.to.clone(),
            to: self.from.clone(),
        }
    }
}

/// The survey points of a surface and how its mesh is made from them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoredSurvey {
    /// Every point, in the order read (filtered ones too).
    pub points: Vec<SurveyRow>,
    /// The longest triangle side in plan the mesh is triangulated with, m
    /// (none: no limit), as at import.
    pub max_edge: Option<f64>,
}

impl StoredSurvey {
    /// How many points are on, turned off and filtered out.
    pub fn counts(&self) -> [usize; 3] {
        let mut n = [0; 3];
        for p in &self.points {
            n[usize::from(p.state.byte())] += 1;
        }
        n
    }

    /// The mesh every reader of the surface takes: the points on
    /// triangulated (their codes not sorted: a coded object is a bump in
    /// it, on the safe side for the ground clearances). `Err`: fewer than
    /// three points on, or all in a line.
    pub fn mesh(&self) -> Result<ohl_terrain::Terrain, String> {
        let on: Vec<ohl_terrain::SurveyPoint> = self
            .points
            .iter()
            .filter(|p| p.state == State::On)
            .map(SurveyRow::point)
            .collect();
        ohl_terrain::Terrain::from_points(&on, self.max_edge).map_err(|e| {
            format!(
                "{} of {} survey points on — no terrain from them: {e}",
                on.len(),
                self.points.len()
            )
        })
    }
}

/// The most points one command changes: 2·10⁵ points keep the log entry
/// to some 40 MB.
pub const MAX_POINTS: usize = 200_000;

/// What starts the survey part of a surface's data.
const MAGIC: &[u8; 8] = b"OHLSRV01";

/// The survey written after a surface's mesh (`raw`, uncompressed).
pub(crate) fn encode_into(raw: &mut Vec<u8>, survey: &StoredSurvey) -> Result<(), SessionError> {
    let long = |what: &str, s: &str| {
        refused(format!(
            "survey point {what} \"{s}\": at most {} bytes",
            u16::MAX
        ))
    };
    raw.extend_from_slice(MAGIC);
    raw.extend_from_slice(&survey.max_edge.unwrap_or(f64::NAN).to_le_bytes());
    raw.extend_from_slice(&(survey.points.len() as u64).to_le_bytes());
    for p in &survey.points {
        for v in p.xyz {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        raw.push(p.state.byte());
        for (what, s) in [("code", &p.code), ("breakline", &p.line)] {
            let n = u16::try_from(s.len()).map_err(|_| long(what, s))?;
            raw.extend_from_slice(&n.to_le_bytes());
            raw.extend_from_slice(s.as_bytes());
        }
    }
    Ok(())
}

/// The survey written after a mesh (`rest`: the bytes after the
/// triangles; empty: none).
pub(crate) fn decode_from(rest: &[u8]) -> Result<Option<StoredSurvey>, SessionError> {
    let bad = |m: &str| SessionError::Store(format!("surface data: survey points: {m}"));
    if rest.is_empty() {
        return Ok(None);
    }
    if rest.len() < 24 || &rest[..8] != MAGIC {
        return Err(bad("not a survey this program reads"));
    }
    let mut at = 8;
    let mut take = |n: usize| -> Result<&[u8], SessionError> {
        let s = rest.get(at..at + n).ok_or_else(|| bad("cut short"))?;
        at += n;
        Ok(s)
    };
    let f = |b: &[u8]| f64::from_le_bytes(b.try_into().expect("8 bytes"));
    let max_edge = Some(f(take(8)?)).filter(|v| !v.is_nan());
    let n = u64::from_le_bytes(take(8)?.try_into().expect("8 bytes")) as usize;
    // At least 27 bytes a point: no allocation beyond what the data holds.
    if n > rest.len() / 27 {
        return Err(bad("more points than the data holds"));
    }
    let mut points = Vec::with_capacity(n);
    for _ in 0..n {
        let xyz = [f(take(8)?), f(take(8)?), f(take(8)?)];
        let state = State::of(take(1)?[0]).ok_or_else(|| bad("unknown state"))?;
        let mut text = || -> Result<String, SessionError> {
            let len = u16::from_le_bytes(take(2)?.try_into().expect("2 bytes")) as usize;
            String::from_utf8(take(len)?.to_vec()).map_err(|_| bad("text not UTF-8"))
        };
        let code = text()?;
        let line = text()?;
        points.push(SurveyRow {
            xyz,
            code,
            line,
            state,
        });
    }
    if at != rest.len() {
        return Err(bad("bytes left over"));
    }
    Ok(Some(StoredSurvey { points, max_edge }))
}

/// Checks a change command before it is applied: a surface named, points
/// given (at most [`MAX_POINTS`]), each changed, each place once, finite
/// coordinates.
pub(crate) fn check(surface: &str, points: &[SurveyChange]) -> Result<(), SessionError> {
    if surface.is_empty() {
        return Err(refused("change survey points: no surface named"));
    }
    if points.is_empty() {
        return Err(refused("change survey points: no point given"));
    }
    if points.len() > MAX_POINTS {
        return Err(refused(format!(
            "change survey points: {} points given, at most {MAX_POINTS} in one command",
            points.len()
        )));
    }
    if points.iter().any(|c| c.from == c.to) {
        return Err(refused("change survey points: a point given unchanged"));
    }
    if points
        .iter()
        .any(|c| c.to.xyz.iter().any(|v| !v.is_finite()))
    {
        return Err(refused("change survey points: a coordinate not a number"));
    }
    let mut seen = std::collections::HashSet::with_capacity(points.len());
    if let Some(c) = points.iter().find(|c| !seen.insert(c.index)) {
        return Err(refused(format!(
            "change survey points: point {} given twice",
            c.index
        )));
    }
    Ok(())
}

/// The stored mesh and survey of surface `name` (none: no such surface).
pub(crate) fn read(
    store: &dyn Store,
    name: &str,
) -> Result<Option<(crate::surfaces::Mesh, Option<StoredSurvey>)>, SessionError> {
    store
        .surface_data(name)?
        .map(|d| crate::surfaces::decode(&d, true))
        .transpose()
}

/// Applies the changes in `store` (the session's transaction): every
/// point checked to be as `from` says, changed, the mesh triangulated
/// again from the points on; returns the changes and their inverse.
pub(crate) fn apply(
    store: &dyn Store,
    surface: &str,
    points: &[SurveyChange],
) -> Result<(Vec<SurveyChange>, Vec<SurveyChange>), SessionError> {
    let (_, survey) =
        read(store, surface)?.ok_or_else(|| refused(format!("no surface \"{surface}\"")))?;
    let mut survey = survey.ok_or_else(|| {
        refused(format!(
            "surface \"{surface}\" keeps no survey points (imported as a mesh)"
        ))
    })?;
    for c in points {
        let at = usize::try_from(c.index)
            .ok()
            .filter(|&k| k < survey.points.len())
            .ok_or_else(|| {
                refused(format!(
                    "surface \"{surface}\": no survey point {} (it has {})",
                    c.index,
                    survey.points.len()
                ))
            })?;
        if survey.points[at] != c.from {
            return Err(refused(format!(
                "surface \"{surface}\": survey point {} was changed since (or the surface \
                 imported again)",
                c.index
            )));
        }
        survey.points[at] = c.to.clone();
    }
    let mesh = survey
        .mesh()
        .map_err(|e| refused(format!("surface \"{surface}\": {e}")))?;
    // Who stored it and where it comes from stay: a change of points is
    // the log's.
    let row = store.surfaces()?.into_iter().find(|s| s.name == surface);
    let (user, source) = row.map_or_else(Default::default, |r| (r.user, r.source));
    let data = crate::surfaces::encode(mesh.points(), mesh.triangles(), Some(&survey))?;
    store.put_surface(&NewSurface {
        name: surface,
        user: &user,
        source: &source,
        points: mesh.num_points() as i64,
        triangles: mesh.num_triangles() as i64,
        bounds: crate::surfaces::bounds_json(mesh.points()),
        data,
    })?;
    let inverse = points.iter().rev().map(SurveyChange::inverse).collect();
    Ok((points.to_vec(), inverse))
}

/// Whether the points an entry left are still in surface `surface` (an
/// undo applies only then).
pub(crate) fn still_there(
    store: &dyn Store,
    surface: &str,
    points: &[SurveyChange],
) -> Result<bool, SessionError> {
    let Some((_, Some(survey))) = read(store, surface)? else {
        return Ok(false);
    };
    Ok(points.iter().all(|c| {
        usize::try_from(c.index)
            .ok()
            .and_then(|k| survey.points.get(k))
            .is_some_and(|p| *p == c.to)
    }))
}
