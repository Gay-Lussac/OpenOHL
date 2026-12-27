// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A network's **terrain background** (roadmap O50) handed out: the tiles of
//! one background file ([`ohl_background::photo`],
//! [`ohl_background::height`]) by the queues of [`crate::fetch`].
//!
//! - **The file** is named by whoever starts the server
//!   ([`super::NetOptions::background`]), never by a client, and only read.
//!   Damaged or missing, the server runs on without a background and says so
//!   in its log and among its settings; it looks again every few seconds.
//! - **Who sees what.** The levels kept everywhere are for everybody on the
//!   network. A finer tile is for who sees a line within the file's corridor
//!   of it: the same distance the tiles were made with, reckoned from the
//!   lines the user sees. One they may not see answers as one that is not
//!   there, after the same look into the file.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ohl_background::height::{self, HeightModel, HeightStore};
use ohl_background::photo::{self, Credit, PhotoModel, PhotoStore};
use ohl_session::Kind;

use crate::fetch::{
    Area, BackgroundKind, FetchItem, Got, HEIGHT, HEIGHT_WEB, Hub, Lines, PHOTO, READERS, Shelf,
};
use crate::network_rights as nr;
use crate::server::Job;

/// A reach from here on means everywhere, m.
const EVERYWHERE: f64 = 1e200;

/// The hub of a network's server started with background file `path`.
pub(super) fn hub(
    path: Option<&Path>,
    jobs: &std::sync::mpsc::Sender<Job>,
) -> Result<Arc<Hub>, String> {
    let Some(path) = path else {
        return Ok(Hub::empty());
    };
    let shelves = (0..READERS).map(|_| File::new(path)).collect();
    let (ask, tell) = (jobs.clone(), jobs.clone());
    Hub::start(
        shelves,
        Box::new(move |client| {
            let _ = ask.send(Job::LinesSeen { client });
        }),
        Box::new(move |_| {
            let _ = tell.send(Job::Backgrounds);
        }),
    )
}

/// A background file, read by one thread.
struct File {
    path: PathBuf,
    photos: Option<(PhotoStore, PhotoModel, String)>,
    heights: Option<(HeightStore, HeightModel, String)>,
}

/// The name of a grid: other corners or another cell, another name.
fn grid_name(kind: &str, crs: &str, x0: f64, y0: f64, cell: f64) -> String {
    let mut n = crate::fetch::digest(format!("{kind} {crs} {x0} {y0} {cell}").as_bytes());
    n.truncate(16);
    n
}

impl File {
    fn new(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            photos: None,
            heights: None,
        }
    }

    fn photo(&self, i: &FetchItem, area: &Area) -> Result<Option<Vec<u8>>, String> {
        let Some((store, m, _)) = self.photos.as_ref().filter(|p| p.2 == i.of) else {
            return Ok(None);
        };
        let far = m.reach >= EVERYWHERE || i.level >= m.far_level;
        let there = (m.finest..=m.coarsest).contains(&i.level);
        let may = there
            && (far || {
                // Kept in whole squares of the last level before the far one.
                let up = (i32::from(m.far_level) - 1 - i32::from(i.level)).min(31);
                let square = (m.far_level - 1, i.x >> up, i.y >> up);
                area.reaches(m.tile_bounds(square), m.reach)
            });
        // One not allowed: the same look, at a place nothing is kept at.
        store.data((if may { i.level } else { i8::MAX }, i.x, i.y))
    }

    fn height(&self, i: &FetchItem, area: &Area) -> Result<Option<Vec<u8>>, String> {
        let Some((store, m, _)) = self.heights.as_ref().filter(|h| h.2 == i.of) else {
            return Ok(None);
        };
        let at = |v: i32| u32::try_from(v).ok();
        let place = u8::try_from(i.level).ok().zip(at(i.x)).zip(at(i.y));
        let place = place.map(|((l, x), y)| (l, x, y)).filter(|(l, x, y)| {
            let n = m.tiles(*l);
            *l < m.levels && *x < n.0 && *y < n.1
        });
        let may = place.filter(|(l, x, y)| {
            let reach = if *l >= m.far_level { m.far } else { m.near };
            // Coarse heights near the lines alone (a project's own file):
            // where they end would tell of the lines.
            reach >= EVERYWHERE
                || matches!(area, Area::All)
                || *l < m.far_level && area.reaches(m.tile_bounds(*l, *x, *y), reach)
        });
        let (l, x, y) = may.unwrap_or((u8::MAX, 0, 0));
        store.data(l, x, y)
    }
}

