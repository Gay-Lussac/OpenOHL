// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure and its foundation in 3D. What is dragged on it is the
//! foundation panel's ([`ohl_foundation_ui::FoundationPanel::drag_in_space`]);
//! all else turns the view. The structure is drawn as OHL-Structure draws it
//! (`ohl_structure_scene`), the foundation as its panel hands it over.

use eframe::{egui, egui_wgpu};
use ohl_foundation_ui::{
    ADD_A_FOUNDATION, SET_BARS, SET_BOREHOLES, STEEL_INSIDE, TYPE, TypeEntry, types_menu,
};
use ohl_render::{Bounds, Camera, GpuScene, Scene};
use ohl_structure_edit::{Geometry, compass_radius};
use ohl_structure_scene::{Members, compass_labels, scene};
use ohl_ui::navigation::Mouse;
use ohl_ui::view3d::{self, Canvas, Standard};

/// How far under and over the feet Foundation shows, m.
const ROUND_FEET: [f64; 2] = [5.0, 3.0];
/// How far to each side the ground is shown boreholes are set on, m, and how
/// steeply it is looked at at the least, degrees.
const ROUND_GROUND: f64 = 22.0;
const FROM_ABOVE: f64 = 40.0;
/// How wide the window of Set boreholes is with two of them, points.
const TOOL_WIDE: f64 = 480.0;

/// What is drawn.
pub struct Shown<'a> {
    pub geometry: &'a Geometry,
    /// Another one whenever the structure is drawn otherwise.
    pub stamp: u64,
    /// The ground at its feet, m.
    pub foot: f64,
    pub feet: &'a [[f64; 3]],
    /// The plan angle that means ahead along the line, degrees.
    pub ahead: f64,
    /// The foundation, as `FoundationPanel::scene` gives it.
    pub foundation: Option<(u64, Option<Scene>)>,
}

/// Where the view goes on the next frame.
#[derive(Clone, Copy, PartialEq)]
enum Go {
    Whole,
    Foundation,
    Ground,
}

/// The view's state.
#[derive(Default)]
pub struct View {
    camera: Option<Camera>,
    go: Option<Go>,
    standard: Option<Standard>,
    orbit_pivot: Option<[f64; 3]>,
    structure: Option<(u64, [GpuScene; 2])>,
    foundation: Option<(u64, GpuScene)>,
    canvas: Canvas,
    /// The pointer is on something to be dragged: its button does not move
    /// the camera.
    pub taken: bool,
}

/// What was drawn, for what is dragged on it.
pub struct Seen {
    /// Its button Add a foundation was clicked.
    pub add: bool,
    /// Bars are to be set.
    pub bars: bool,
    /// Boreholes are to be set.
    pub holes: bool,
    /// The type the foundation is to be made.
    pub kind: Option<usize>,
    pub response: egui::Response,
    pub camera: Camera,
}

fn bounds(points: impl Iterator<Item = [f64; 3]>) -> Option<Bounds> {
    points.fold(None, |b: Option<Bounds>, p| {
        let b = b.unwrap_or(Bounds { min: p, max: p });
        Some(Bounds {
            min: [0, 1, 2].map(|k| b.min[k].min(p[k])),
            max: [0, 1, 2].map(|k| b.max[k].max(p[k])),
        })
    })
}

/// The camera that shows `b`, looked at from `before`'s side.
fn fit(b: &Bounds, before: Option<Camera>, aspect: f32) -> Camera {
    let mut c = Camera::fit(b);
    c.distance *= 1.3 * (1.0 / f64::from(aspect).min(1.0)).max(1.0);
    c.pitch = 15f64.to_radians();
    if let Some(b) = before {
        (c.yaw, c.pitch, c.ortho) = (b.yaw, b.pitch, b.ortho);
    }
    c
}

impl View {
    /// The key of the foundation drawn now.
    pub fn foundation_key(&self) -> Option<u64> {
        self.foundation.as_ref().map(|f| f.0)
    }

