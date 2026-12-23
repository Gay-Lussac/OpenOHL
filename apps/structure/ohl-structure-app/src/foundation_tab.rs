// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! OHL-Foundations' panel (`ohl_foundation_ui`) in this window: what it is
//! handed of the structure open, and its scene for the 3D view. The panel's
//! work and state are its own; here is nothing of foundations.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use eframe::egui;
use ohl_foundation_ui::{Asked, Host, Loads, OfLine, Size, Structure};
use ohl_render::Scene;
use ohl_structures::{PoleRef, StructureType};

use crate::app::StructureApp;
use crate::layout::Panel;

/// The key its settings are kept under.
pub const SETTINGS_KEY: &str = "foundation-panel";

/// The diameter of the structure's pole where it leaves the ground, m.
fn pole_diameter(t: &StructureType) -> Option<f64> {
    match t.pole.as_ref()? {
        PoleRef::Inline(p) => p.diameter_at(t.foot_level()),
        PoleRef::File(_) => None,
    }
}

impl StructureApp {
    /// What the panel is handed, in `with` (none: no structure open).
    fn with_foundation_host<R>(
        &mut self,
        with: impl FnOnce(&mut ohl_foundation_ui::FoundationPanel, &Host) -> R,
    ) -> Option<R> {
        let f = self.file.as_ref()?;
        self.loads.refresh(f);
        let (t, revision) = (f.structure_arc(), f.revision());
        let legs = self.placed_legs();
        let extension = self.results_extension();
        let g = self.geometry_of(&t, revision, extension.clone(), legs);
        // (Out of `self`, so that the panel can ask for the rest of it.)
        let mut panel = std::mem::take(&mut self.foundation);
        let out = with(&mut panel, &self.foundation_host(&t, &g, extension));
        self.foundation = panel;
        Some(out)
    }

    fn foundation_host<'a>(
        &'a self,
        t: &StructureType,
        g: &ohl_structure_edit::Geometry,
        extension: Option<String>,
    ) -> Host<'a> {
        let path = self.file.as_ref().and_then(|f| f.path());
        let dir = path.and_then(Path::parent);
        let loads = &self.loads;
        let made = loads.made.as_ref();
        let all = loads.table().cases().len();
        let options = self.results.joint_options;
        let mut h = DefaultHasher::new();
        (loads.key(), &extension, self.libs_stamp).hash(&mut h);
        format!("{options:?}").hash(&mut h);
        let cases = made.map_or(all, |m| m.cases.len());
        let others = all.saturating_sub(cases);
        Host {
            title: match &loads.placed {
                Some(p) => format!("{} at {p}", t.id),
                None => t.id.clone(),
            },
            place: format!(
                "{} {}",
                path.map_or_else(|| t.id.clone(), |p| p.display().to_string()),
                loads.placed.as_deref().unwrap_or_default()
            ),
            dir,
            feet: if crate::pole_panel::has_pole(t) {
                vec![[0.0, 0.0, t.foot_level()]]
            } else {
                (g.joints.iter()).filter(|j| j.2).map(|j| j.1).collect()
            },
            pole: pole_diameter(t),
            key: h.finish(),
            size: Size {
                members: g.members.len(),
                cases,
                twice: options != ohl_structure_link::JointOptions::default(),
                again: made.is_some(),
            },
            loads: match made {
                Some(m) => format!("{cases} load cases by {}", m.made_by.code),
                None => format!("{cases} load cases of its load table"),
            },
            moved: (loads.info.as_ref())
                .and_then(|i| i.feet.as_ref())
                .map(|f| f.words())
                .unwrap_or_default(),
            loads_warning: match made {
                Some(_) if others > 0 || !loads.overrides.is_empty() => format!(
                    "Only the made load cases load the foundation: {others} other load cases of \
                     the load table and values typed by hand do not"
                ),
                _ => String::new(),
            },
            of_line: (loads.info.as_ref())
                .and_then(|i| i.foundation.as_ref())
                .map(|f| OfLine {
                    foundation: f.foundation_type.clone(),
                    ground: f.ground.clone(),
                    confirmed: f.confirmed,
                    at: f.at,
                    crs: f.crs.clone(),
                }),
            choice: None,
            not_ready: if !t.detail().is_design() {
                Some(
                    "The structure needs level 3: a cross-section on every member, supports".into(),
                )
            } else if let Some(why) = loads.made_problem.as_ref().filter(|_| made.is_some()) {
                Some(format!("Make the load cases again: {why}"))
            } else if made.is_some() && loads.info.is_none() {
                Some("The made load cases need the line's values at this place".into())
            } else {
                (cases == 0).then(|| "The structure has no load case".into())
            },
            take: Box::new(move || self.structure_taken(extension.clone())),
            guide: &|(page, anchor)| crate::help::open_section(page, anchor),
            open: &|file| crate::help::open(file),
        }
    }

    /// The structure as it is now, to be solved on a thread.
    fn structure_taken(&self, extension: Option<String>) -> Structure {
        let loads = &self.loads;
        let line = loads.info.clone().map(Box::new);
        let file = self.file.as_ref();
        Structure {
            text: file.map(|f| f.text()).unwrap_or_default(),
            dir: file
                .and_then(|f| f.path())
                .and_then(Path::parent)
                .map(Path::to_path_buf),
            sections: loads.sections.clone(),
            loads: match (&loads.made, line) {
                (Some(cases), Some(mut line)) => {
                    // (On the extension shown, as Results solves it.)
                    line.extension.clone_from(&extension);
                    Loads::Made {
                        cases: Box::new(cases.clone()),
                        line,
                    }
                }
                (_, line) => Loads::Table {
                    table: loads.table().clone(),
                    recipes: loads.run_recipes().to_vec(),
                    line,
                },
            },
            extension,
            options: self.results.joint_options,
        }
    }

    /// The Foundation section, a tab of the 3D view's pane.
    pub(crate) fn foundation_section_ui(&mut self, ui: &mut egui::Ui) {
        self.with_foundation_host(|panel, host| panel.section(ui, host));
    }

    /// The Foundation panel.
    pub(crate) fn foundation_ui(&mut self, ui: &mut egui::Ui) {
        let asked = self.with_foundation_host(|panel, host| panel.ui(ui, host));
        if asked == Some(Some(Asked::Section)) {
            self.focus_request = Some(Panel::FoundationSection);
        }
        if asked == Some(Some(Asked::LoadCases)) {
            // (A structure on its own has no line a code could take its
            // loads from: its own load cases.)
            if self.loads.info.is_some() {
                self.open_made_window();
            } else {
                self.focus_request = Some(Panel::LoadRecipes);
            }
        }
    }

    /// The foundation in the 3D view, as [`ohl_foundation_ui::FoundationPanel::scene`].
    pub(crate) fn foundation_overlay(
        &mut self,
        ctx: &egui::Context,
        drawn: Option<u64>,
    ) -> Option<(u64, Option<Scene>)> {
        self.with_foundation_host(|panel, host| panel.scene(host, ctx, drawn))?
    }

    /// What the 3D view draws of the foundation, as a number (tests).
    #[cfg(test)]
    pub fn foundation_drawn(&mut self) -> Option<u64> {
        self.foundation_overlay(&egui::Context::default(), None)
            .map(|o| o.0)
    }

    /// The feet drawn before a run (tests).
    #[cfg(test)]
    pub fn foundation_feet(&mut self) -> Vec<[f64; 3]> {
        self.with_foundation_host(|_, host| host.feet.clone())
            .unwrap_or_default()
    }
}