impl Shelf for File {
    fn look(&mut self) -> Result<Vec<BackgroundKind>, String> {
        self.photos = None;
        self.heights = None;
        let file = |e: String| format!("{}: {e}", self.path.display());
        if !self.path.is_file() {
            return Err(file("there is no such file".into()));
        }
        let mut kinds = Vec::new();
        if let Some(s) = PhotoStore::read_only(&self.path)?
            && let Some(m) = s.model()?
        {
            let of = grid_name(PHOTO, &m.crs, m.x0, m.y0, m.px);
            let all = m.reach >= EVERYWHERE;
            kinds.push(BackgroundKind {
                kind: PHOTO.into(),
                of: of.clone(),
                crs: m.crs.clone(),
                x0: m.x0,
                y0: m.y0,
                cell: m.px,
                side: ohl_background::TILE,
                finest: m.finest,
                coarsest: m.coarsest,
                everywhere: if all { m.finest } else { m.far_level },
                credit: s.credit(Credit::Photo)?,
            });
            self.photos = Some((s, m, of));
        }
        if let Some(s) = HeightStore::read_only(&self.path)?
            && let Some(m) = s.model()?
        {
            let of = grid_name(HEIGHT, &m.crs, m.x0, m.y0, m.spacing);
            let coarsest = i8::try_from(m.levels - 1).unwrap_or(i8::MAX);
            let far = i8::try_from(m.far_level).unwrap_or(i8::MAX);
            let credit = photo::credit_in(&self.path, Credit::Heights)?;
            let kind = BackgroundKind {
                kind: HEIGHT.into(),
                of: of.clone(),
                crs: m.crs.clone(),
                x0: m.x0,
                y0: m.y0,
                cell: m.spacing,
                side: height::CELLS,
                finest: 0,
                coarsest,
                everywhere: if m.near >= EVERYWHERE { 0 } else { far },
                credit,
            };
            kinds.push(BackgroundKind {
                kind: HEIGHT_WEB.into(),
                ..kind.clone()
            });
            kinds.push(kind);
            self.heights = Some((s, m, of));
        }
        Ok(kinds)
    }

    fn read(&mut self, item: &FetchItem, area: &Area) -> Result<Got, String> {
        let got = match item.kind.as_str() {
            PHOTO => self.photo(item, area)?,
            HEIGHT => self.height(item, area)?,
            HEIGHT_WEB => match self.height(item, area)? {
                Some(d) => Some(height::for_browsers(&d)?),
                None => None,
            },
            _ => return Ok(Got::Unknown),
        };
        Ok(got.map_or(Got::Nothing, |d| Got::Blocks(vec![d])))
    }
}

impl super::NetHost {
    /// The lines client `client` sees, in plan (none: all there are): its
    /// alignments, its structures and the spans of the sections it sees.
    /// Laid out by the reading threads, not here.
    pub(super) fn lines_of(&mut self, client: u64) -> Option<Lines> {
        let mut out = Lines::default();
        let Some(rights) = self.client_rights(client) else {
            return Some(out);
        };
        if rights.sees_everything() {
            return None;
        }
        for (code, m) in &mut self.models {
            if !rights.sees_some_of_line(code) {
                continue;
            }
            let super::Model {
                session, places, ..
            } = m;
            let see = |session: &mut ohl_session::Session, kind: Kind, ids: Vec<String>| {
                let ids = ids.into_iter();
                ids.filter(|id| nr::visible(&rights, code, session, places, kind, id))
                    .collect::<std::collections::HashSet<_>>()
            };
            let ids = session.line().alignments.iter().map(|a| a.id.clone());
            let ids = ids.collect();
            let alignments = see(session, Kind::Alignment, ids);
            let ids = session.line().sections.iter().map(|s| s.id.clone());
            let ids = ids.collect();
            let sections = see(session, Kind::Section, ids);
            let line = session.line();
            let plan = |p: &[f64; 3]| [p[0], p[1]];
            let structures: std::collections::HashMap<&str, [f64; 2]> = (line.structures.iter())
                .filter(|s| {
                    let place = places.get(Kind::Structure, &s.id);
                    nr::sees(&rights, code, Kind::Structure, &s.id, place)
                })
                .map(|s| (s.id.as_str(), plan(&s.position)))
                .collect();
            let points: std::collections::HashMap<&str, [f64; 2]> = (line.alignment_points.iter())
                .map(|p| (p.id.as_str(), plan(&p.position)))
                .collect();
            for a in line
                .alignments
                .iter()
                .filter(|a| alignments.contains(&a.id))
            {
                let at = a.points.iter().filter_map(|p| points.get(p.as_str()));
                out.alignments.push(at.copied().collect());
            }
            for s in line.sections.iter().filter(|s| sections.contains(&s.id)) {
                let at = |p: &ohl_line::SectionPoint| structures.get(p.structure.as_str()).copied();
                let spans = s.points.windows(2);
                (out.spans).extend(spans.filter_map(|w| Some((at(&w[0])?, at(&w[1])?))));
            }
            // In the line's order: those without a span follow one another.
            let seen = |s: &ohl_line::Structure| structures.get(s.id.as_str()).copied();
            out.structures
                .extend(line.structures.iter().filter_map(seen));
        }
        Some(out)
    }
}
