// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure in 3D, in its own axes: joints, members, points, wire
//! points and strings, the ground at the feet with a compass. A click
//! picks (Shift + click adds), a drag from a joint or point moves it
//! (snapped to a grid or onto a joint: one undo step), elsewhere it turns
//! the view. Attach joints are ringed in orange, support joints marked
//! with a green triangle; the rigid links (a point at an offset from its
//! joint) are drawn as solid magenta rods, picked like their point. With
//! the Link tool ([`crate::link_tool`]) a click chooses the point, then
//! its joint; a right-click on a point opens its menu (Link…, Unlink).

use eframe::egui;
use eframe::egui_wgpu;
use ohl_render::{Bounds, Camera, GpuScene, Scene};
use ohl_structure_edit::symmetry::move_to;
use ohl_structure_edit::{
    Geometry, Handle, StructureFile, compass_radius, pick, pick_at, position,
};
use ohl_structure_scene::{
    ATTACH, BOLT_PIXELS, EQUIPMENT, Members, NEAR_PIXELS, PICKED, POINT, RIGID, SUPPORT, WIRE,
    bolt_scene, compass_labels, fits, scene,
};
use ohl_ui::view3d::{self, Canvas, Standard};

/// What the view asks of the application (taken after it is drawn).
#[derive(Debug, Clone, PartialEq)]
pub enum ViewAction {
    /// A click with the Link tool: on this (a point, or a joint the point
    /// may be linked to; none: nothing there).
    LinkClick(Option<Handle>),
    /// A right-click with the Link tool: cancel.
    Cancel,
    /// A click with an acting tool ([`crate::tools::Tool`]) on this (none:
    /// nothing there), and where it meets the plane facing the camera
    /// through the point looked at.
    ToolClick(Option<Handle>, Option<[f64; 3]>),
}

/// What the 3D view's right-click menu is of.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuOn {
    /// A joint, member, point or wire point (selected with the click).
    Object(Handle),
    /// What is selected (several, or nothing under the pointer).
    Selection,
}

/// How to move around in the view and what the colours mean (the "?"
/// button's hover text, Help › Controls), for the navigation scheme in
/// force (View › Navigation).
pub fn controls(mouse: ohl_ui::navigation::Mouse) -> String {
    let moving = if mouse == ohl_ui::navigation::Mouse::CAD {
        "Navigation CAD: middle drag pans, Shift + middle drag turns about the point under the \
         cursor, the wheel zooms towards the cursor, a double middle-click shows the whole \
         structure; a left drag leaves the view. The wheel never changes the tool: click a \
         hotbar slot, keys 1-9 or E (the inventory).\n"
    } else {
        "Navigation Orbit: drag turns the view, right or middle drag pans, the wheel zooms.\n"
    };
    format!("{moving}{CONTROLS_REST}")
}

/// The part of [`controls`] every scheme shares.
const CONTROLS_REST: &str = "Click: select (Shift + click: select another, or drop it); with a \
     tool of the hotbar held, a click uses it.\n\
     Shift + drag: a box, what is whole inside it is selected too.\n\
     Move tool: drag a joint or point to move it (snapped to the grid, or onto a joint; one \
     undo step).\n\
     Hotbar: keys 1-9 hold a tool, E: the inventory, Escape: let go of the tool.\n\
     Right-click a joint, member or point: its menu (Inspector, Detail view, delete, insert \
     a joint, a point on the joint, link, unlink); elsewhere with something selected: the \
     selection's menu. Delete: delete what is selected (asked first).\n\
     Axes: x right of the line (red), y ahead (green), z up (blue).";

/// A drag moving a joint or a (wire) point.
#[derive(Debug, Clone)]
struct Move {
    handle: Handle,
    /// A point of the plane it moves in (facing the camera).
    on: [f64; 3],
    /// The plane's normal.
    normal: [f64; 3],
}

/// What the bolts' scene was built from: the solids' generation and how
/// many bolts.
type BoltsKey = (u64, usize);

/// The 3D view.
#[derive(Default)]
pub struct View {
    camera: Option<Camera>,
    canvas: Canvas,
    gpu: Option<GpuScene>,
    /// The solids' levels of detail: near (edges, thin work lines), far
    /// (work lines as before), and the typical profile's size, m.
    levels: Option<(GpuScene, GpuScene, f64)>,
    /// The bolts (2026-11-05), by the solids they were built from (not
    /// built again on a pick: a bolt is never coloured), and the typical
    /// bolt's diameter, m; drawn with the solids near, once a bolt is a
    /// few pixels wide.
    bolts: Option<(BoltsKey, GpuScene, f64)>,
    /// The scene needs building.
    dirty: bool,
    drag: Option<Move>,
    /// The corner a selection box was started at (a drag with Shift held).
    boxed: Option<egui::Pos2>,
    /// A panel's drawing over the structure (loads, results), by its key.
    overlay: Option<(u64, GpuScene)>,
    /// The foundation under it, by its key.
    foundation: Option<(u64, GpuScene)>,
    /// What the right-click menu is of (the last right-click).
    pub menu_on: Option<MenuOn>,
    /// Where it was drawn last and its camera (the hotbar's place;
    /// `View::screen_of` in the tests).
    last: Option<(egui::Rect, Camera)>,
    /// The joint under the pointer with the Link tool and a point chosen.
    pub link_hover: Option<String>,
    /// A standard view asked for (a button), turned to on the next frame.
    pub standard: Option<Standard>,
    /// A box to zoom on (its lowest and highest corners), on the next
    /// frame: a row double-clicked in a table ([`View::zoom_on`]).
    zoom: Option<([f64; 3], [f64; 3])>,
    /// Where a click under the pointer would pick, or where a dragged
    /// joint or point lands (the snap marker, [`ohl_ui::snap_marker`]):
    /// the click's own search, again only when the pointer, the view or
    /// the structure changed.
    pub snap_hover: ohl_ui::snap_marker::Hover,
    /// How often the scene was built (part of the marker's key).
    scenes_built: u64,
    /// The point a turn about the cursor goes about, for the drag going
    /// on (CAD scheme).
    orbit_pivot: Option<[f64; 3]>,
    /// A double middle-click asked for the whole structure: fitted at
    /// the start of the next frame.
    fit_next: bool,
}

