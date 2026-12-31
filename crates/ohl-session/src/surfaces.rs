// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Terrain surfaces (TINs) kept in the project file: several, by name,
//! each a mesh (points and triangles) stored compressed. Like libraries,
//! they are part of the project, not of the line: not logged, not undone.
//! A surface imported from survey points keeps them after its mesh
//! ([`crate::survey`], session schema 10); their changes are logged.

use crate::{Role, Session, SessionError, refused};

/// What is known of a stored surface without reading it.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceInfo {
    /// Unique name.
    pub name: String,
    /// When it was stored (UTC).
    pub time: String,
    /// Who stored it.
    pub user: String,
    /// Where it comes from (file, LiDAR classes…).
    pub source: String,
    /// Number of points.
    pub points: u64,
    /// Number of triangles.
    pub triangles: u64,
    /// Extent: lowest and highest x, y, z.
    pub bounds: Option<([f64; 3], [f64; 3])>,
}

/// What is said where nobody chose the ground a result is made on, though
/// the project keeps the surfaces `names` to choose from: taken instead is
/// the one made from the LiDAR points (`lidar`), or none. `of`: for whom none
/// is chosen ("on this computer"); `choose`: how to choose it. None: no
/// surface is kept. The one text of OHL-Design and `ohl`.
pub fn not_chosen_words(names: &[String], of: &str, lidar: bool, choose: &str) -> Option<String> {
    let (first, more) = (names.first()?, names.len() - 1);
    let kept = match more {
        0 => format!("the terrain surface \"{first}\""),
        _ => format!(
            "{} terrain surfaces (\"{first}\" and {more} more)",
            more + 1
        ),
    };
    let instead = if lidar {
        "the one made from the LiDAR points is taken instead, and where it lies lower a wire too \
         near the ground is not found, a foot or a structure stands too low"
    } else {
        "there is none, so a wire too near the ground, or a tree that can fall onto one, is not \
         found"
    };
    Some(format!(
        "NOT ON THE SAFE SIDE: no ground is chosen {of}, though the project keeps {kept}: \
         {instead}. Safe: {choose}, and run again"
    ))
}

/// zstd level: fast, about 2× smaller than raw.
const LEVEL: i32 = 3;

/// A surface's data: its mesh, then its survey points when it keeps them.
pub(crate) fn encode(
    points: &[[f64; 3]],
    triangles: &[[u32; 3]],
    survey: Option<&crate::survey::StoredSurvey>,
) -> Result<Vec<u8>, SessionError> {
    let mut raw = Vec::with_capacity(16 + points.len() * 24 + triangles.len() * 12);
    raw.extend_from_slice(&(points.len() as u64).to_le_bytes());
    raw.extend_from_slice(&(triangles.len() as u64).to_le_bytes());
    for p in points {
        for v in p {
            raw.extend_from_slice(&v.to_le_bytes());
        }
    }
    for t in triangles {
        for v in t {
            raw.extend_from_slice(&v.to_le_bytes());
        }
    }
    if let Some(survey) = survey {
        crate::survey::encode_into(&mut raw, survey)?;
    }
    zstd::encode_all(raw.as_slice(), LEVEL).map_err(|e| SessionError::Store(e.to_string()))
}

/// A mesh: points and triangles.
pub(crate) type Mesh = (Vec<[f64; 3]>, Vec<[u32; 3]>);

/// A surface's mesh and, when it keeps them and they are `wanted`, its
/// survey points (not wanted: not decoded).
pub(crate) fn decode(
    data: &[u8],
    wanted: bool,
) -> Result<(Mesh, Option<crate::survey::StoredSurvey>), SessionError> {
    let bad = |m: &str| SessionError::Store(format!("surface data: {m}"));
    let raw =
        ohl_project_file::unpack(data, ohl_project_file::SURFACE_BYTES).map_err(|e| bad(&e))?;
    if raw.len() < 16 {
        return Err(bad("too short"));
    }
    let n = u64::from_le_bytes(raw[0..8].try_into().expect("8 bytes")) as usize;
    let m = u64::from_le_bytes(raw[8..16].try_into().expect("8 bytes")) as usize;
    let size = n
        .checked_mul(24)
        .zip(m.checked_mul(12))
        .and_then(|(a, b)| a.checked_add(b)?.checked_add(16));
    // The survey points after the mesh (session schema 10).
    let Some(size) = size.filter(|s| *s <= raw.len()) else {
        return Err(bad("size does not match"));
    };
    let survey = if wanted {
        crate::survey::decode_from(&raw[size..])?
    } else {
        None
    };
    let f = |o: usize| f64::from_le_bytes(raw[o..o + 8].try_into().expect("8 bytes"));
    let u = |o: usize| u32::from_le_bytes(raw[o..o + 4].try_into().expect("4 bytes"));
    let points = (0..n)
        .map(|k| {
            let o = 16 + 24 * k;
            [f(o), f(o + 8), f(o + 16)]
        })
        .collect();
    let base = 16 + 24 * n;
    let triangles = (0..m)
        .map(|k| {
            let o = base + 12 * k;
            [u(o), u(o + 4), u(o + 8)]
        })
        .collect();
    Ok(((points, triangles), survey))
}

/// The plan and height extent of `points` as JSON (`null`: none).
pub(crate) fn bounds_json(points: &[[f64; 3]]) -> String {
    let bounds = points.first().map(|&first| {
        points.iter().fold((first, first), |(mut lo, mut hi), p| {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
            (lo, hi)
        })
    });
    serde_json::to_string(&bounds).unwrap_or_else(|_| "null".into())
}

