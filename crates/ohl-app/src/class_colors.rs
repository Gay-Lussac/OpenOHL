// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Terrain › Survey data › Class colours: the display colour of the LiDAR
//! points by class number, from a class scheme file (`.ohlc`: names,
//! roles, colours). Every class of the point cloud is listed with its
//! points; a colour is picked per class (none: from its roles). The scheme
//! is this user's choice (remembered on this computer): for this project
//! or for every project; it can be saved to a file to share.

use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui;
use ohl_core::text::format_rgb;
use ohl_lidar::ClassScheme;
use ohl_lidar::classes::ClassDef;

use crate::model::Model;

/// The page and section its **Class colours: user guide ↗** opens.
pub const HELP: (&str, &str) = ("user-guide/lidar-points", "class-colours");

/// What the window asks of the application.
pub enum ClassAction {
    /// The colours changed: the points are drawn again.
    Recolor,
    /// Use this scheme file for this project (`None`: the point cloud's
    /// own), opened again.
    UseForProject(Option<PathBuf>),
    /// Use this scheme file for every project (`None`: none), and for this
    /// one.
    UseForAll(Option<PathBuf>),
    /// The survey codes changed: the survey points are sorted again (the
    /// ground built again) and drawn again.
    SurveyCodes,
}

/// The window's state.
#[derive(Default)]
pub struct ClassWindow {
    /// The last thing done.
    pub status: Option<(String, bool)>,
    /// Changes not saved to the scheme file.
    pub dirty: bool,
}