/// What the view needs to draw and edit.
pub struct ViewInput<'a> {
    /// The structure's geometry.
    pub g: &'a Geometry,
    /// Level of the feet.
    pub foot: f64,
    /// Picked, in order.
    pub selected: &'a mut Vec<Handle>,
    /// Grid a dragged joint or point snaps to, m (0: none).
    pub grid: f64,
    /// The angle that means ahead.
    pub ahead: f64,
    /// What the last action did (or why not: `true`).
    pub message: &'a mut Option<(String, bool)>,
    /// A panel's drawing over the structure (loads, results) and its key:
    /// the scene only when the key is not the one drawn
    /// ([`View::overlay_key`]; none: keep it).
    pub overlay: Option<(u64, Option<Scene>)>,
    /// The foundation it stands on, as `overlay` ([`View::foundation_key`]).
    pub foundation: Option<(u64, Option<Scene>)>,
    /// What a generator would build: lines drawn over the structure.
    pub preview: &'a [[[f64; 3]; 2]],
    /// The Link tool, when held.
    pub link: Option<&'a mut crate::link_tool::LinkTool>,
    /// The joints a point may be linked to: id, position, attach joint
    /// already ([`crate::link_tool::linkable`]).
    pub linkable: &'a [(String, [f64; 3], bool)],
    /// The moment of each point's offset in the case the results show:
    /// label, in words.
    pub moments: &'a [(String, String)],
    /// The volumes on the strings to draw (none: not shown).
    pub volumes: &'a [ohl_structure_link::VolumeMesh],
    /// The members' steel as the joint details place them
    /// ([`crate::solids`]; a member without one, or whose work line has
    /// moved since, drawn as its work line).
    pub solids: &'a [ohl_structure_link::MemberSolid],
    /// The plates and splices' covers as solids (2026-11-05), drawn with
    /// the members' solids.
    pub plates: &'a [ohl_structure_link::PlateSolid],
    /// The bolts as solids (2026-11-05), drawn with the members' solids.
    pub bolts: &'a [ohl_structure_link::BoltSolid],
    /// The solids' generation the bolts were made in (their scene is
    /// built again when it changes).
    pub bolts_generation: u64,
    /// The members' colours by usage, with results shown (empty: as
    /// usual).
    pub usage: &'a [(String, [u8; 4])],
    /// The joints' colours by their details (View › Joints by their
    /// details; empty: as usual).
    pub joint_colors: &'a [(String, [u8; 4])],
    /// What the view asks of the application.
    pub action: &'a mut Option<ViewAction>,
    /// The members are coloured by usage (the results): the legend shown.
    pub usage_legend: bool,
    /// The tool held ([`crate::tools`]): a joint or point moves only with
    /// Move; a click acts with an acting tool.
    pub tool: crate::tools::Tool,
}

impl View {
    /// The key of the overlay drawn now (its scene is not built again
    /// while the key stays).
    pub fn overlay_key(&self) -> Option<u64> {
        self.overlay.as_ref().map(|o| o.0)
    }

    /// The key of the foundation drawn now.
    pub fn foundation_key(&self) -> Option<u64> {
        self.foundation.as_ref().map(|o| o.0)
    }

    /// Draws the scene again on the next frame.
    pub fn redraw(&mut self) {
        self.dirty = true;
    }

    /// The whole structure in view on the next frame.
    pub fn fit(&mut self) {
        self.camera = None;
    }

    /// The view centred on the box from `min` to `max` on the next frame,
    /// near enough to fill it (decided 2026-11-04: "if i double click on a
    /// member or a joint i would like the view to zoom on that point"); the
    /// direction looked from kept.
    pub fn zoom_on(&mut self, min: [f64; 3], max: [f64; 3]) {
        self.zoom = Some((min, max));
    }

    /// Where the view was drawn last.
    pub fn rect(&self) -> Option<egui::Rect> {
        self.last.map(|l| l.0)
    }

    /// The camera (tests).
    #[cfg(test)]
    pub fn camera(&self) -> Option<Camera> {
        self.camera
    }

    /// The camera set (tests).
    #[cfg(test)]
    pub fn set_camera(&mut self, c: Camera) {
        self.camera = Some(c);
    }

    /// Where `p` (local axes) was drawn on the screen last (tests).
    #[cfg(test)]
    pub fn screen_of(&self, p: [f64; 3]) -> Option<egui::Pos2> {
        let (rect, camera) = self.last?;
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        camera.projector(size)(p).map(|(q, _)| rect.min + egui::vec2(q[0] as f32, q[1] as f32))
    }