    /// The feet and what is under them, on the next frame.
    pub fn look_at_foundation(&mut self) {
        self.go = Some(Go::Foundation);
    }

    /// The ground round the structure, from above, on the next frame.
    pub fn look_at_ground(&mut self) {
        self.go = Some(Go::Ground);
    }

    /// The view close to `feet`: `half` m to all sides (tests).
    #[cfg(test)]
    pub fn look_at(&mut self, feet: &[[f64; 3]], half: f64) {
        if let Some(mut b) = bounds(feet.iter().copied()) {
            b.min = b.min.map(|v| v - half);
            b.max = b.max.map(|v| v + half);
            self.camera = Some(fit(&b, self.camera, 1.0));
        }
    }

    /// The view; `steel`: whether the steel inside the foundation is shown
    /// (none: nothing of it is given); `types`: those the foundation can be
    /// made.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        rs: Option<&egui_wgpu::RenderState>,
        shown: Shown<'_>,
        steel: &mut Option<bool>,
        types: &[TypeEntry],
    ) -> Option<Seen> {
        let Some(rs) = rs else {
            ui.centered_and_justified(|ui| ui.label("The 3D view needs a GPU (wgpu)."));
            return None;
        };
        let g = shown.geometry;
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let foot = [0.0, 0.0, shown.foot];
        let go = self
            .go
            .take()
            .or(self.camera.is_none().then_some(Go::Whole));
        let aspect = rect.width() / rect.height().max(1.0);
        match go {
            Some(Go::Whole) => {
                let r = compass_radius(g) * 1.25;
                let round = [[r, 0.0], [-r, 0.0], [0.0, r], [0.0, -r]];
                let round = round.map(|[x, y]| [x, y, shown.foot]);
                let all = g.all().chain([foot]).chain(round);
                let b = bounds(all).expect("the foot at least");
                self.camera = Some(fit(&b, self.camera, aspect));
            }
            Some(Go::Foundation) => {
                let [under, over] = ROUND_FEET;
                let feet = shown.feet.iter().copied().chain([foot]);
                let mut b = bounds(feet).expect("the foot at least");
                b.min = [b.min[0] - 1.0, b.min[1] - 1.0, b.min[2] - under];
                b.max = [b.max[0] + 1.0, b.max[1] + 1.0, b.max[2] + over];
                self.camera = Some(fit(&b, self.camera, aspect));
            }
            Some(Go::Ground) => {
                let [min, max] = [-ROUND_GROUND, ROUND_GROUND].map(|v| [v, v, shown.foot]);
                // (The tool's window stands at the right: the structure into
                // the middle of what it leaves free.)
                let [w, h] = [rect.width(), rect.height()].map(f64::from);
                let free = if w > 1.5 * TOOL_WIDE {
                    w - TOOL_WIDE
                } else {
                    w
                };
                let mut c = fit(&Bounds { min, max }, self.camera, aspect);
                c.pitch = c.pitch.max(FROM_ABOVE.to_radians());
                if let Some(p) = view3d::on_plane(&c, [w - free / 2.0, h / 2.0], [w, h]) {
                    c.target = p;
                }
                self.camera = Some(c);
            }
            None => {}
        }
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        let camera = self.camera.as_mut().expect("set above");
        if let Some(s) = self.standard.take() {
            s.apply(camera);
        }
        // (A middle drag's end shows the whole, as OHL-Structure's.)
        if Mouse::get(ui.ctx()).fit_asked(&response) {
            self.go = Some(Go::Whole);
        }
        let seen = *camera;
        let under = |p: egui::Pos2| {
            let at = [p.x - rect.min.x, p.y - rect.min.y].map(f64::from);
            view3d::on_plane(&seen, at, size).unwrap_or(seen.target)
        };
        let taken = self.taken && response.dragged_by(egui::PointerButton::Primary);
        if response.dragged() && !taken {
            view3d::drag_camera(ui, &response, camera, &mut self.orbit_pivot, under);
        } else {
            self.orbit_pivot = None;
        }
        view3d::wheel_camera(ui, &response, camera, under);
        let camera = *camera;

        if self.structure.as_ref().is_none_or(|s| s.0 != shown.stamp) {
            let members = Members {
                solids: &[],
                plates: &[],
                usage: &[],
            };
            let (main, levels) = scene(g, shown.foot, &[], shown.ahead, &[], &[], &members, &[]);
            let both = [&main, &levels.far].map(|s| GpuScene::new(&rs.device, s));
            self.structure = Some((shown.stamp, both));
        }
        match shown.foundation {
            Some((key, Some(s))) => {
                self.foundation = Some((key, GpuScene::new(&rs.device, &s)));
            }
            Some((_, None)) => {}
            None => self.foundation = None,
        }
        let layers: Vec<&GpuScene> = (self.structure.iter())
            .flat_map(|s| &s.1)
            .chain(self.foundation.as_ref().map(|f| &f.1))
            .collect();
        self.canvas.paint(ui, rs, rect, &layers, &camera);
        compass_labels(
            &ui.painter_at(rect),
            rect,
            &camera.projector(size),
            g,
            shown.foot,
            shown.ahead,
        );
        let ([add, bars, holes], kind) = self.buttons(ui, rect, steel, types);
        Some(Seen {
            add,
            bars,
            holes,
            kind,
            response,
            camera,
        })
    }

    /// The buttons over the view's top left; whether a foundation is to be
    /// added, whether bars and whether boreholes are to be set, and the type
    /// it is to be made.
    fn buttons(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        steel: &mut Option<bool>,
        types: &[TypeEntry],
    ) -> ([bool; 3], Option<usize>) {
        let mut asked = [false; 3];
        let mut kind = None;
        let bar = egui::Rect::from_min_size(
            rect.min + egui::vec2(6.0, 6.0),
            egui::vec2((rect.width() - 12.0).max(0.0), 28.0),
        );
        let bar = egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::left_to_right(egui::Align::Center));
        ui.scope_builder(bar, |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for (s, name, tip) in Standard::ALL {
                if ui.small_button(name).on_hover_text(tip).clicked() {
                    self.standard = Some(s);
                }
            }
            if ui
                .small_button("Structure")
                .on_hover_text("Show the whole structure")
                .clicked()
            {
                self.go = Some(Go::Whole);
            }
            if ui
                .small_button("Foundation")
                .on_hover_text("Show the feet and what is under them")
                .clicked()
            {
                self.go = Some(Go::Foundation);
            }
            if let Some(on) = steel
                && ui
                    .add(egui::Button::selectable(*on, STEEL_INSIDE).small())
                    .on_hover_text(
                        "The bars, stubs, plates and bolts in the concrete, which is seen \
                         through. Red: in the same place as something else",
                    )
                    .clicked()
            {
                *on = !*on;
                ui.ctx().request_repaint();
            }
            ui.separator();
            asked[0] = ui
                .small_button(format!("{ADD_A_FOUNDATION}\u{2026}"))
                .on_hover_text(
                    "A new one, its shape picked and its measures set here under the feet",
                )
                .clicked();
            if !types.is_empty() {
                let button = egui::Button::new(TYPE).small();
                let (r, menu) = egui::containers::menu::MenuButton::from_button(button)
                    .ui(ui, |ui| types_menu(ui, types));
                r.on_hover_text(
                    "Each foot by itself, tied two by two, or all four: the sizes that still \
                     apply stay",
                );
                kind = menu.and_then(|m| m.inner);
            }
            asked[1] = ui
                .small_button(format!("{SET_BARS}\u{2026}"))
                .on_hover_text("Click a face of the concrete, then give its cover and its bars")
                .clicked();
            asked[2] = ui
                .small_button(format!("{SET_BOREHOLES}\u{2026}"))
                .on_hover_text("Click where they are on the ground, then give their layers")
                .clicked();
        });
        if self.go.is_some() || self.standard.is_some() {
            ui.ctx().request_repaint();
        }
        (asked, kind)
    }
}