impl ClassWindow {
    /// The window; `None` when nothing to do.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        open: &mut bool,
        model: &mut Model,
        default_scheme: Option<&PathBuf>,
        plugin_schemes: &[(String, String, PathBuf)],
    ) -> Option<ClassAction> {
        let mut action = None;
        let file = model.sources.class_scheme.clone();
        crate::menu::window("Class colours")
            .open(open)
            .default_width(720.0)
            .show(ctx, |ui| {
                // The shared spacing (decided 2026-10-27).
                ui.spacing_mut().item_spacing = crate::check_help::ITEM_SPACING;
                crate::help::guide_button(ui, "Class colours", HELP);
                ui.label(format!(
                    "Scheme: {} — {}",
                    model.scheme.name,
                    file.as_ref()
                        .map_or("the point cloud's own".into(), |p| p.display().to_string())
                ));
                ui.label(
                    egui::RichText::new(format!(
                        "For every project: {}. Your choice, remembered on this computer (not in \
                         the project).",
                        default_scheme.map_or("the point cloud's own scheme".into(), |p| p
                            .display()
                            .to_string())
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    if ui
                        .button("Open a scheme…")
                        .on_hover_text("A class scheme file (.ohlc): names, roles, colours")
                        .clicked()
                        && let Some(p) = rfd::FileDialog::new()
                            .add_filter("Class scheme", &[ohl_lidar::classes::CLASS_FILE_EXTENSION])
                            .pick_file()
                    {
                        match ClassScheme::load(&p) {
                            Ok(_) => action = Some(ClassAction::UseForProject(Some(p))),
                            Err(e) => self.status = Some((e, true)),
                        }
                    }
                    if !plugin_schemes.is_empty() {
                        ui.menu_button("From a plugin", |ui| {
                            for (plugin, name, p) in plugin_schemes {
                                if ui
                                    .button(format!("{plugin}: {name}"))
                                    .on_hover_text(p.display().to_string())
                                    .clicked()
                                {
                                    match ClassScheme::load(p) {
                                        Ok(_) => {
                                            action =
                                                Some(ClassAction::UseForProject(Some(p.clone())))
                                        }
                                        Err(e) => self.status = Some((e, true)),
                                    }
                                    ui.close();
                                }
                            }
                        });
                    }
                    if ui
                        .add_enabled(file.is_some() && self.dirty, egui::Button::new("Save"))
                        .on_disabled_hover_text("Save as… a file first")
                        .clicked()
                        && let Some(p) = &file
                    {
                        self.save(model, p.clone());
                    }
                    if ui.button("Save as…").clicked()
                        && let Some(p) = rfd::FileDialog::new()
                            .add_filter("Class scheme", &[ohl_lidar::classes::CLASS_FILE_EXTENSION])
                            .set_file_name(format!("{}.ohlc", model.scheme.id))
                            .save_file()
                        && self.save(model, p.clone())
                    {
                        action = Some(ClassAction::UseForProject(Some(p)));
                    }
                    if ui
                        .add_enabled(file.is_some(), egui::Button::new("Use for every project"))
                        .clicked()
                    {
                        action = Some(ClassAction::UseForAll(file.clone()));
                    }
                    if ui
                        .add_enabled(file.is_some(), egui::Button::new("Back to the cloud's own"))
                        .on_hover_text("This project: the class scheme stored with its point cloud")
                        .clicked()
                    {
                        action = Some(ClassAction::UseForProject(None));
                    }
                });
                if let Some(why) = model.scheme_not_read() {
                    crate::menu::error_label(ui, why);
                }
                ui.separator();
                crate::cloud_counts::said_instead(ui, model);
                let counts: std::collections::HashMap<u8, u64> =
                    model.class_counts.iter().copied().collect();
                let codes: BTreeSet<u8> = model
                    .class_counts
                    .iter()
                    .map(|c| c.0)
                    .chain(model.scheme.classes.iter().map(|c| c.code))
                    .collect();
                let mut changed = false;
                crate::check_help::list(
                    ui,
                    "class-colours",
                    440.0,
                    egui::ScrollArea::vertical(),
                    |ui| {
                        egui::Grid::new("class-colours")
                            .striped(true)
                            .spacing(crate::check_help::GRID_SPACING)
                            .show(ui, |ui| {
                                for h in ["class", "name", "roles", "points", "colour", ""] {
                                    ui.strong(h);
                                }
                                ui.end_row();
                                for code in codes {
                                    let def = model.scheme.class(code).cloned();
                                    ui.label(code.to_string());
                                    ui.label(
                                        def.as_ref()
                                            .map_or("(not in the scheme)", |d| d.name.as_str()),
                                    );
                                    ui.label(
                                        egui::RichText::new(
                                            def.as_ref()
                                                .map_or(String::new(), |d| d.roles.join(", ")),
                                        )
                                        .small(),
                                    );
                                    ui.label(
                                        counts.get(&code).map_or("—".into(), |n| n.to_string()),
                                    );
                                    let col = crate::scene::class_color(&model.scheme, code)
                                        .unwrap_or([128, 128, 128]);
                                    let own = def.as_ref().and_then(ClassDef::rgb).is_some();
                                    // Applied on OK only: each change redraws the
                                    // whole point cloud.
                                    if let Some(col) =
                                        ohl_ui::color::confirmed_color_button(ui, col)
                                    {
                                        set_color(&mut model.scheme, code, Some(format_rgb(col)));
                                        changed = true;
                                    }
                                    if ui
                                        .add_enabled(own, egui::Button::new("↺").small())
                                        .on_hover_text("The colour of its roles")
                                        .clicked()
                                    {
                                        set_color(&mut model.scheme, code, None);
                                        changed = true;
                                    }
                                    ui.end_row();
                                }
                            });
                    },
                );
                if changed {
                    self.dirty = true;
                    action = Some(ClassAction::Recolor);
                }
                ui.separator();
                if survey_codes_ui(ui, model) {
                    self.dirty = true;
                    action = Some(ClassAction::SurveyCodes);
                }
                if let Some((t, e)) = &self.status {
                    if *e {
                        crate::menu::error_label(ui, t);
                    } else {
                        ui.label(t);
                    }
                }
            });
        action
    }

    /// Writes the scheme (with its colours) to `path`.
    fn save(&mut self, model: &Model, path: PathBuf) -> bool {
        match ohl_structure_edit::write_whole(&path, model.scheme.to_toml().as_bytes()) {
            Ok(()) => {
                self.dirty = false;
                self.status = Some((format!("saved {}", path.display()), false));
                true
            }
            Err(e) => {
                self.status = Some((format!("{}: {e}", path.display()), true));
                false
            }
        }
    }
}