    /// The view; edits go into `file`. Its response (its right-click menu
    /// is the application's, [`crate::context_menu`]); none without a GPU.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        rs: Option<&egui_wgpu::RenderState>,
        file: &mut StructureFile,
        v: ViewInput<'_>,
    ) -> Option<egui::Response> {
        let Some(rs) = rs else {
            ui.centered_and_justified(|ui| ui.label("The 3D view needs a GPU (wgpu)."));
            return None;
        };
        let g = v.g;
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        if std::mem::take(&mut self.fit_next) {
            self.camera = None;
        }
        let camera = self.camera.get_or_insert_with(|| {
            let mut b: Option<Bounds> = None;
            // The structure, its feet and the compass's angles written
            // around it on the ground (2026-10-26: "270° left" and "180°
            // back" were under the hotbar).
            let r = compass_radius(g) * 1.25;
            let compass = [[r, 0.0], [-r, 0.0], [0.0, r], [0.0, -r]].map(|[x, y]| [x, y, v.foot]);
            for p in g.all().chain([[0.0, 0.0, v.foot]]).chain(compass) {
                let b = b.get_or_insert(Bounds { min: p, max: p });
                b.min = [0, 1, 2].map(|k| b.min[k].min(p[k]));
                b.max = [0, 1, 2].map(|k| b.max[k].max(p[k]));
            }
            let b = b.expect("the feet at least");
            let mut c = Camera::fit(&b);
            let aspect = f64::from(rect.width() / rect.height().max(1.0));
            c.distance *= 1.3 * (1.0 / aspect.min(1.0)).max(1.0);
            c.pitch = 15f64.to_radians();
            // Centred in the room above the hotbar (its height at the
            // bottom of the view): the target lowered by half of it.
            let height = f64::from(rect.height());
            c.target[2] -= 0.5 * HOTBAR_ROOM * c.metres_per_pixel(height);
            c
        });
        if let Some(s) = self.standard.take() {
            s.apply(camera);
            // The whole structure was in view: it still is, its foot above
            // the hotbar (2026-12-21: a front view had it under the tools).
            // Zoomed in, the zoom stays.
            let (lo, hi) = g
                .all()
                .map(|p| p[2])
                .chain([v.foot])
                .fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
            let height = f64::from(rect.height());
            let now = camera.metres_per_pixel(height);
            if now * height > 0.8 * (hi - lo) {
                let need = (hi - lo) / (height - HOTBAR_ROOM - 60.0).max(50.0);
                camera.distance *= (need / now).max(1.0);
                camera.target[2] =
                    0.5 * (lo + hi) - 0.5 * HOTBAR_ROOM * camera.metres_per_pixel(height);
            }
        }
        if let Some((min, max)) = self.zoom.take() {
            let b = Bounds { min, max };
            camera.target = b.centre();
            // A joint: a few metres away; a member: its length in view.
            camera.distance = (b.radius() * 2.6).max(3.0);
        }
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        let local = |p: egui::Pos2| [f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y)];
        let cam = *camera;
        let projector = cam.projector(size);
        let project = |p: [f64; 3]| projector(p).map(|(q, _)| q);
        let linking = v.link.as_ref().map(|l| l.point.clone());
        // The snap distance (View › Snap distance; 2 px less, as before it
        // was a setting).
        let marker = ohl_ui::snap_marker::Settings::get(ui.ctx());
        let radius = marker.radius(2.0);
        // The joint under the pointer while a point is chosen (any but a
        // support joint; only an attach joint takes the link).
        let joint_at = |at: [f64; 2]| -> Option<(String, [f64; 3], bool)> {
            v.linkable
                .iter()
                .filter_map(|(id, p, attach)| {
                    let q = project(*p)?;
                    let d = (q[0] - at[0]).hypot(q[1] - at[1]);
                    (d <= radius).then_some((d, id.clone(), *p, *attach))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id, p, attach)| (id, p, attach))
        };
        let hover = response
            .hover_pos()
            .filter(|_| matches!(linking, Some(Some(_))))
            .and_then(|p| joint_at(local(p)));
        self.link_hover = hover.as_ref().map(|h| h.0.clone());
        // What a click at `at` picks and the point it snapped to: the one
        // search of every click and the snap marker. The Link tool: a
        // point, else (a point chosen) the joint under the pointer.
        let click_pick = |at: [f64; 2]| -> Option<(Handle, [f64; 2])> {
            match pick_at(g, &project, at, radius) {
                Some((Handle::Point(l), q)) if linking.is_some() => Some((Handle::Point(l), q)),
                _ if matches!(linking, Some(Some(_))) => {
                    joint_at(at).and_then(|(id, p, _)| project(p).map(|q| (Handle::Joint(id), q)))
                }
                other => other,
            }
        };
        if linking.is_some() {
            // The Link tool: a click chooses the point, then its joint; a
            // right-click cancels.
            if response.secondary_clicked() {
                *v.action = Some(ViewAction::Cancel);
            } else if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let picked = click_pick(local(pos)).map(|(h, _)| h);
                *v.action = Some(ViewAction::LinkClick(picked));
                self.dirty = true;
            }
        } else if response.secondary_clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            // The right-click menu ([`crate::context_menu`]): of what is
            // under the pointer (selected), or of the selection (an object
            // of a selection of several, or nothing under the pointer).
            self.menu_on = match pick(g, &project, local(pos), radius) {
                Some(h) if v.selected.len() > 1 && v.selected.contains(&h) => {
                    Some(MenuOn::Selection)
                }
                Some(h) => {
                    *v.selected = vec![h.clone()];
                    Some(MenuOn::Object(h))
                }
                None if !v.selected.is_empty() => Some(MenuOn::Selection),
                None => None,
            };
            self.dirty = true;
        }
        if linking.is_some() {
            self.menu_on = None;
        }
        // The navigation scheme in force; the point under `at` (screen,
        // local): what is picked there, else where the ray meets the plane
        // facing the camera through the target.
        let mouse = ohl_ui::navigation::Mouse::get(ui.ctx());
        let on_plane = |here: [f64; 2]| view3d::on_plane(&cam, here, size);
        let under = |here: [f64; 2]| {
            pick_at(g, &project, here, radius)
                .and_then(|(h, _)| position(g, &h))
                .or_else(|| on_plane(here))
                .unwrap_or(cam.target)
        };
        // An acting tool: a click acts (on what is under the pointer, or
        // where it meets the plane facing the camera through the target).
        use crate::tools::Tool;
        let acting = !matches!(
            v.tool,
            Tool::Select | Tool::Move | Tool::Symmetry | Tool::Link | Tool::MovePoint
        );
        if linking.is_none()
            && acting
            && response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let here = local(pos);
            let picked = click_pick(here).map(|(h, _)| h);
            let at = on_plane(here);
            *v.action = Some(ViewAction::ToolClick(picked, at));
            self.dirty = true;
        }
        // Picking: a click picks, Shift + click adds.
        if linking.is_none()
            && !acting
            && response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let shift = ui.input(|i| i.modifiers.shift);
            match click_pick(local(pos)).map(|(h, _)| h) {
                Some(h) if shift => {
                    if let Some(k) = v.selected.iter().position(|x| *x == h) {
                        v.selected.remove(k);
                    } else {
                        v.selected.push(h);
                    }
                }
                Some(h) => *v.selected = vec![h],
                None if !shift => v.selected.clear(),
                None => {}
            }
            self.dirty = true;
        }
        // A drag with Shift held draws a box: what is whole inside it is
        // selected too, on release.
        if linking.is_none()
            && self.drag.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && ui.input(|i| i.modifiers.shift)
        {
            self.boxed = ui
                .input(|i| i.pointer.press_origin())
                .or(response.interact_pointer_pos());
        }
        let mut box_now = None;
        if let Some(from) = self.boxed {
            let to = ui.input(|i| i.pointer.latest_pos()).unwrap_or(from);
            let b = egui::Rect::from_two_pos(from, to);
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.boxed = None;
            } else if response.dragged_by(egui::PointerButton::Primary) {
                box_now = Some(b);
            } else {
                self.boxed = None;
                let held = crate::select_more::in_box(g, &project, local(b.min), local(b.max));
                *v.message = Some((
                    if held.is_empty() {
                        "nothing whole in the box".to_owned()
                    } else {
                        format!("in the box: {}", crate::select_more::count(&held))
                    },
                    false,
                ));
                crate::select_more::add(v.selected, held);
                self.dirty = true;
            }
        }
        let boxing = box_now.is_some();
        // With the Move tool, a drag from a joint or point moves it;
        // elsewhere (and with any other tool) it turns the view.
        if linking.is_none()
            && v.tool == Tool::Move
            && !boxing
            && response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
            && let Some((h, _)) = click_pick(local(pos))
            && !matches!(h, Handle::Member(_))
            && let Some(at) = position(g, &h)
        {
            let eye = cam.eye();
            let n = [0, 1, 2].map(|k| eye[k] - cam.target[k]);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
            *v.selected = vec![h.clone()];
            file.begin(&format!("move {}", h.describe()));
            self.drag = Some(Move {
                handle: h,
                on: at,
                normal: n.map(|x| x / len),
            });
        }
        // Where a dragged joint or point lands this frame (snapped).
        let mut drag_at: Option<[f64; 3]> = None;
        if let Some(m) = self.drag.clone() {
            if response.dragged_by(egui::PointerButton::Primary)
                && let Some(pos) = response.interact_pointer_pos()
                && let Some((a, d)) = cam.ray(local(pos), size)
            {
                let dn: f64 = (0..3).map(|k| d[k] * m.normal[k]).sum();
                if dn.abs() > 1e-9 {
                    let s: f64 = (0..3).map(|k| (m.on[k] - a[k]) * m.normal[k]).sum::<f64>() / dn;
                    let mut at = [0, 1, 2].map(|k| a[k] + s * d[k]);
                    if v.grid > 0.0 {
                        at = at.map(|x| (x / v.grid).round() * v.grid);
                    }
                    // Onto a joint near the pointer.
                    let here = local(pos);
                    if let Some((_, p, _)) = g.joints.iter().find(|j| {
                        Handle::Joint(j.0.clone()) != m.handle
                            && project(j.1)
                                .is_some_and(|q| (q[0] - here[0]).hypot(q[1] - here[1]) < 8.0)
                    }) {
                        at = *p;
                    }
                    drag_at = Some(at);
                    if position(g, &m.handle) != Some(at) {
                        let what = m.handle.describe();
                        match file.edit(&format!("move {what}"), |doc, t| {
                            move_to(doc, t, &m.handle, at)
                        }) {
                            Ok(()) => {
                                self.dirty = true;
                                *v.message = Some((
                                    format!("{what} at {:.3}, {:.3}, {:.3} m", at[0], at[1], at[2]),
                                    false,
                                ));
                            }
                            Err(e) => {
                                *v.message = Some((e, true));
                                self.drag = None;
                            }
                        }
                    }
                }
            }
            if !response.dragged() {
                self.drag = None;
                file.end();
            }
        } else if response.dragged() && !boxing {
            let camera = self.camera.as_mut().expect("set above");
            let at = |p| under(local(p));
            view3d::drag_camera(ui, &response, camera, &mut self.orbit_pivot, at);
        }
        if !response.dragged() {
            self.orbit_pivot = None;
        }
        let camera = self.camera.as_mut().expect("set above");
        view3d::wheel_camera(ui, &response, camera, |p| under(local(p)));
        // A double middle-click (CAD): the whole structure, next frame.
        if mouse.fit_asked(&response) {
            self.fit_next = true;
            ui.ctx().request_repaint();
        }
        // The snap marker: where a dragged joint or point lands; else where
        // a click would pick (none while the view is turned or panned).
        let to_pos = |q: [f64; 2]| rect.min + egui::vec2(q[0] as f32, q[1] as f32);
        match response.hover_pos() {
            Some(pos) if marker.show && drag_at.is_some() => {
                let q = drag_at.and_then(project).map(to_pos);
                self.snap_hover.found(pos, 0, q);
            }
            Some(pos) if marker.show && self.drag.is_none() && !response.dragged() => {
                let key = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    [
                        cam.target[0],
                        cam.target[1],
                        cam.target[2],
                        cam.distance,
                        cam.yaw,
                        cam.pitch,
                        size[0],
                        size[1],
                    ]
                    .map(f64::to_bits)
                    .hash(&mut h);
                    (cam.ortho, self.scenes_built, self.dirty, &linking).hash(&mut h);
                    (rect.min.x.to_bits(), rect.min.y.to_bits()).hash(&mut h);
                    marker.distance.to_bits().hash(&mut h);
                    h.finish()
                };
                if self.snap_hover.stale(pos, key) {
                    let q = click_pick(local(pos)).map(|(_, q)| to_pos(q));
                    self.snap_hover.found(pos, key, q);
                }
            }
            _ => self.snap_hover.clear(),
        }
        // Draw.
        let device = &rs.device;
        if self.dirty || self.gpu.is_none() {
            self.scenes_built += 1;
            let (main, levels) = scene(
                g,
                v.foot,
                v.selected,
                v.ahead,
                v.preview,
                v.volumes,
                &Members {
                    solids: v.solids,
                    plates: v.plates,
                    usage: v.usage,
                },
                v.joint_colors,
            );
            self.gpu = Some(GpuScene::new(device, &main));
            self.levels = Some((
                GpuScene::new(device, &levels.near),
                GpuScene::new(device, &levels.far),
                levels.size,
            ));
            self.dirty = false;
        }
        // The bolts: built once per solids (a pick leaves them).
        let bolts_key = (v.bolts_generation, v.bolts.len());
        if self.bolts.as_ref().is_none_or(|b| b.0 != bolts_key) {
            self.bolts = (!v.bolts.is_empty()).then(|| {
                let (scene, size) = bolt_scene(v.bolts);
                (bolts_key, GpuScene::new(device, &scene), size)
            });
        }
        let camera = *self.camera.as_ref().expect("set above");
        // The solids' level of detail, for the display only: their edges
        // and thin work lines once a profile is a few pixels wide; else
        // their work lines drawn as before (the steel too thin to see).
        let mpp = camera.metres_per_pixel(f64::from(rect.height()));
        let near = self.levels.as_ref().map(|l| l.2 / mpp >= NEAR_PIXELS);
        let bolts_seen = near == Some(true)
            && self
                .bolts
                .as_ref()
                .is_some_and(|b| b.2 / mpp >= BOLT_PIXELS);
        self.last = Some((rect, camera));
        for (now, drawn) in [
            (v.overlay, &mut self.overlay),
            (v.foundation, &mut self.foundation),
        ] {
            match now {
                Some((key, Some(scene))) if drawn.as_ref().is_none_or(|o| o.0 != key) => {
                    *drawn = Some((key, GpuScene::new(device, &scene)));
                }
                Some(_) => {}
                None => *drawn = None,
            }
        }
        let layers: Vec<&GpuScene> = self
            .gpu
            .iter()
            .chain(
                self.levels
                    .as_ref()
                    .map(|l| if near == Some(true) { &l.0 } else { &l.1 }),
            )
            .chain(self.bolts.as_ref().filter(|_| bolts_seen).map(|b| &b.1))
            .chain(self.foundation.as_ref().map(|o| &o.1))
            .chain(self.overlay.as_ref().map(|o| &o.1))
            .collect();
        self.canvas.paint(ui, rs, rect, &layers, &camera);
        let painter = ui.painter_at(rect);
        compass_labels(&painter, rect, &camera.projector(size), g, v.foot, v.ahead);
        labels(&painter, rect, &camera.projector(size), g, v.selected);
        marks(
            &painter,
            rect,
            &camera.projector(size),
            g,
            v.selected,
            v.moments,
        );
        if let Some(Some(point)) = &linking {
            link_marks(
                &painter,
                rect,
                &camera.projector(size),
                g,
                v.linkable,
                point,
                hover.as_ref(),
            );
        }
        if v.usage_legend {
            usage_legend(&painter, rect);
        } else if v.solids.iter().any(|m| m.misfit)
            || v.plates.iter().any(|p| p.misfit)
            || v.bolts.iter().any(|b| b.clash)
        {
            misfit_legend(&painter, rect);
        }
        self.snap_hover.paint(&painter);
        if let Some(b) = box_now {
            let c = ui.visuals().selection.stroke.color;
            painter.rect_filled(b, 0.0, c.gamma_multiply(0.12));
            painter.rect_stroke(b, 0.0, egui::Stroke::new(1.0, c), egui::StrokeKind::Inside);
        }
        self.buttons(ui, rect);
        // A member under the pointer: how it is drawn.
        let words = response
            .hover_pos()
            .filter(|_| self.drag.is_none() && linking.is_none() && !response.dragged())
            .and_then(|p| match pick(g, &project, local(p), radius) {
                Some(Handle::Member(id)) => Some(member_words(g, v.solids, &id)),
                _ => None,
            });
        let response = match words {
            Some(w) => response.on_hover_text_at_pointer(w),
            None => response,
        };
        Some(response)
    }

    /// The buttons over the view's top left: the standard views, Fit, and
    /// "?" (the controls on hover).
    fn buttons(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let bar = egui::Rect::from_min_size(
            rect.min + egui::vec2(6.0, 6.0),
            egui::vec2((rect.width() - 12.0).max(0.0), 28.0),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(bar)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for (s, name, tip) in Standard::ALL {
                    if ui.small_button(name).on_hover_text(tip).clicked() {
                        self.standard = Some(s);
                        ui.ctx().request_repaint();
                    }
                }
                if ui
                    .small_button("Fit")
                    .on_hover_text("Show the whole structure (the view a file opens with)")
                    .clicked()
                {
                    self.fit();
                    ui.ctx().request_repaint();
                }
                ui.small_button("?")
                    .on_hover_text(controls(ohl_ui::navigation::Mouse::get(ui.ctx())));
            },
        );
    }
}

