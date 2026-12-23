// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a 3D view of one object needs in any window: its standard views,
//! the camera moved by the mouse as the navigation scheme says, and the
//! picture drawn into the window.

use eframe::{egui, egui_wgpu};
use ohl_render::{Camera, GpuScene, Renderer};

use crate::navigation::{Drag, Mouse};

/// A standard view of the 3D view's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    /// Looking along +y (ahead), parallel projection.
    Front,
    /// Looking along -x (from the right of the line), parallel projection.
    Side,
    /// From above, +y up on the screen, parallel projection.
    Top,
    /// From the back left, above (the view a file opens with), in
    /// perspective.
    Iso,
}

impl Standard {
    /// Every standard view, in the order of the buttons: with the name and
    /// what it shows.
    pub const ALL: [(Standard, &'static str, &'static str); 4] = [
        (
            Standard::Front,
            "Front",
            "Looking along +y (ahead), parallel projection",
        ),
        (
            Standard::Side,
            "Side",
            "Looking along -x (from the right of the line), parallel projection",
        ),
        (
            Standard::Top,
            "Top",
            "From above, ahead (+y) up, parallel projection",
        ),
        (
            Standard::Iso,
            "Iso",
            "From the back left and above, in perspective",
        ),
    ];

    /// `camera` turned to this view (its target and distance kept).
    pub fn apply(self, camera: &mut Camera) {
        let (yaw, pitch, ortho): (f64, f64, bool) = match self {
            Standard::Front => (-90.0, 0.0, true),
            Standard::Side => (0.0, 0.0, true),
            Standard::Top => (-90.0, 89.9, true),
            Standard::Iso => (-135.0, 35.0, false),
        };
        camera.yaw = yaw.to_radians();
        camera.pitch = pitch.to_radians();
        camera.ortho = ortho;
    }
}

/// Where a 3D view is drawn: its renderer and the picture of it egui shows.
#[derive(Default)]
pub struct Canvas {
    renderer: Option<Renderer>,
    texture: Option<egui::TextureId>,
}

impl Canvas {
    /// Draws `layers` as `camera` sees them into `rect`.
    pub fn paint(
        &mut self,
        ui: &egui::Ui,
        rs: &egui_wgpu::RenderState,
        rect: egui::Rect,
        layers: &[&GpuScene],
        camera: &Camera,
    ) {
        let device = &rs.device;
        let renderer = self.renderer.get_or_insert_with(|| Renderer::new(device));
        let ppp = ui.ctx().pixels_per_point();
        let px = [
            (rect.width() * ppp).round().max(1.0) as u32,
            (rect.height() * ppp).round().max(1.0) as u32,
        ];
        let texture = renderer.render(device, &rs.queue, layers, camera, px);
        let view = texture.create_view(&eframe::wgpu::TextureViewDescriptor {
            format: Some(eframe::wgpu::TextureFormat::Rgba8Unorm),
            ..Default::default()
        });
        let filter = eframe::wgpu::FilterMode::Linear;
        let mut egui_renderer = rs.renderer.write();
        let id = match self.texture {
            Some(id) => {
                egui_renderer.update_egui_texture_from_wgpu_texture(device, &view, filter, id);
                id
            }
            None => {
                let id = egui_renderer.register_native_texture(device, &view, filter);
                self.texture = Some(id);
                id
            }
        };
        drop(egui_renderer);
        ui.painter_at(rect).image(
            id,
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }
}

/// Turns or pans `camera` by the drag of `response`, as the navigation
/// scheme in force says. `pivot`: the point a turn about the cursor goes
/// about, kept for the whole drag; `under`: the point under a place on the
/// screen.
pub fn drag_camera(
    ui: &egui::Ui,
    response: &egui::Response,
    camera: &mut Camera,
    pivot: &mut Option<[f64; 3]>,
    under: impl Fn(egui::Pos2) -> [f64; 3],
) {
    let mouse = Mouse::get(ui.ctx());
    let d = response.drag_delta();
    let modifiers = ui.input(|i| i.modifiers);
    let action = [
        egui::PointerButton::Primary,
        egui::PointerButton::Secondary,
        egui::PointerButton::Middle,
    ]
    .into_iter()
    .find(|b| response.dragged_by(*b))
    .map_or(Drag::None, |b| mouse.drag(b, modifiers));
    if action == Drag::Orbit && mouse.orbit_about_cursor && pivot.is_none() {
        let start = ui.input(|i| i.pointer.press_origin());
        *pivot = Some(start.map_or(camera.target, under));
    }
    let (dx, dy) = (f64::from(d.x), f64::from(d.y));
    match action {
        Drag::Orbit => match *pivot {
            Some(p) => camera.orbit_about(p, dx * 0.008, dy * 0.008),
            None => camera.orbit(dx * 0.008, dy * 0.008),
        },
        Drag::Pan => camera.pan(dx, dy, f64::from(response.rect.height())),
        Drag::Look | Drag::None => {}
    }
}

/// Zooms `camera` by the wheel over `response`, towards the point `under`
/// the cursor where the navigation scheme says so.
pub fn wheel_camera(
    ui: &egui::Ui,
    response: &egui::Response,
    camera: &mut Camera,
    under: impl Fn(egui::Pos2) -> [f64; 3],
) {
    if !response.hovered() {
        return;
    }
    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
    if scroll == 0.0 {
        return;
    }
    let f = (-f64::from(scroll) * 0.002).exp();
    let towards = response
        .hover_pos()
        .filter(|_| Mouse::get(ui.ctx()).zoom_to_cursor);
    match towards.map(under) {
        Some(t) => camera.zoom_towards(t, f),
        None => camera.zoom(f),
    }
}

/// Where the ray through `at` (points from the view's corner) meets the
/// plane facing the camera through its target.
pub fn on_plane(camera: &Camera, at: [f64; 2], size: [f64; 2]) -> Option<[f64; 3]> {
    let (a, d) = camera.ray(at, size)?;
    let eye = camera.eye();
    let n = [0, 1, 2].map(|k| eye[k] - camera.target[k]);
    let dn: f64 = (0..3).map(|k| d[k] * n[k]).sum();
    if dn.abs() <= 1e-12 {
        return None;
    }
    let s: f64 = (0..3)
        .map(|k| (camera.target[k] - a[k]) * n[k])
        .sum::<f64>()
        / dn;
    Some([0, 1, 2].map(|k| a[k] + s * d[k]))
}