/// The survey codes of the scheme (O28): each code (a pattern) with its
/// class, the object height and the survey points it takes, editable; the
/// survey file's codes no entry maps, each with **Add**. Whether anything
/// changed.
fn survey_codes_ui(ui: &mut egui::Ui, model: &mut Model) -> bool {
    use ohl_lidar::classes::{MAX_SURVEY_HEIGHT, SurveyCode};
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.strong("Survey codes");
        crate::check_help::question(ui, SURVEY_CODES_HELP);
    });
    // The survey file's codes, and the entry each takes (the first).
    let codes: Vec<(String, usize)> = model
        .survey
        .as_ref()
        .map(|s| s.codes.clone())
        .unwrap_or_default();
    let mut taken = vec![0usize; model.scheme.survey_codes.len()];
    let mut unmapped: Vec<(String, usize)> = Vec::new();
    for (c, n) in &codes {
        match model
            .scheme
            .survey_codes
            .iter()
            .position(|e| ohl_core::pattern::matches(e.code.trim(), c))
        {
            Some(k) => taken[k] += n,
            None => unmapped.push((c.clone(), *n)),
        }
    }
    if model.survey.is_none() {
        ui.label(
            egui::RichText::new(
                "No survey file in this model: the codes apply to the survey file opened with \
                 the project (a surface stored in the project keeps no codes).",
            )
            .small()
            .weak(),
        );
    }
    let classes: Vec<(u8, String, bool)> = model
        .scheme
        .classes
        .iter()
        .map(|c| {
            (
                c.code,
                format!("{} {}", c.code, c.name),
                c.roles.iter().any(|r| r == "ground"),
            )
        })
        .collect();
    let mut remove = None;
    egui::Grid::new("survey-codes")
        .striped(true)
        .spacing(crate::check_help::GRID_SPACING)
        .show(ui, |ui| {
            for h in ["code", "class", "height (m)", "points", "terrain", ""] {
                ui.strong(h);
            }
            ui.end_row();
            for (k, e) in model.scheme.survey_codes.iter_mut().enumerate() {
                changed |= ui
                    .add_sized([110.0, 20.0], egui::TextEdit::singleline(&mut e.code))
                    .on_hover_text("The feature code: * any text, ? one character, any case")
                    .changed();
                let shown = classes
                    .iter()
                    .find(|c| c.0 == e.class)
                    .map_or(format!("{} (not in the scheme)", e.class), |c| c.1.clone());
                egui::ComboBox::from_id_salt(("survey-code-class", k))
                    .selected_text(shown)
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        for (c, name, _) in &classes {
                            changed |= ui.selectable_value(&mut e.class, *c, name).changed();
                        }
                    });
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut e.height)
                            .range(0.0..=MAX_SURVEY_HEIGHT)
                            .speed(0.1)
                            .suffix(" m"),
                    )
                    .on_hover_text(
                        "The height of the object standing on the surveyed point (a building \
                         measured at its foot, a vehicle on a road): the target is that much \
                         higher; 0 for a point surveyed on the object itself",
                    )
                    .changed();
                ui.label(taken[k].to_string());
                let ground = classes.iter().any(|c| c.0 == e.class && c.2);
                ui.label(if ground { "stays" } else { "leaves" })
                    .on_hover_text(if ground {
                        "A ground class: the point stays in the terrain surface (and is a target \
                         of the point rules of its class)"
                    } else {
                        "Not a ground class: the point leaves the terrain surface and is a \
                         target of the point rules of its class only"
                    });
                if ui
                    .small_button("Remove")
                    .on_hover_text("Remove this code")
                    .clicked()
                {
                    remove = Some(k);
                }
                ui.end_row();
            }
        });
    if let Some(k) = remove {
        model.scheme.survey_codes.remove(k);
        changed = true;
    }
    let first_class = model
        .scheme
        .classes
        .iter()
        .find(|c| !c.roles.iter().any(|r| r == "ground"))
        .or(model.scheme.classes.first())
        .map(|c| c.code);
    let mut add = |code: String| {
        if let Some(class) = first_class {
            model.scheme.survey_codes.push(SurveyCode {
                code,
                class,
                height: 0.0,
                description: String::new(),
            });
            true
        } else {
            false
        }
    };
    if ui
        .add_enabled(first_class.is_some(), egui::Button::new("Add a code"))
        .on_disabled_hover_text("The scheme has no class")
        .clicked()
    {
        changed |= add("CODE".into());
    }
    if !unmapped.is_empty() {
        let n: usize = unmapped.iter().map(|(_, n)| n).sum();
        ui.label(format!(
            "Codes of the survey file with no class — kept as ground ({n} points):"
        ));
        ui.horizontal_wrapped(|ui| {
            for (c, n) in &unmapped {
                if ui
                    .small_button(format!("+ {c} ({n})"))
                    .on_hover_text("Adds this code to the table")
                    .clicked()
                {
                    changed |= add(c.clone());
                }
            }
        });
    }
    if let Some(s) = &model.survey {
        for n in s.notes() {
            ui.label(egui::RichText::new(n).small());
        }
    }
    changed
}