/// The colours of the members coloured by usage (the results), at the
/// view's bottom right.
fn usage_legend(painter: &egui::Painter, rect: egui::Rect) {
    let near = crate::results_tab::NEAR_FULL * 100.0;
    let unsafe_mark = ohl_structure_link::NOT_SAFE;
    let rows = [
        (Some(1.5), "", "over 100 %".to_owned()),
        (Some(0.95), "", format!("{near:.0} to 100 %")),
        (Some(0.5), unsafe_mark, "not on the safe side".to_owned()),
        (Some(0.5), "", format!("under {near:.0} %")),
        (None, "", "not all checked".to_owned()),
    ];
    let font = egui::FontId::proportional(12.0);
    let line = 16.0;
    let size = egui::vec2(150.0, line * (rows.len() as f32 + 1.0) + 8.0);
    let at = rect.right_bottom() - size - egui::vec2(8.0, 8.0);
    painter.rect_filled(
        egui::Rect::from_min_size(at, size),
        3.0,
        egui::Color32::from_black_alpha(190),
    );
    painter.text(
        at + egui::vec2(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        "Members by usage",
        font.clone(),
        egui::Color32::WHITE,
    );
    for (k, (u, governs, text)) in rows.iter().enumerate() {
        let y = at.y + 4.0 + line * (k as f32 + 1.0) + line / 2.0;
        let c = crate::results_tab::usage_colour(*u, governs);
        painter.line_segment(
            [egui::pos2(at.x + 8.0, y), egui::pos2(at.x + 28.0, y)],
            egui::Stroke::new(3.0, egui::Color32::from_rgb(c[0], c[1], c[2])),
        );
        painter.text(
            egui::pos2(at.x + 34.0, y),
            egui::Align2::LEFT_CENTER,
            text,
            font.clone(),
            egui::Color32::WHITE,
        );
    }
}

/// What red steel means, in the view's lower right corner (2026-12-21):
/// shown while some is drawn and the members are not coloured by usage.
fn misfit_legend(painter: &egui::Painter, rect: egui::Rect) {
    let [r, g, b, _] = crate::close_up::MISFIT;
    let text = painter.layout_no_wrap(
        "red: does not fit at a joint yet (not a strength result)".to_owned(),
        egui::FontId::proportional(12.0),
        egui::Color32::WHITE,
    );
    let size = text.size() + egui::vec2(42.0, 8.0);
    let at = rect.right_bottom() - size - egui::vec2(8.0, 8.0);
    let frame = egui::Rect::from_min_size(at, size);
    painter.rect_filled(frame, 3.0, egui::Color32::from_black_alpha(190));
    painter.line_segment(
        [
            egui::pos2(at.x + 8.0, frame.center().y),
            egui::pos2(at.x + 28.0, frame.center().y),
        ],
        egui::Stroke::new(3.0, egui::Color32::from_rgb(r, g, b)),
    );
    painter.galley(at + egui::vec2(34.0, 4.0), text, egui::Color32::WHITE);
}

/// Over the view: attach joints ringed, support joints marked with a
/// triangle; the rigid link of the point picked described (its joint,
/// offset, length, the moment in the case the results show).
fn marks(
    painter: &egui::Painter,
    rect: egui::Rect,
    projector: &impl Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    g: &Geometry,
    selected: &[Handle],
    moments: &[(String, String)],
) {
    let at =
        |p: [f64; 3]| projector(p).map(|(q, _)| rect.min + egui::vec2(q[0] as f32, q[1] as f32));
    let rgb = |c: [u8; 4]| egui::Color32::from_rgb(c[0], c[1], c[2]);
    for (id, p, support) in &g.joints {
        let Some(q) = at(*p) else { continue };
        if g.attach.contains(id) {
            painter.circle_stroke(q, 7.0, egui::Stroke::new(2.0, rgb(ATTACH)));
        } else if *support {
            let r = 7.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    q + egui::vec2(0.0, 1.0),
                    q + egui::vec2(-r, r + 4.0),
                    q + egui::vec2(r, r + 4.0),
                ],
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(2.0, rgb(SUPPORT)),
            ));
        }
    }
    for h in selected {
        let Handle::Point(l) = h else { continue };
        let Some(link) = g.links.iter().find(|x| &x.label == l) else {
            continue;
        };
        let Some(q) = at(link.to) else { continue };
        let o = link.offset();
        let mut text = format!(
            "rigid link {l} — joint {}, offset ({:.3}, {:.3}, {:.3}) m, {:.3} m",
            link.joint,
            o[0],
            o[1],
            o[2],
            link.length()
        );
        for (_, m) in moments.iter().filter(|m| &m.0 == l) {
            text.push_str(&format!("\n{m}"));
        }
        note(painter, q + egui::vec2(12.0, 12.0), text, rgba(RIGID));
    }
}

