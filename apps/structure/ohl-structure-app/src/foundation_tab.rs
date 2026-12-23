// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the structure stands on, seen here ([`ohl_foundation_ui::Seen`]):
//! its foundation in the 3D view, which one it is and which ground, and the
//! way to OHL-Foundations, where it is made and calculated (decided
//! 2026-12-23).

use std::path::Path;

use eframe::egui;
use ohl_foundation_ui::{OfLine, SEEN_GUIDE, SeenAt};
use ohl_render::Scene;
use ohl_structures::{PoleRef, StructureType};
use ohl_ui::programs::{FOUNDATIONS, Handed};
use ohl_ui::tool_window;

use crate::app::StructureApp;

/// The button that leads there.
pub const OPEN_IN_FOUNDATIONS: &str = "Open in OHL-Foundations\u{2026}";

/// Its hover text.
pub const OPEN_TIP: &str = "The foundation and the ground are made, calculated and checked there, \
     with this structure's loads as they are saved here; what is chosen there is seen here again \
     by itself";

const INTRO: &str = "What this structure stands on. It is drawn in the 3D view, and made, \
     calculated and checked in OHL-Foundations.";

const MORE: &str = "Of a structure of a line this is what the line says; it is changed in \
     OHL-Foundations or in the structure's window in OHL-Design. Of a structure on its own it is \
     what was chosen for it in OHL-Foundations. View \u{203a} Display options \u{203a} Foundation \
     draws it or not. The results in this program are those on feet that do not move, or moved as \
     far as measured: NOT ON THE SAFE SIDE where the ground gives. What a foundation that gives \
     does to members and feet is calculated in OHL-Foundations (The feet give). \
     OHL-Foundations reads the files: changes not saved here are not seen there. \
     In active development.";

/// The diameter of the structure's pole where it leaves the ground, m.
fn pole_diameter(t: &StructureType) -> Option<f64> {
    match t.pole.as_ref()? {
        PoleRef::Inline(p) => p.diameter_at(t.foot_level()),
        PoleRef::File(_) => None,
    }
}

impl StructureApp {
    /// What it stands on, looked at again.
    fn look_at_foundation(&mut self, ctx: &egui::Context) {
        let path = self.file.as_ref().and_then(|f| f.path());
        let placed = self.loads.placed.clone();
        let of_line = (self.loads.info.as_ref())
            .and_then(|i| i.foundation.as_ref())
            .map(|f| OfLine {
                foundation: f.foundation_type.clone(),
                ground: f.ground.clone(),
                confirmed: f.confirmed,
                at: f.at,
                crs: f.crs.clone(),
                surface: f.surface,
            });
        let at = SeenAt {
            dir: path.and_then(Path::parent).map(Path::to_path_buf),
            choice: path.map(|p| ohl_structure_loads::foundation_choice_path(p, placed.as_deref())),
            placed,
            of_line,
        };
        self.foundation.look(at, ctx);
    }

    /// The Foundation panel.
    pub(crate) fn foundation_ui(&mut self, ui: &mut egui::Ui) {
        self.look_at_foundation(ui.ctx());
        tool_window::intro(ui, INTRO, MORE, "foundation", || {
            crate::help::open_section(SEEN_GUIDE.0, SEEN_GUIDE.1)
        });
        self.foundation.ui(ui);
        ui.add_space(6.0);
        let why = self.why_not_foundations();
        let open = ui
            .add_enabled(why.is_none(), egui::Button::new(OPEN_IN_FOUNDATIONS))
            .on_hover_text(OPEN_TIP)
            .on_disabled_hover_text(why.unwrap_or_default());
        if open.clicked() {
            self.open_in_foundations();
        }
        if why.is_none() && self.dirty() {
            ui.weak("Changes not saved here are not seen there: save first");
        }
    }

    /// Why it cannot be opened in OHL-Foundations (none: it can).
    pub(crate) fn why_not_foundations(&self) -> Option<&'static str> {
        let path = self.file.as_ref().and_then(|f| f.path());
        path.is_none()
            .then_some("Save the structure to a file first")
    }

    /// Opens the structure in OHL-Foundations, at its place in the line.
    pub(crate) fn open_in_foundations(&mut self) {
        let Some(file) = self.file.as_ref().and_then(|f| f.path()) else {
            return;
        };
        let handed = Handed {
            file,
            insulators: self.insulators_dir.as_deref(),
            ahead: self.ahead,
            sections: self.sections_path.as_deref(),
            placed: (self.loads.placed.as_deref()).zip(self.line_values.as_deref()),
        };
        self.message = Some(match self.started.open(&FOUNDATIONS, &handed) {
            Ok(m) => (m, false),
            Err(e) => (e, true),
        });
    }

    /// The foundation in the 3D view, as [`ohl_foundation_ui::Seen::scene`]
    /// (none: not shown, or none there), under the feet of `g`.
    pub(crate) fn foundation_layer(
        &mut self,
        ctx: &egui::Context,
        t: &StructureType,
        g: &ohl_structure_edit::Geometry,
        drawn: Option<u64>,
    ) -> Option<(u64, Option<Scene>)> {
        if !self.foundation_shown {
            return None;
        }
        self.look_at_foundation(ctx);
        let feet: Vec<[f64; 3]> = if crate::pole_panel::has_pole(t) {
            vec![[0.0, 0.0, t.foot_level()]]
        } else {
            (g.joints.iter()).filter(|j| j.2).map(|j| j.1).collect()
        };
        self.foundation.scene(&feet, pole_diameter(t), drawn)
    }
}