fn check_name(name: &str) -> Result<(), SessionError> {
    if name.trim().is_empty() || name.len() > 200 {
        return Err(refused(format!(
            "surface name \"{name}\": 1 to 200 characters"
        )));
    }
    Ok(())
}

impl Session {
    /// The surfaces kept in the project, by name.
    pub fn surfaces(&self) -> Result<Vec<SurfaceInfo>, SessionError> {
        let rows = self.conn.surfaces()?;
        let mut out = Vec::new();
        for row in rows {
            let crate::store::SurfaceRow {
                name,
                time,
                user,
                source,
                points,
                triangles,
                bounds,
            } = row;
            out.push(SurfaceInfo {
                name,
                time,
                user,
                source,
                points: points as u64,
                triangles: triangles as u64,
                bounds: serde_json::from_str(&bounds).ok().flatten(),
            });
        }
        Ok(out)
    }

    /// Surface `name`: its points and triangles.
    pub fn surface(&self, name: &str) -> Result<Mesh, SessionError> {
        let data: Option<Vec<u8>> = self.conn.surface_data(name)?;
        decode(
            &data.ok_or_else(|| refused(format!("no surface \"{name}\"")))?,
            false,
        )
        .map(|(m, _)| m)
    }

    /// The survey points surface `name` keeps (none: a surface imported
    /// as a mesh, or no such surface).
    pub fn surface_survey(
        &self,
        name: &str,
    ) -> Result<Option<crate::survey::StoredSurvey>, SessionError> {
        Ok(crate::survey::read(&*self.conn, name)?.and_then(|(_, s)| s))
    }

    /// Keeps a surface in the project (replacing one of that name).
    /// `source`: where it comes from, in words.
    pub fn put_surface(
        &self,
        user: &str,
        name: &str,
        source: &str,
        points: &[[f64; 3]],
        triangles: &[[u32; 3]],
    ) -> Result<(), SessionError> {
        self.put_surface_with(user, name, source, points, triangles, None)
    }

    /// [`Session::put_surface`] keeping the survey points the mesh is made
    /// from (O28 question 1): their changes are then logged
    /// ([`crate::Command::ChangeSurvey`]).
    pub fn put_surface_with(
        &self,
        user: &str,
        name: &str,
        source: &str,
        points: &[[f64; 3]],
        triangles: &[[u32; 3]],
        survey: Option<&crate::survey::StoredSurvey>,
    ) -> Result<(), SessionError> {
        self.require(user, Role::Designer)?;
        check_name(name)?;
        if let Some(t) = triangles
            .iter()
            .find(|t| t.iter().any(|&k| k as usize >= points.len()))
        {
            return Err(refused(format!(
                "surface \"{name}\": triangle {t:?} refers to a point beyond the {}",
                points.len()
            )));
        }
        let data = encode(points, triangles, survey)?;
        self.conn.put_surface(&crate::store::NewSurface {
            name,
            user,
            source,
            points: points.len() as i64,
            triangles: triangles.len() as i64,
            bounds: bounds_json(points),
            data,
        })
    }

    /// Renames surface `from` to `to` (a new name).
    pub fn rename_surface(&self, user: &str, from: &str, to: &str) -> Result<(), SessionError> {
        self.require(user, Role::Designer)?;
        check_name(to)?;
        if self.surfaces()?.iter().any(|s| s.name == to) {
            return Err(refused(format!("a surface \"{to}\" exists already")));
        }
        let n = self.conn.rename_surface(from, to)?;
        if n == 0 {
            return Err(refused(format!("no surface \"{from}\"")));
        }
        Ok(())
    }

    /// Removes surface `name` from the project.
    pub fn delete_surface(&self, user: &str, name: &str) -> Result<(), SessionError> {
        self.require(user, Role::Designer)?;
        let n = self.conn.delete_surface(name)?;
        if n == 0 {
            return Err(refused(format!("no surface \"{name}\"")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Role, Session};

    #[test]
    fn surfaces_are_kept_renamed_and_removed() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-surfaces-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.ohl");
        let s = Session::open(&path).unwrap();
        s.set_user("ann", "ann", Role::Admin).unwrap();
        s.set_user("ann", "vic", Role::Viewer).unwrap();
        let points = vec![[0.0, 0.0, 1.0], [10.0, 0.0, 2.0], [0.0, 10.0, 3.5]];
        let tris = vec![[0, 1, 2]];
        s.put_surface("ann", "ground", "test", &points, &tris)
            .unwrap();
        assert!(
            s.put_surface("vic", "x", "test", &points, &tris).is_err(),
            "viewer"
        );
        assert!(
            s.put_surface("ann", "bad", "test", &points, &[[0, 1, 3]])
                .is_err()
        );
        let info = s.surfaces().unwrap();
        assert_eq!(info.len(), 1);
        assert_eq!((info[0].points, info[0].triangles), (3, 1));
        assert_eq!(info[0].bounds, Some(([0.0, 0.0, 1.0], [10.0, 10.0, 3.5])));
        s.rename_surface("ann", "ground", "LiDAR ground").unwrap();
        drop(s);
        // Read back from the file.
        let s = Session::open(&path).unwrap();
        assert_eq!(s.surface("LiDAR ground").unwrap(), (points, tris));
        assert!(s.surface("ground").is_err());
        s.delete_surface("ann", "LiDAR ground").unwrap();
        assert!(s.surfaces().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