/// A colour of the scene's (RGBA bytes) for egui.
fn rgba(c: [u8; 4]) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// The Link tool with a point chosen: the attach joints ringed (only
/// they take a link), a line to the one under the pointer with the
/// offset's length and moment arm; another joint under the pointer says
/// why it takes none.
fn link_marks(
    painter: &egui::Painter,
    rect: egui::Rect,
    projector: &impl Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    g: &Geometry,
    linkable: &[(String, [f64; 3], bool)],
    point: &str,
    hover: Option<&(String, [f64; 3], bool)>,
) {
    let at =
        |p: [f64; 3]| projector(p).map(|(q, _)| rect.min + egui::vec2(q[0] as f32, q[1] as f32));
    let green = egui::Color32::from_rgb(120, 240, 140);
    for (_, p, _) in linkable.iter().filter(|j| j.2) {
        if let Some(q) = at(*p) {
            painter.circle_stroke(q, 10.0, egui::Stroke::new(2.0, green));
        }
    }
    let Some(from) = g.points.iter().find(|p| p.0 == point).map(|p| p.1) else {
        return;
    };
    let Some((id, j, attach)) = hover else { return };
    if !attach {
        if let Some(a) = at(*j) {
            note(
                painter,
                a + egui::vec2(14.0, -24.0),
                format!("joint {id}: {}", ohl_structures::NOT_ATTACH),
                rgba(ATTACH),
            );
        }
        return;
    }
    if let (Some(a), Some(b)) = (at(*j), at(from)) {
        painter.circle_stroke(a, 13.0, egui::Stroke::new(3.0, egui::Color32::WHITE));
        painter.line_segment([a, b], egui::Stroke::new(2.0, egui::Color32::WHITE));
        let o = [0, 1, 2].map(|k| from[k] - j[k]);
        note(
            painter,
            a + egui::vec2(14.0, -24.0),
            format!(
                "link {point} to joint {id}: {}",
                crate::link_tool::offset_words(o)
            ),
            egui::Color32::WHITE,
        );
    }
}

