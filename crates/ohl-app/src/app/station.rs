// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Place by station in the application ([`crate::station_place`]): the
//! tool's click, the cursor snapped to the alignment each frame, the
//! window, what it would place drawn where it goes.

use super::*;
use crate::station_place::{self, Hover, StationWindow};
use crate::tools::Tool;

impl Ready {
    /// Where plan point `at` snaps on the window's alignment (no window:
    /// the nearest alignment); `hovers`: for the pointer only, no piece of
    /// the ground made for it.
    fn station_snap(&self, at: [f64; 3], hovers: bool) -> Option<Hover> {
        let views = self.model.alignment_views();
        let own = self.station.as_ref().and_then(|w| {
            views
                .iter()
                .find(|v| v.id == w.alignment && v.alignment.len() > 1)
        });
        let view = own.or_else(|| station_place::nearest(&views, at))?;
        let step = self
            .station
            .as_ref()
            .map_or(station_place::DEFAULT_STEP, |w| w.step);
        let snap = if hovers {
            station_place::snap_there
        } else {
            station_place::snap
        };
        Some(snap(&self.model, view, at, step))
    }

    /// Place by station used on `target` at ground point `at`: the window
    /// opens there (open: takes the station and offset clicked).
    pub(super) fn station_click(&mut self, target: &Selection, at: Option<[f64; 3]>) {
        let at = at.or_else(|| match target {
            Selection::Structure(id) => self.model.line.structure(id).map(|s| s.position),
            _ => None,
        });
        // A structure clicked: the one moved or copied (unless another
        // user moves it).
        if let Selection::Structure(id) = target {
            let lock = ohl_server::lock_target(
                &self.model.project_line(),
                ohl_session::Kind::Structure,
                id,
            );
            if let Some(user) = self.model.locked_by_other(&lock) {
                self.status = Some((format!("{id} is being moved by {user}"), true));
                return;
            }
            match self.station.as_mut() {
                Some(w) => {
                    w.pick(&self.model, id);
                }
                None => {
                    self.station = StationWindow::of_structure(&self.model, id);
                    self.popup_open = false;
                }
            }
            if self.station.is_none() {
                self.status = Some((
                    "Place by station: the line has no alignment yet (New alignment lays one out)"
                        .into(),
                    true,
                ));
            }
            return;
        }
        let hover = at.and_then(|a| self.station_snap(a, false));
        if let Some(w) = self.station.as_mut() {
            if let Some(h) = &hover {
                w.take(h);
            }
            return;
        }
        if !self
            .model
            .alignment_views()
            .iter()
            .any(|v| v.alignment.len() > 1)
        {
            self.status = Some((
                "Place by station: the line has no alignment yet (New alignment lays one out)"
                    .into(),
                true,
            ));
            return;
        }
        self.station = Some(StationWindow::new(&self.model, hover.as_ref()));
        self.popup_open = false;
    }

    /// What the Place by station window would place, for the views (made
    /// again only when the window or the line changed).
    pub(super) fn station_ghost(&mut self) -> Option<crate::span_tool::Ghost> {
        let w = self.station.as_ref()?;
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{w:?}").hash(&mut h);
        self.model.line_version.hash(&mut h);
        let key = h.finish();
        if let Some((k, g)) = &self.station_drawn
            && *k == key
        {
            return Some(g.clone());
        }
        let g = w.ghost(&self.model);
        self.station_drawn = Some((key, g.clone()));
        Some(g)
    }

    /// What the Place by station window `w` would join (O27.2), made
    /// again only when the window or the line changed.
    fn station_joining(&mut self, w: &StationWindow) -> std::sync::Arc<station_place::Joining> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{w:?}").hash(&mut h);
        self.model.line_version.hash(&mut h);
        let key = h.finish();
        if let Some((k, j)) = &self.station_joining
            && *k == key
        {
            return j.clone();
        }
        let j = std::sync::Arc::new(match w.plan(&self.model) {
            Ok(plan) => w.joining(&self.model, &plan),
            Err(_) => station_place::Joining::default(),
        });
        self.station_joining = Some((key, j.clone()));
        j
    }
}

/// Place by station each frame: the window closed when another tool is
/// taken; the cursor's station and offset for the 3D view; the window.
pub(super) fn station_frame(ctx: &egui::Context, r: &mut Ready) {
    if r.hotbar.tool() != Tool::Station {
        if r.station.is_some() || r.view3d.station_hover.is_some() {
            // (The views drop what it drew in the next frame.)
            ctx.request_repaint();
        }
        r.station = None;
        r.station_drawn = None;
        r.station_joining = None;
        r.view3d.station_hover = None;
        return;
    }
    let hover = r
        .measure_hover
        .as_ref()
        .and_then(|u| u.at)
        .and_then(|at| r.station_snap(at, true));
    r.view3d.station_hover = hover.map(|h| (h.at, h.text));
    let Some(mut w) = r.station.take() else {
        return;
    };
    w.case = r.case;
    let joining = r.station_joining(&w);
    let mut out = station_place::Out::None;
    super::windows::tool_window(r, "station", w.title()).show(ctx, |ui| {
        out = station_place::ui(ui, &mut w, &r.model, &joining);
    });
    let typing = ctx.text_edit_focused();
    if out == station_place::Out::None {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            out = station_place::Out::Cancel;
        } else if !typing && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            out = station_place::Out::Apply;
        }
    }
    if out != station_place::Out::None {
        ctx.request_repaint();
    }
    match out {
        station_place::Out::Cancel => {
            r.station_drawn = None;
            r.station_joining = None;
        }
        station_place::Out::Apply => match w.command(&r.model) {
            Ok((what, command)) => {
                if r.perform(crate::edit::Action::Command { what, command }) {
                    r.station_drawn = None;
                } else {
                    w.refused = r.status.as_ref().map(|s| s.0.clone());
                    r.station = Some(w);
                }
            }
            Err(e) => {
                w.refused = Some(e);
                r.station = Some(w);
            }
        },
        station_place::Out::None => r.station = Some(w),
    }
}
