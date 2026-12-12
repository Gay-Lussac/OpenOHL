// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Moving a project into another coordinate system: every project line
//! and the terrain surfaces, together. (Point clouds
//! are kept by `ohl-pointcloud`; the application moves them too.)

use crate::{Command, Role, Session, SessionError, objects_of, refused};

/// Moves points in place (e.g. an `ohl_crs::Transformation`).
pub type Move<'a> = &'a dyn Fn(&mut [[f64; 3]]) -> Result<(), String>;

impl Session {
    /// Moves the project into coordinate system `crs` (what
    /// `ohl_crs::Crs::parse` takes) with `transform`: every project line
    /// (one log entry each, kind `reproject`, which cannot be undone — the
    /// surfaces would not follow) and every surface (triangles kept).
    /// Returns the number of lines moved. Heights are whatever `transform` makes of them.
    /// Admins only: it changes everything at once.
    ///
    /// Cost: the line's objects are all written again; each surface is
    /// decoded and encoded (~50 ns per point). Run it on a copy
    /// ([`Session::copy_to`]): on an error the project may be half moved.
    pub fn reproject(
        &mut self,
        user: &str,
        crs: &str,
        transform: Move<'_>,
    ) -> Result<usize, SessionError> {
        self.require(user, Role::Admin)?;
        let moved = |line: &ohl_line::Line, what: &str| -> Result<ohl_line::Line, SessionError> {
            let mut line = line.clone();
            line.transform_coordinates(transform)
                .map_err(|e| refused(format!("{what}: {e}")))?;
            line.crs = crs.to_owned();
            line.validate()
                .map_err(|e| refused(format!("{what} after the move: {e}")))?;
            Ok(line)
        };
        // Every line and surface moved first: a failure changes nothing.
        let mut lines = Vec::new();
        for info in self.lines()? {
            let line = self.line_named(&info.name)?;
            if line.structures.is_empty() && line.sections.is_empty() && line.name.is_empty() {
                continue;
            }
            lines.push((
                info.name.clone(),
                moved(line, &format!("branch {}", info.name))?,
            ));
        }
        let mut surfaces = Vec::new();
        for s in self.surfaces()? {
            let (mut points, triangles) = self.surface(&s.name)?;
            transform(&mut points).map_err(|e| refused(format!("surface {}: {e}", s.name)))?;
            // Its survey points moved alike (O28 question 1).
            let mut survey = self.surface_survey(&s.name)?;
            if let Some(survey) = &mut survey {
                let mut xyz: Vec<[f64; 3]> = survey.points.iter().map(|p| p.xyz).collect();
                transform(&mut xyz).map_err(|e| refused(format!("surface {}: {e}", s.name)))?;
                for (p, m) in survey.points.iter_mut().zip(xyz) {
                    p.xyz = m;
                }
            }
            surfaces.push((s, points, triangles, survey));
        }
        for (name, line) in &lines {
            let commands = objects_of(line)
                .into_iter()
                .map(|(kind, id, value)| Command::Put {
                    kind,
                    id,
                    value,
                    ord: None,
                })
                .collect();
            self.with_line(name, |s| {
                s.apply_as(
                    user,
                    Command::Batch { commands },
                    "reproject",
                    None,
                    false,
                    false,
                )
            })?;
        }
        for (s, points, triangles, survey) in surfaces {
            self.put_surface_with(
                user,
                &s.name,
                &s.source,
                &points,
                &triangles,
                survey.as_ref(),
            )?;
        }
        Ok(lines.len())
    }
}