/// The (?) of the survey codes.
const SURVEY_CODES_HELP: &str = "A survey point's feature code says what it is (decided \
     2026-12-08: the same classes and roles as the LiDAR points, one rule set for both). Each \
     code takes a class of this scheme: a ground class keeps the point in the terrain surface; \
     any other class takes it out of the terrain (no bump where a crossing wire or a roof was \
     surveyed) and makes it a target of the point rules of that class, at the object height \
     above the point. A code with no class stays ground, as before. Saved with the scheme \
     (Save, Save as…).";

/// Sets (or clears) the colour of class `code`, adding it to the scheme if
/// it is not there.
pub fn set_color(scheme: &mut ClassScheme, code: u8, color: Option<String>) {
    match scheme.classes.iter_mut().find(|c| c.code == code) {
        Some(c) => c.color = color,
        None => {
            scheme.classes.push(ClassDef {
                code,
                name: format!("Class {code}"),
                roles: Vec::new(),
                description: String::new(),
                color,
            });
            scheme.classes.sort_by_key(|c| c.code);
        }
    }
}

#[cfg(test)]
mod tests {
    /// Survey codes (O28) in the app: the example opened with the standard
    /// classes keeps every survey point ground and lists its codes; the
    /// example's scheme makes its road points targets 4.5 m up, the
    /// ground unchanged; a road code turned to a class without the ground
    /// role takes the road points out of the ground.
    #[test]
    fn survey_codes_sort_the_example_survey() {
        let mut m = crate::tests::synthetic();
        let survey = m.survey.clone().expect("the example's survey file");
        assert!(survey.split.targets.is_empty());
        assert_eq!(
            survey.split.unmapped,
            [("GND".to_owned(), 2880), ("ROAD".to_owned(), 80)]
        );
        let points = m.ground.as_ref().unwrap().num_points();
        // A colour or a name is no other result; what the classes and codes
        // mean is (2026-12-24: every check stayed current).
        let asked = m.revision();
        super::set_color(&mut m.scheme, 2, Some("#102030".into()));
        m.scheme.classes[0].name = "another name".into();
        assert_eq!(m.revision(), asked);
        let scheme = crate::tests::root().join("examples/synthetic-line/survey-codes.ohlc");
        m.use_class_scheme(Some(scheme)).unwrap();
        let s = m.survey.clone().unwrap();
        assert!(s.split.unmapped.is_empty());
        let roads: Vec<_> = s.split.targets.iter().filter(|t| t.is_object()).collect();
        assert_eq!(roads.len(), 80);
        assert!(roads.iter().all(|t| t.class == 11 && t.height == 4.5));
        assert_eq!(m.ground.as_ref().unwrap().num_points(), points);
        let uses = crate::revision::Uses::ALL;
        let said = asked.changed(&m.revision(), uses).unwrap();
        assert!(said.contains("the classes of the points"), "{said}");
        let asked = m.revision();
        // A target higher over its point: the unsafe side of a report kept.
        m.scheme.survey_codes[0].height += 4.0;
        let said = asked.changed(&m.revision(), uses).unwrap();
        assert_eq!(said, "the classes of the points");
        m.scheme.survey_codes[0].height -= 4.0;
        assert_eq!(asked.changed(&m.revision(), uses), None);
        // ROAD* to the crossed-line class (not ground): out of the ground.
        let road = m
            .scheme
            .survey_codes
            .iter_mut()
            .find(|c| c.code == "ROAD*")
            .unwrap();
        road.class = 64;
        assert!(m.apply_survey_codes().unwrap());
        assert_eq!(m.ground.as_ref().unwrap().num_points(), points - 80);
        assert_eq!(m.survey.as_ref().unwrap().split.left(), 80);
        let ground = crate::revision::Uses::LINE_GROUND;
        let said = asked.changed(&m.revision(), ground).unwrap();
        assert!(said.contains("the ground"), "{said}");
    }
}