/// A view note: text in the colour of the object it is about (the link
/// drawn white, a rigid link magenta, a joint taking no link orange),
/// without a box (the project's rule for notes in a view), kept inside
/// the view.
fn note(painter: &egui::Painter, at: egui::Pos2, text: String, color: egui::Color32) {
    let galley = painter.layout_no_wrap(text, egui::FontId::proportional(13.0), color);
    let clip = painter.clip_rect().shrink(4.0);
    let size = galley.size();
    let at = egui::pos2(
        at.x.min(clip.right() - size.x).max(clip.left()),
        at.y.min(clip.bottom() - size.y).max(clip.top()),
    );
    painter.galley(at, galley, color);
}

/// The height the hotbar takes at the bottom of the 3D view, points
/// (the tools' hotbar): the structure is fitted above it.
const HOTBAR_ROOM: f64 = 64.0;

/// The scene of `g` with `solids` and the colours by `usage`, nothing
/// picked, as drawn near: its lines, points and triangles (tests).
#[cfg(test)]
pub fn scene_for_tests(
    g: &Geometry,
    solids: &[ohl_structure_link::MemberSolid],
    usage: &[(String, [u8; 4])],
) -> (usize, usize, usize) {
    let members = Members {
        solids,
        plates: &[],
        usage,
    };
    let (s, l) = scene(g, 0.0, &[], 0.0, &[], &[], &members, &[]);
    let (a, b) = (s.counts(), l.near.counts());
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

/// How member `id` is drawn, in words (its hover).
fn member_words(g: &Geometry, solids: &[ohl_structure_link::MemberSolid], id: &str) -> String {
    let Some((_, a, b, section)) = g.members.iter().find(|m| m.0 == id) else {
        return id.to_owned();
    };
    match solids.iter().find(|m| m.member == id && fits(m, *a, *b)) {
        Some(m) if m.shaped => format!(
            "{id} — {}: its profile as the joint details place it (turned by its roll, \
             seated on what it bolts onto), its steel stopping {:.0} and {:.0} mm short of \
             its work points; the thin line is its work line",
            m.section,
            m.cut[0] * 1000.0,
            m.cut[1] * 1000.0
        ),
        Some(m) => format!(
            "{id} — {}: a section of values only (no shape), drawn as a square of its area \
             as the joint details draw it",
            m.section
        ),
        None if *section => format!(
            "{id}: drawn as its work line (a stick) — its profile is not placed: Display \
             options › Profiles as placed off, below level 3, an extension shown, its leg \
             lowered by a leg extension chosen in the line, or the joint details still being \
             worked out"
        ),
        None => format!("{id}: no cross-section — drawn as its work line (a stick)"),
    }
}

/// The texts over the view: the points and wire
/// points (with their set), what is picked, how to move around.
fn labels(
    painter: &egui::Painter,
    rect: egui::Rect,
    projector: &impl Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    g: &Geometry,
    selected: &[Handle],
) {
    // Labels outside the dots, away from the middle of the view.
    let screen = |p: [f64; 3]| {
        projector(p).map(|(q, _)| {
            let at = rect.min + egui::vec2(q[0] as f32, q[1] as f32);
            if at.x < rect.center().x {
                (at + egui::vec2(-7.0, -7.0), egui::Align2::RIGHT_BOTTOM)
            } else {
                (at + egui::vec2(7.0, -7.0), egui::Align2::LEFT_BOTTOM)
            }
        })
    };
    let font = egui::FontId::proportional(12.0);
    let rgb = |c: [u8; 4]| egui::Color32::from_rgb(c[0], c[1], c[2]);
    for (l, p) in &g.points {
        if let Some((q, align)) = screen(*p) {
            painter.text(q, align, l, font.clone(), rgb(POINT));
        }
    }
    for (l, p, set) in &g.wires {
        if let Some((q, align)) = screen(*p) {
            let text = set.map_or(l.clone(), |s| format!("{l} (set {s})"));
            painter.text(q, align, text, font.clone(), rgb(WIRE));
        }
    }
    for e in &g.equipment {
        if let Some((q, align)) = screen(e.at) {
            painter.text(q, align, &e.name, font.clone(), rgb(EQUIPMENT));
        }
    }
    for h in selected {
        if let (Handle::Joint(id) | Handle::Member(id), Some(p)) = (h, position(g, h))
            && let Some((q, align)) = screen(p)
        {
            painter.text(q, align, id, font.clone(), rgb(PICKED));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Members<'static> = Members {
        solids: &[],
        plates: &[],
        usage: &[],
    };

    /// The volumes on the strings are drawn as triangles of the scene, as
    /// many as their meshes hold.
    #[test]
    fn the_volumes_are_triangles_of_the_scene() {
        let g = Geometry::default();
        let tri = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let v = vec![ohl_structure_link::VolumeMesh {
            string: "S1".into(),
            name: "horn".into(),
            state: ohl_structures::ElectricalState::Electrified,
            triangles: vec![tri; 5],
        }];
        let without = scene(&g, 0.0, &[], 0.0, &[], &[], &NONE, &[]).0.counts().2;
        let with = scene(&g, 0.0, &[], 0.0, &[], &v, &NONE, &[]).0.counts().2;
        assert_eq!(with - without, 5);
    }

    /// Equipment is a box: twelve triangles, its corners in the extent; one
    /// without a size its edges alone.
    #[test]
    fn the_equipment_is_a_box() {
        let piece = |size| Geometry {
            equipment: vec![ohl_structure_edit::EquipmentDrawn {
                name: "S1".into(),
                at: [2.0, 0.0, 8.0],
                size,
                held_at: Some([1.0, 0.0, 8.0]),
            }],
            ..Geometry::default()
        };
        let triangles = |g: &Geometry| scene(g, 0.0, &[], 0.0, &[], &[], &NONE, &[]).0.counts().2;
        let none = triangles(&Geometry::default());
        let g = piece(Some([1.0, 2.0, 0.5]));
        assert_eq!(triangles(&g) - none, 12);
        let corners: Vec<_> = g.all().collect();
        assert_eq!(corners, [[1.5, -1.0, 7.75], [2.5, 1.0, 8.25]]);
        assert_eq!(triangles(&piece(None)), none);
    }

    /// A member's hover says how it is drawn: its profile as placed, a
    /// square of a section of values, or a stick (and why).
    #[test]
    fn a_members_hover_says_how_it_is_drawn() {
        let lib = ohl_structure_link::section_library(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../libraries/sections/example-sections.ohlsec"),
        )
        .unwrap();
        let text = crate::joint_ui_tests::ANGLES;
        let d = ohl_structure_link::joint_details(text, &lib, &Default::default()).unwrap();
        let solids = ohl_structure_link::member_solids(&d);
        let t = <ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(
            std::path::Path::new("a.ohls"),
            text,
        )
        .unwrap();
        let g = ohl_structure_edit::geometry(&t, &Default::default());
        let w = member_words(&g, &solids, "D1");
        assert!(
            w.contains("Unequal angle 83") && w.contains("as the joint details place it"),
            "{w}"
        );
        let w = member_words(&g, &[], "D1");
        assert!(w.contains("work line (a stick)"), "{w}");
        let mut values = solids.clone();
        values.iter_mut().for_each(|s| s.shaped = false);
        assert!(member_words(&g, &values, "D1").contains("square of its area"));
    }
}
