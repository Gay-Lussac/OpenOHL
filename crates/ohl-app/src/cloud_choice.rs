// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Which of the project's point clouds is read, where it has several: the
//! one this user chose on this computer (Project › Terrain › Survey data ›
//! Point cloud, or the status bar), kept with what they show of the project
//! ([`crate::model::ViewPrefs`]), never in the project. None is taken for
//! them (2026-12-31): the project opens without points, and every result
//! that would read them says so in red, with the clouds there are.

use eframe::egui;

use crate::app::Ready;
use crate::cloud_watch::PointsWritten;
use crate::model::Model;

/// That no points are read, for a drawing and the status line.
const SHORT: &str = "no LiDAR points are read: several point clouds, none chosen";

/// Where one is chosen.
const WHERE: &str = "Project › Terrain › Survey data › Point cloud";

impl Model {
    /// The project's point clouds where none is read, because there are
    /// several and this user chose none (else empty).
    pub fn clouds_unchosen(&self) -> &[String] {
        let seen = self.points_seen.as_ref().filter(|_| self.cloud.is_none());
        let clouds = seen.map_or(&[][..], |s| &s.clouds);
        if clouds.len() > 1 { clouds } else { &[] }
    }

    /// Whether there are LiDAR points to read, or would be were one of the
    /// project's clouds chosen.
    pub fn has_cloud(&self) -> bool {
        self.cloud.is_some() || !self.clouds_unchosen().is_empty()
    }
}

/// What is left out where none of `clouds` is chosen, why it can be unsafe
/// and what makes it safe; for a list of what was not checked (none: there
/// are none to choose from).
pub fn words(clouds: &[String]) -> Option<String> {
    (!clouds.is_empty()).then(|| {
        format!(
            "no LiDAR points are read: the project has several point clouds ({}) and none is \
             chosen on this computer. Where a tree, a building or a ground that only the points \
             show is too near a wire, it is not found. Safe: choose the one to read in {WHERE}",
            ohl_pointcloud::of_spec::quoted(clouds)
        )
    })
}

/// [`words`] for a drawing, short.
pub fn short_words(clouds: &[String]) -> Option<String> {
    (!clouds.is_empty()).then(|| SHORT.to_owned())
}

/// [`words`] as a note with a result.
pub fn note(model: &Model) -> Option<String> {
    let words = words(model.clouds_unchosen())?;
    Some(format!("{}: {words}", ohl_clearance::not_checked::MARK))
}

/// Whether `note` is a [`note`].
pub fn is_note(note: &str) -> bool {
    let words = note.strip_prefix(ohl_clearance::not_checked::MARK);
    words.is_some_and(|w| w.starts_with(": no LiDAR points are read: "))
}

/// Why nothing that needs the points runs where the model has no cloud:
/// none is chosen, or there is none.
pub fn no_cloud(model: &Model) -> String {
    words(model.clouds_unchosen()).unwrap_or_else(|| crate::check_ui::NO_CLOUD.to_owned())
}

/// The menu *Point cloud* of Survey data, where the project has several.
pub fn menu(ui: &mut egui::Ui, r: &mut Ready) {
    if clouds(&r.model).len() > 1 {
        ui.menu_button("Point cloud", |ui| rows(ui, r));
    }
}

/// The status bar's part: that none is chosen, and the choice.
pub fn status(ui: &mut egui::Ui, r: &mut Ready) {
    let Some(why) = words(r.model.clouds_unchosen()) else {
        return;
    };
    ui.separator();
    let text = egui::RichText::new("no point cloud chosen")
        .small()
        .color(ui.visuals().error_fg_color);
    ui.menu_button(text, |ui| rows(ui, r))
        .response
        .on_hover_text(why);
}

/// Every cloud of the project, the one read marked.
fn rows(ui: &mut egui::Ui, r: &mut Ready) {
    let now = r.model.cloud.as_deref().map(ohl_lidar::cloud_spec);
    // (One of another file is none of these.)
    let now = now.filter(|(file, _)| *file == r.model.sources.file);
    let now = now.and_then(|(_, name)| name).map(str::to_owned);
    let busy = r.model.points_written.is_some();
    for name in clouds(&r.model).to_vec() {
        let one = egui::RadioButton::new(now.as_deref() == Some(&name), name.as_str());
        let hint = "Read this point cloud: drawn, edited, and taken by the checks run here. \
                    For you, on this computer";
        if ui.add_enabled(!busy, one).on_hover_text(hint).clicked() {
            choose(ui.ctx(), r, name);
            ui.close();
        }
    }
}

/// The point clouds of the project, as last looked at.
fn clouds(model: &Model) -> &[String] {
    model.points_seen.as_ref().map_or(&[], |s| &s.clouds)
}

/// The cloud `name` of the project is the one read from now on.
pub fn choose(ctx: &egui::Context, r: &mut Ready, name: String) {
    // (Before the reading, which takes the sources as they are.)
    let status = format!("reading the point cloud \"{name}\"…");
    r.model.sources.pointcloud = None;
    r.model.sources.cloud = Some(name);
    crate::cloud_reload::start(ctx, r);
    r.model.points_written = Some(PointsWritten::Choosing);
    r.status = Some((status, false));
}
