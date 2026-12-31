// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The survey points a view draws** (2026-12-31): with Edit › Snap ›
//! Survey points ticked, the points of the ground surface are drawn as
//! dots in the 3D view, a cut's panel and the plan, and a click picks one
//! of those drawn and no other — as with the LiDAR points. (Before, they
//! were never drawn, and with an alignment tool held a click on the ground
//! took the nearest one without a word.)
//!
//! They are looked for once, when the view has come to rest, among the
//! points of the ground there near what the view looks at (no piece of a
//! ground is made for it), and kept while the view stays: a click and a
//! move of the pointer look at the dots drawn only. Where there are more
//! than [`MOST`] in the view none is drawn, and the view says so.

use eframe::egui;

type P = [f64; 3];

/// The most survey points a view draws.
pub const MOST: usize = 5000;

/// How far from what a view looks at survey points are drawn, m.
const FAR: f64 = 5000.0;

const COLOR: egui::Color32 = egui::Color32::from_rgb(230, 215, 120);

/// What there is to draw.
#[derive(Debug, Clone, Default, PartialEq)]
enum Found {
    #[default]
    Off,
    Points(std::sync::Arc<Vec<P>>),
    TooMany,
}

/// The survey points drawn in one view.
#[derive(Debug, Default)]
pub struct SurveyShown {
    /// What they were looked for in: the view, the ground.
    key: Option<(Vec<u64>, usize)>,
    /// The view of the last frame.
    view: Vec<u64>,
    found: Found,
    /// How often they were looked for (the tests).
    #[cfg(test)]
    pub looked: usize,
}

impl SurveyShown {
    /// The points drawn: what a click may pick.
    pub fn points(&self) -> std::sync::Arc<Vec<P>> {
        match &self.found {
            Found::Points(p) => p.clone(),
            _ => Default::default(),
        }
    }

    /// Looked for again when they are shown (`on`) and the view — `view`,
    /// its numbers — or the ground changed, once the view rests: those
    /// around `middle`, at most `reach` from it, that `seen` lets through.
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        model: &crate::model::Model,
        on: bool,
        view: Vec<u64>,
        (middle, reach): ([f64; 2], f64),
        seen: &dyn Fn(P) -> bool,
    ) {
        if !on || model.ground.is_none() {
            self.found = Found::Off;
            self.key = None;
            return;
        }
        let moving = !self.view.is_empty() && self.view != view;
        self.view.clone_from(&view);
        let ground = model.ground_drawn_key();
        // (Moving: those of before, where they are now.)
        if moving && self.key.as_ref().is_some_and(|k| k.1 == ground) {
            ctx.request_repaint_after(crate::view3d::MARKER_AFTER);
            return;
        }
        let key = Some((view, ground));
        if self.key == key {
            return;
        }
        self.key = key;
        #[cfg(test)]
        {
            self.looked += 1;
        }
        let Some(g) = model.ground_drawn() else {
            self.found = Found::Off;
            return;
        };
        let reach = reach.min(FAR);
        let (lo, hi) = (middle.map(|v| v - reach), middle.map(|v| v + reach));
        let mut out = Vec::new();
        for p in g.points_there(lo, hi).into_iter().flatten() {
            if (0..2).all(|k| lo[k] <= p[k] && p[k] <= hi[k]) && seen(*p) {
                if out.len() == MOST {
                    self.found = Found::TooMany;
                    return;
                }
                out.push(*p);
            }
        }
        self.found = Found::Points(out.into());
    }

    /// Draws them, or says why none is drawn.
    pub fn paint(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        screen: &dyn Fn(P) -> Option<egui::Pos2>,
    ) {
        if self.found == Found::TooMany {
            painter.text(
                rect.center_top() + egui::vec2(0.0, 8.0),
                egui::Align2::CENTER_TOP,
                TOO_MANY,
                egui::FontId::proportional(12.0),
                egui::Color32::from_rgb(255, 190, 60),
            );
        }
        for p in self.points().iter().filter_map(|p| screen(*p)) {
            if rect.contains(p) {
                painter.rect_filled(
                    egui::Rect::from_center_size(p, egui::Vec2::splat(3.0)),
                    0.0,
                    COLOR,
                );
            }
        }
    }
}

/// Said in a view with too many survey points to draw.
pub const TOO_MANY: &str = "Too many survey points in view: none drawn, none can be clicked — \
                            zoom in";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::{LidarShown, Selection, Snap, Snaps, pick_shown_at};

    /// The survey points are drawn while they can be clicked and picked
    /// only then, those drawn and no other; looked for once while the view
    /// stays; too many in view: none, said.
    #[test]
    fn only_survey_points_drawn_are_picked() {
        let mut m = crate::tests::synthetic();
        let points: Vec<P> = (0..200 * 200)
            .map(|k| {
                let (x, y) = (f64::from(k % 200) * 20.0, f64::from(k / 200) * 20.0);
                [x, y, 400.0 + x / 100.0]
            })
            .collect();
        m.ground = Some(
            ohl_terrain::Terrain::from_xyz(&points, None)
                .unwrap()
                .into(),
        );
        m.ground_tiles = None;
        let ctx = egui::Context::default();
        let mut s = SurveyShown::default();
        let mut snaps = Snaps(Default::default());
        snaps.0.insert(Snap::SurveyPoint);
        // (A plan of 1 px per m; the pointer 3 px beside a point.)
        let pick = |s: &SurveyShown| {
            let to = |p: P| Some(([p[0], -p[1]], 0.0));
            let (at, none) = ([2003.0, -2000.0], LidarShown::Nothing);
            pick_shown_at(&m, 0, &snaps, at, 14.0, &to, &none, &s.points()).0
        };
        let near = |s: &mut SurveyShown, on, reach: f64| {
            let view = vec![reach.to_bits()];
            s.update(&ctx, &m, on, view, ([2000.0; 2], reach), &|_| true);
        };
        near(&mut s, false, 200.0);
        assert!(s.points().is_empty());
        assert_eq!(pick(&s), Selection::None);
        near(&mut s, true, 200.0);
        assert_eq!(s.points().len(), 21 * 21);
        let p = [2000.0, 2000.0, 420.0];
        assert_eq!(pick(&s), Selection::SurveyPoint(p.into()));
        assert_eq!(
            crate::selection::position(&m, &pick(&s)),
            Some(p),
            "its own coordinates"
        );
        for _ in 0..50 {
            near(&mut s, true, 200.0);
        }
        assert_eq!(s.looked, 1);
        // Zoomed out: those of before while the view moves, then too many.
        near(&mut s, true, 2000.0);
        assert_eq!((s.looked, s.points().len()), (1, 21 * 21));
        near(&mut s, true, 2000.0);
        assert_eq!((s.looked, s.points().len()), (2, 0));
        assert_eq!(s.found, Found::TooMany);
        assert_eq!(pick(&s), Selection::None);
        near(&mut s, false, 2000.0);
        assert_eq!(s.found, Found::Off);
    }
}
