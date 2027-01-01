// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure window: the form, its command, the window drawn with its
//! preview and compass.

use super::*;
use crate::object_list;

impl StructureForm {
    /// The id the library holds its type under as it will stand: the version
    /// of its route's library set ([`Model::library_set`]).
    pub(super) fn type_read<'a>(&'a self, model: &'a Model) -> Option<&'a str> {
        let set = model.library_set(&self.id, &self.routes);
        Some(model.type_in_set(set, self.structure_type.as_deref()?))
    }

    /// The versions of its type that do not have the extension chosen, in
    /// words, where it is on routes of several versions (else none): the line
    /// is resolved with each, so one without it refuses the structure.
    pub(super) fn versions_without_extension(&self, model: &Model) -> Vec<String> {
        let (Some(t), Some(e)) = (&self.structure_type, &self.extension) else {
            return Vec::new();
        };
        let libs = &model.line.route_libraries;
        let of_line = model.routes_of();
        let routes = match self.routes.is_empty() {
            true => of_line.structures.get(&self.id),
            false => Some(&self.routes),
        };
        // (Each version once, by the first set that holds it.)
        let mut versions = std::collections::BTreeMap::new();
        for r in routes.into_iter().flatten() {
            let set = libs.of_route(r);
            versions.entry(model.type_in_set(set, t)).or_insert(set);
        }
        if versions.len() < 2 {
            return Vec::new();
        }
        (versions.into_iter())
            .filter(|(id, _)| {
                (model.type_index.get(id)).is_some_and(|t| t.extensions.iter().all(|x| x.0 != *e))
            })
            .map(|(id, set)| format!("{id} ({})", libs.words(set)))
            .collect()
    }

    /// A new structure at `at`: the type and orientation of the nearest
    /// structure, the id after the last one's.
    pub fn new_at(model: &Model, at: [f64; 3]) -> Self {
        let line = &model.line;
        let nearest = line.structures.iter().min_by(|a, b| {
            let d = |s: &&Structure| (s.position[0] - at[0]).hypot(s.position[1] - at[1]);
            d(a).total_cmp(&d(b))
        });
        let like = line.structures.last().map_or("T0", |s| s.id.as_str());
        let id = next_id(line.structures.iter().map(|s| s.id.as_str()), like);
        let structure_type = nearest
            .and_then(|s| s.structure_type.clone())
            .or_else(|| model.types.as_ref()?.0.ids().next().map(str::to_owned));
        // On an alignment point near where it was asked for (5 m), not
        // taken yet: there, tied to it.
        let on_alignment = alignment_points(line)
            .into_iter()
            .filter(|p| p.3.is_none())
            .map(|p| ((p.2[0] - at[0]).hypot(p.2[1] - at[1]), p))
            .filter(|(d, _)| *d < 5.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| (p.0, p.1));
        let along = line_orientation(line, at, on_alignment.as_ref());
        let mut f = Self {
            new: true,
            id,
            structure_type,
            extension: None,
            height_adjust: 0.0,
            orientation_deg: along
                .or_else(|| nearest.map(|s| s.orientation_deg))
                .unwrap_or(0.0),
            position: at,
            on_ground: model.ground_at(at[0], at[1]).is_some(),
            description: String::new(),
            points: Vec::new(),
            on_alignment: None,
            along_line: along.is_some(),
            routes: Vec::new(),
            weather_groups: Vec::new(),
            local: Default::default(),
            soil_resistivity_ohm_m: None,
            earthing_resistance_ohm: None,
            foot_movements: Default::default(),
            foundation: Default::default(),
            support_joints: None,
            new_route: String::new(),
            make_route: None,
            message: None,
            more: None,
            post_support: None,
        };
        if let Some(on) = on_alignment {
            f.place_on(model, on);
        }
        f
    }

    /// Puts it on alignment point `on` (route, index): its position (the
    /// base on the ground there when there is ground), and the line's
    /// orientation there when it follows the line.
    pub fn place_on(&mut self, model: &Model, on: (String, usize)) {
        if let Some(p) = alignment_points(&model.line)
            .into_iter()
            .find(|p| p.0 == on.0 && p.1 == on.1)
        {
            self.position = p.2;
            if let Some(z) = model.ground_at(p.2[0], p.2[1]) {
                self.position[2] = z;
                self.on_ground = true;
            }
        }
        self.on_alignment = Some(on);
        self.follow_line(model);
    }

    /// Put it on the line again: on its alignment point (the one it is
    /// tied to, else the nearest free one within 5 m), turned along the
    /// line there. Whether there was one.
    pub fn put_on_line(&mut self, model: &Model) -> bool {
        let on = self.on_alignment.clone().or_else(|| {
            alignment_points(&model.line)
                .into_iter()
                .filter(|p| p.3.is_none() || p.3.as_deref() == Some(self.id.as_str()))
                .map(|p| {
                    (
                        (p.2[0] - self.position[0]).hypot(p.2[1] - self.position[1]),
                        p,
                    )
                })
                .filter(|(d, _)| *d < 5.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, p)| (p.0, p.1))
        });
        let Some(on) = on else {
            return false;
        };
        self.along_line = true;
        self.on_ground = model
            .ground_at(self.position[0], self.position[1])
            .is_some();
        self.place_on(model, on);
        true
    }

    /// Its orientation from the line, when it follows it.
    pub fn follow_line(&mut self, model: &Model) {
        if self.along_line
            && let Some(o) =
                line_orientation(&model.line, self.position, self.on_alignment.as_ref())
        {
            self.orientation_deg = o;
        }
    }

    /// Structure `id` as stored.
    pub fn of(model: &Model, id: &str) -> Option<Self> {
        let s = model.line.structure(id)?;
        let local = |p| to_local(s.position, s.orientation_deg, p);
        Some(Self {
            new: false,
            id: id.to_owned(),
            structure_type: s.structure_type.clone(),
            extension: s.extension.clone(),
            height_adjust: s.height_adjust,
            orientation_deg: s.orientation_deg,
            position: s.position,
            on_ground: false,
            description: s.description.clone(),
            points: model
                .stored_line()
                .and_then(|l| l.structure(id))
                .map(|st| {
                    st.points
                        .iter()
                        .map(|p| PointRow {
                            description: p.description.clone(),
                            label: p.label.clone(),
                            at: local(p.position),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            // The alignment point it stands on (tied), if any; it stays as
            // placed until put on the line again.
            on_alignment: alignment_points(&model.line)
                .into_iter()
                .find(|p| p.3.as_deref() == Some(id))
                .map(|p| (p.0, p.1)),
            along_line: false,
            routes: s.routes.clone(),
            weather_groups: s.weather_groups.clone(),
            local: s.local,
            soil_resistivity_ohm_m: s.soil_resistivity_ohm_m,
            earthing_resistance_ohm: s.earthing_resistance_ohm,
            foot_movements: s.foot_movements.clone().unwrap_or_default(),
            foundation: s.foundation.as_deref().cloned().unwrap_or_default(),
            support_joints: None,
            new_route: String::new(),
            make_route: None,
            message: None,
            more: None,
            post_support: None,
        })
    }

    /// The command of the window: the structure, and (new on an alignment
    /// point) one on each other point of the alignment ticked, in one
    /// command ([`crate::placement`]).
    pub fn command_with_more(&self, model: &Model) -> Result<(String, Command), String> {
        let stored = model.stored_line();
        let (what, command) = self.command(stored)?;
        let more = match (&self.more, &self.on_alignment) {
            (Some(m), Some(on)) if self.new && m.alignment == on.0 && m.own == on.1 => m,
            _ => return Ok((what, command)),
        };
        if more.ticked().next().is_none() {
            return Ok((what, command));
        }
        let mut taken: Vec<String> = stored
            .map(|l| l.structures.iter().map(|s| s.id.clone()).collect())
            .unwrap_or_default();
        taken.push(self.id.trim().to_owned());
        let others = more.commands(model, self, &mut taken)?;
        let ids: Vec<&str> = others.iter().map(|(id, _)| id.as_str()).collect();
        let what = format!(
            "{what}, and {} more on alignment {}: {}",
            others.len(),
            more.alignment,
            ids.join(", ")
        );
        let mut commands = vec![command];
        commands.extend(others.into_iter().map(|(_, c)| c));
        Ok((what, Command::Batch { commands }))
    }

    pub(crate) fn command(&self, stored: Option<&Line>) -> Result<(String, Command), String> {
        let (what, command) = self.structure_command(stored)?;
        // A route made with it: first, in the same command.
        let Some(name) = &self.make_route else {
            return Ok((what, command));
        };
        let stored = stored.ok_or("read-only: open a project to edit")?;
        let (_, route) = new_route(stored, name, name)?;
        Ok((
            format!("{what} on new route {name}"),
            Command::Batch {
                commands: vec![route, command],
            },
        ))
    }

    pub(super) fn structure_command(
        &self,
        stored: Option<&Line>,
    ) -> Result<(String, Command), String> {
        let id = self.id.trim().to_owned();
        if id.is_empty() {
            return Err("the structure needs an id".into());
        }
        let feet = self.feet_value()?;
        let foundation =
            Some(Box::new(self.foundation.clone())).filter(|foundation| !foundation.is_empty());
        let s = if self.new {
            if stored.is_some_and(|l| l.structure(&id).is_some()) {
                return Err(format!("structure {id} exists already"));
            }
            Structure {
                orientation_deg: self.orientation_deg,
                structure_type: self.structure_type.clone(),
                extension: self.extension.clone(),
                height_adjust: self.height_adjust,
                description: self.description.trim().to_owned(),
                points: self.global_points(),
                routes: self.routes.clone(),
                weather_groups: self.weather_groups.clone(),
                local: self.local,
                soil_resistivity_ohm_m: self.soil_resistivity_ohm_m,
                earthing_resistance_ohm: self.earthing_resistance_ohm,
                foot_movements: feet,
                foundation,
                ..Structure::new(id.clone(), self.position)
            }
            .with_post_support(self.post_support.filter(|_| self.structure_type.is_none()))?
        } else {
            let old = stored
                .and_then(|l| l.structure(&id))
                .ok_or_else(|| format!("no structure {id}"))?;
            let mut s = old.moved_to(self.position);
            if s.orientation_deg != self.orientation_deg {
                // Its own points and wire points turn with it about its base.
                let (position, from) = (s.position, s.orientation_deg);
                let rot = |p: [f64; 3]| {
                    to_global(position, self.orientation_deg, to_local(position, from, p))
                };
                for p in s
                    .points
                    .iter_mut()
                    .map(|p| &mut p.position)
                    .chain(s.wires.iter_mut().map(|w| &mut w.position))
                {
                    *p = rot(*p);
                }
                s.orientation_deg = self.orientation_deg;
            }
            if s.structure_type != self.structure_type {
                // The type's stick drawing comes with the new type; the
                // legs chosen were the old type's.
                s.members.clear();
                s.omit.clear();
                s.omit_sets.clear();
                s.legs.clear();
            }
            s.structure_type = self.structure_type.clone();
            s.extension = self.extension.clone();
            s.height_adjust = self.height_adjust;
            s.description = self.description.trim().to_owned();
            s.routes = self.routes.clone();
            s.weather_groups.clone_from(&self.weather_groups);
            s.local = self.local;
            s.soil_resistivity_ohm_m = self.soil_resistivity_ohm_m;
            s.earthing_resistance_ohm = self.earthing_resistance_ohm;
            s.foot_movements = feet;
            s.foundation = foundation;
            // Its own points as in the window (in its axes, turned and
            // moved with it); a linked one keeps its joint, its offset
            // following a move (decided 2026-10-21).
            let mut points = self.global_points();
            for p in &mut points {
                if let Some(q) = s.points.iter().find(|q| q.label == p.label) {
                    p.joint.clone_from(&q.joint);
                    p.offset = q.offset;
                    p.unlinked = q.unlinked;
                }
            }
            for p in &s.points {
                if !points.iter().any(|q| q.label == p.label)
                    && s.strings.iter().any(|x| x.top == p.label)
                {
                    points.push(p.clone());
                }
            }
            s.points = points;
            ohl_line::links::follow_moves(old, &mut s);
            s
        };
        let labels: std::collections::BTreeSet<&str> =
            self.points.iter().map(|p| p.label.trim()).collect();
        if labels.len() != self.points.len() || labels.contains("") {
            return Err("every point needs a label of its own".into());
        }
        let what = if self.new {
            format!("added structure {id}")
        } else {
            format!("changed structure {id}")
        };
        let put = Command::Put {
            kind: Kind::Structure,
            id: id.clone(),
            value: serde_json::to_value(&s).map_err(|e| e.to_string())?,
            ord: None,
        };
        // On an alignment point: tied to it (one command).
        let Some((route, index)) = &self.on_alignment else {
            return Ok((what, put));
        };
        let stored = stored.ok_or("read-only: open a project to edit")?;
        let mut p = stored_alignment(stored, route)
            .and_then(|a| a.get(*index).cloned())
            .ok_or_else(|| format!("alignment {route} has no point {}", index + 1))?;
        if let Some(other) = p.structure.as_ref().filter(|o| **o != id) {
            return Err(format!("alignment point {} is under {other} already", p.id));
        }
        p.structure = Some(id.clone());
        p.position = [s.position[0], s.position[1], p.position[2]];
        Ok((
            format!("{what} on alignment point {}", p.id),
            Command::Batch {
                commands: vec![
                    put,
                    Command::Put {
                        kind: Kind::AlignmentPoint,
                        id: p.id.clone(),
                        value: serde_json::to_value(&p).map_err(|e| e.to_string())?,
                        ord: None,
                    },
                ],
            },
        ))
    }

    /// Its foot movements as kept with the structure: none when nothing
    /// is measured (no foot, or every one zero); refused when not valid
    /// ([`ohl_line::feet::FootMovements::problem`]).
    pub(super) fn feet_value(&self) -> Result<Option<ohl_line::feet::FootMovements>, String> {
        let mut f = self.foot_movements.clone();
        for x in &mut f.feet {
            x.joint = x.joint.trim().to_owned();
        }
        f.source = f.source.trim().to_owned();
        f.date = f.date.trim().to_owned();
        if f.is_empty() {
            return Ok(None);
        }
        if let Some(p) = f.problem() {
            return Err(format!("foot movements: {p}"));
        }
        Ok(Some(f))
    }

    /// Its own points in project coordinates.
    pub(super) fn global_points(&self) -> Vec<StructurePoint> {
        self.points
            .iter()
            .map(|p| StructurePoint {
                description: p.description.clone(),
                label: p.label.trim().to_owned(),
                position: to_global(self.position, self.orientation_deg, p.at),
                ..Default::default()
            })
            .collect()
    }
}

/// The structure window; whether New pylon from a template was asked for.
pub(super) fn structure_ui(
    ui: &mut egui::Ui,
    f: &mut StructureForm,
    model: &Model,
    extra: &mut FormExtra<'_>,
) -> bool {
    let types = model.type_index.clone();
    let mut new_pylon = false;
    // The structure picker (opened from the type's button): its choice
    // goes in the form.
    if let Some(picker) = extra.picker.as_mut() {
        let id = egui::Id::new("structure-picker-editor");
        match picker.show(ui.ctx(), id, model, extra.rs, extra.picker_preview) {
            Some(crate::structure_picker::Outcome::Choose {
                structure_type,
                extension,
            }) => {
                f.structure_type = structure_type;
                f.extension = extension;
                *extra.picker = None;
            }
            Some(crate::structure_picker::Outcome::Cancel) => *extra.picker = None,
            None => {}
        }
    }
    if types.is_empty() && f.new {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "No structure type in the library yet: without a type the structure has no \
             strings, so no wire can hang on it (only strings added by hand). Make a structure \
             type first.",
        );
        new_pylon = ui
            .button("New structure from a template…")
            .on_hover_text("Edit › Tools › New structure from a template…: this window stays open")
            .clicked();
        ui.separator();
    }
    let help = |ui: &mut egui::Ui, text: &str| {
        ui.label(egui::RichText::new(text).small().weak());
    };
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(330.0);
            egui::Grid::new("structure-form").num_columns(2).show(ui, |ui| {
                ui.label("id");
                ui.add_enabled(f.new, egui::TextEdit::singleline(&mut f.id).desired_width(140.0));
                ui.end_row();
                crate::tool_ui::label(ui, "type", "A structure type of the library (its points and strings come from it), \
                     or none: its points given here, its strings added with Add string",
                );
                if crate::structure_picker::button(
                    ui,
                    model,
                    f.structure_type.as_deref(),
                    None,
                    "(none: points given here)",
                    200.0,
                )
                .clicked()
                {
                    *extra.picker = Some(crate::structure_picker::Picker::new(
                        format!("Structure type — {}", f.id),
                        f.structure_type.as_deref(),
                        f.extension.as_deref(),
                        true,
                        true,
                    )
                    .in_set(model.library_set(&f.id, &f.routes)));
                }
                ui.end_row();
                let read = f.type_read(model);
                if let (Some(read), Some(t)) = (read, f.structure_type.as_deref())
                    && read != t
                {
                    ui.label("");
                    help(ui, &format!("taken as {read}: the version of its route's library set"));
                    ui.end_row();
                }
                let extensions: Vec<String> = read
                    .and_then(|id| types.get(id))
                    .map(|t| t.extensions.iter().map(|e| e.0.clone()).collect())
                    .unwrap_or_default();
                if !extensions.is_empty() {
                    ui.label("extension");
                    egui::ComboBox::from_id_salt("structure-extension")
                        .selected_text(f.extension.as_deref().unwrap_or("(base)"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut f.extension, None, "(base)");
                            for e in &extensions {
                                ui.selectable_value(&mut f.extension, Some(e.clone()), e);
                            }
                        });
                    ui.end_row();
                }
                let without = f.versions_without_extension(model).join(" and ");
                if !without.is_empty() {
                    let e = f.extension.as_deref().unwrap_or_default();
                    let whole = format!(
                        "The structure is on routes that hold different versions of its type, and \
                         {without} has no extension {e}: Apply is refused while they do. Pin the \
                         routes meeting there to one release (Versions, Routes), or choose an \
                         extension each version has"
                    );
                    ui.label("");
                    let red = ui.visuals().error_fg_color;
                    let short = format!("no {e} in {without}");
                    crate::check_help::opening(ui, "extension-without", &short, &[whole], red);
                    ui.end_row();
                }
                if f.structure_type.is_some() {
                    ui.label("height adjustment");
                    value(ui, &mut f.height_adjust, 0.01, " m")
                        .on_hover_text("Height of the type's feet above the ground, e.g. for foundations");
                    ui.end_row();
                }
                ui.label("description");
                ui.add(
                    egui::TextEdit::multiline(&mut f.description)
                        .desired_rows(2)
                        .desired_width(200.0)
                        .hint_text("what it is (free text)"),
                );
                ui.end_row();
                ui.label("soil resistivity");
                ui.horizontal(|ui| {
                    const TIP: &str = "The soil resistivity measured at this structure. The \
                                       line parameters take on each span the geometric mean \
                                       of its two structures' (one measured: that one; none: \
                                       the line's). Unticked: not measured";
                    let mut on = f.soil_resistivity_ohm_m.is_some();
                    if ui.checkbox(&mut on, "measured").on_hover_text(TIP).changed() {
                        f.soil_resistivity_ohm_m = on.then_some(100.0);
                    }
                    if let Some(r) = &mut f.soil_resistivity_ohm_m {
                        crate::style::field(
                            ui,
                            egui::DragValue::new(r)
                                .range(0.1..=1e6)
                                .speed(1.0)
                                .max_decimals(3)
                                .suffix(" Ω·m"),
                        )
                        .on_hover_text(TIP);
                    }
                });
                ui.end_row();
                ui.label("earthing resistance");
                ui.horizontal(|ui| {
                    const TIP: &str = "The resistance of its earthing (footing) to remote \
                                       earth: the current it leads from the earth wires into \
                                       the ground (Magnetic field, earth wires through the \
                                       structures). Unticked: the line's (Line parameters), \
                                       else 10 Ω assumed";
                    let mut on = f.earthing_resistance_ohm.is_some();
                    if ui.checkbox(&mut on, "measured").on_hover_text(TIP).changed() {
                        f.earthing_resistance_ohm = on.then_some(10.0);
                    }
                    if let Some(r) = &mut f.earthing_resistance_ohm {
                        crate::style::field(
                            ui,
                            egui::DragValue::new(r)
                                .range(0.01..=1e5)
                                .speed(0.1)
                                .max_decimals(3)
                                .suffix(" Ω"),
                        )
                        .on_hover_text(TIP);
                    }
                });
                ui.end_row();
                // Its routes: from the alignment it stands on, or its own.
                crate::tool_ui::label(ui, "routes", "The routes it is on. Standing on an alignment (a point, or within 5 m of \
                     it): that alignment's routes, by itself. Away from every alignment (a \
                     crossing line): tick its route(s) here",
                );
                ui.vertical(|ui| {
                    let line = model.stored_line().unwrap_or(&model.line);
                    let mut line_with = line.clone();
                    if let Some(r) = &f.make_route {
                        line_with.routes.push(ohl_line::Route::new(r, r));
                    }
                    crate::alignment_tools::route_ticks(
                        ui,
                        "structure-routes",
                        model,
                        &line_with,
                        &mut f.routes,
                        &mut f.new_route,
                        &mut f.make_route,
                    );
                    let found = if f.on_alignment.is_some() || !f.routes.is_empty() {
                        Vec::new()
                    } else {
                        let mut probe = line.clone();
                        let mut s = ohl_line::Structure::new("(new)".to_owned(), f.position);
                        s.routes.clear();
                        probe.structures.push(s);
                        probe.routes_of("(new)")
                    };
                    if !f.routes.is_empty() {
                        ui.label(egui::RichText::new("its own (ticked)").small().weak());
                    } else if f.on_alignment.is_some() {
                        ui.label(
                            egui::RichText::new("those of the alignment point it stands on")
                                .small()
                                .weak(),
                        );
                    } else if found.is_empty() {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            egui::RichText::new(
                                "on no alignment: tick its route(s) (or put it on an alignment point)",
                            )
                            .small(),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(format!("{} (from the alignment)", found.join(", ")))
                                .small()
                                .weak(),
                        );
                    }
                });
                ui.end_row();
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.strong("Where it stands");
                if !f.new
                    && ui
                        .button("Put it on the line again")
                        .on_hover_text(
                            "On its alignment point (or the nearest free one within 5 m), turned \
                             along the line there (the bisector at an angle). Placed, a structure \
                             stays as it is when the alignment changes",
                        )
                        .clicked()
                    && !f.put_on_line(model)
                {
                    f.message = Some("no alignment point within 5 m of it".into());
                }
            });
            if let Some(m) = &f.message {
                ui.colored_label(ui.visuals().warn_fg_color, egui::RichText::new(m).small());
            }
            // (Made once per version of the line: a country has thousands.)
            let points = object_list::kept_for(
                ui.ctx(),
                egui::Id::new("alignment-points-listed"),
                model,
                &(),
                || alignment_points(&model.line),
            );
            let mut on = f.on_alignment.is_some();
            ui.horizontal(|ui| {
                ui.radio_value(&mut on, false, "at coordinates");
                ui.add_enabled_ui(!points.is_empty(), |ui| {
                    ui.radio_value(&mut on, true, "on an alignment point")
                        .on_disabled_hover_text("The line has no alignment points yet");
                });
            });
            if on && f.on_alignment.is_none() {
                if let Some(p) = points.iter().find(|p| p.3.is_none()) {
                    f.place_on(model, (p.0.clone(), p.1));
                }
            } else if !on {
                f.on_alignment = None;
            }
            match f.on_alignment.clone() {
                Some((route, k)) => {
                    // The point's name first (as written in the views),
                    // then its alignment and place there.
                    let text = |p: &ListedPoint| {
                        format!(
                            "{} — {} #{} — E {:.1}, N {:.1}",
                            p.4,
                            p.0,
                            p.1 + 1,
                            p.2[0],
                            p.2[1]
                        )
                    };
                    let shown = points
                        .iter()
                        .find(|p| p.0 == route && p.1 == k)
                        .map_or(String::new(), text);
                    // Every point, the others' (under a structure) greyed.
                    let id = egui::Id::new("structure-alignment-points");
                    let key = |p: &ListedPoint| format!("{}#{}", p.0, p.1);
                    let rows = object_list::kept_for(ui.ctx(), id, model, &f.id, || {
                        let mut taken = std::collections::HashSet::new();
                        let entries = points
                            .iter()
                            .map(|p| {
                                let under = p.3.as_ref().filter(|s| **s != f.id);
                                let label = match under {
                                    Some(s) => {
                                        taken.insert(key(p));
                                        format!("{} (under {s})", text(p))
                                    }
                                    None => text(p),
                                };
                                let route = model.line.alignment_by_id(&p.0);
                                let route = route.map(|a| vec![a.route.clone()]);
                                object_list::Entry::new(key(p), label, route.as_ref())
                            })
                            .collect();
                        model
                            .divided(entries, object_list::Division::Routes)
                            .without(taken)
                    });
                    let now = format!("{route}#{k}");
                    let how = object_list::Choose {
                        current: Some(&now),
                        ..Default::default()
                    };
                    let (picked, _) = object_list::combo(
                        ui,
                        "structure-alignment-point",
                        &rows,
                        shown,
                        Some(300.0),
                        how,
                    );
                    let chosen = picked
                        .and_then(|c| points.iter().find(|p| key(p) == c))
                        .map(|p| (p.0.clone(), p.1));
                    if let Some(c) = chosen {
                        // The base kept at the point's height when so chosen.
                        let ground = f.on_ground;
                        f.place_on(model, c.clone());
                        if !ground && let Some(p) = points.iter().find(|p| p.0 == c.0 && p.1 == c.1) {
                            f.on_ground = false;
                            f.position = p.2;
                        }
                    }
                    help(ui, "It stands on the point, tied to it: the alignment follows it when it moves.");
                    if ui
                        .checkbox(&mut f.on_ground, "base on the ground")
                        .on_hover_text("Unticked: the base at the alignment point's own height")
                        .changed()
                        && !f.on_ground
                        && let Some(on) = &f.on_alignment
                        && let Some(p) = points.iter().find(|p| p.0 == on.0 && p.1 == on.1)
                    {
                        f.position = p.2;
                    }
                    // New: the alignment's other points too, one command.
                    if f.new
                        && let Some(on) = f.on_alignment.clone()
                    {
                        let more = f
                            .more
                            .get_or_insert_with(|| crate::placement::MorePoints::new(model, &on.0, on.1));
                        more.follow(model, &on);
                        let n = more.ticked().count();
                        egui::CollapsingHeader::new(format!(
                            "Also on other points of this alignment ({n} ticked)"
                        ))
                        .id_salt("structure-more-points")
                        .show(ui, |ui| more.ui(ui, model));
                    }
                }
                None => {
                    let before = f.position;
                    egui::Grid::new("structure-position").num_columns(2).show(ui, |ui| {
                        for (k, name) in ["E", "N", "z"].into_iter().enumerate() {
                            ui.label(name);
                            ui.add_enabled_ui(k < 2 || !f.on_ground, |ui| {
                                value(ui, &mut f.position[k], 0.1, " m");
                            });
                            ui.end_row();
                        }
                    });
                    ui.checkbox(&mut f.on_ground, "base on the ground");
                    if f.position != before {
                        f.follow_line(model);
                    }
                }
            }
            if f.on_ground
                && let Some(z) = model.ground_at(f.position[0], f.position[1])
            {
                f.position[2] = z;
            }
            ui.separator();
            crate::tool_ui::heading(
                ui,
                "Orientation",
                "Its right (the cross-arms), counter-clockwise from east; ahead is a quarter \
                 turn to the left of it.",
            );
            ui.horizontal(|ui| {
                if ui
                    .checkbox(&mut f.along_line, "along the line")
                    .on_hover_text(
                        "Ahead along the alignment; its cross-arms (right to left) on the \
                         bisector of the line angle there",
                    )
                    .changed()
                {
                    f.follow_line(model);
                }
                ui.add_enabled_ui(!f.along_line, |ui| {
                    value(ui, &mut f.orientation_deg, 0.1, "°").on_hover_text(
                        "Direction of its right (local x: the cross-arms), counter-clockwise from east",
                    );
                });
            });
        });
        // The preview, in its own axes, with the compass.
        extra.preview.shows(&format!("{} {}", f.id, f.new));
        let (key, labels) = structure_preview_key(f, model);
        let size = egui::vec2(360.0, 360.0);
        extra.preview.ui(
            ui,
            extra.rs,
            size,
            key,
            || structure_scene(f, model),
            &labels,
        );
    });
    if f.structure_type.is_none() && f.new {
        post_support_ui(ui, f);
    }
    if f.structure_type.is_none() {
        ui.separator();
        crate::tool_ui::heading(
            ui,
            "Points where strings hang",
            "In its axes: across (to the right looking ahead), along (ahead), up from its base. \
             Strings are added on them with the Add string tool (or Edit on a string).",
        );
        let used: Vec<String> = model
            .line
            .structure(&f.id)
            .map(|s| s.strings.iter().map(|x| x.top.clone()).collect())
            .unwrap_or_default();
        let mut remove = None;
        egui::Grid::new("structure-points")
            .num_columns(2)
            .show(ui, |ui| {
                for (k, p) in f.points.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut p.label).desired_width(90.0));
                    ui.horizontal(|ui| {
                        for (i, name) in ["across", "along", "up"].iter().enumerate() {
                            ui.label(*name);
                            value(ui, &mut p.at[i], 0.05, " m");
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut p.description)
                                .desired_width(140.0)
                                .hint_text("description"),
                        );
                        if used.contains(&p.label) {
                            ui.label(egui::RichText::new("strings hang from it").small().weak());
                        } else if ui
                            .small_button("×")
                            .on_hover_text("Take the point away")
                            .clicked()
                        {
                            remove = Some(k);
                        }
                    });
                    ui.end_row();
                }
            });
        if let Some(k) = remove {
            f.points.remove(k);
        }
        if ui.small_button("+ point").clicked() {
            let taken: Vec<&str> = f.points.iter().map(|p| p.label.as_str()).collect();
            let label = next_id(
                taken.iter().copied(),
                f.points.last().map_or("A0", |p| p.label.as_str()),
            );
            let at = f
                .points
                .last()
                .map_or([0.0, 0.0, 20.0], |p| [-p.at[0], p.at[1], p.at[2]]);
            f.points.push(PointRow {
                description: Default::default(),
                label,
                at,
            });
        }
    }
    ui.separator();
    feet_ui(ui, f, model);
    // (Not of a new one: where it stands is to be known first.)
    if !f.new {
        crate::stands_on::form_ui(ui, f, model);
    }
    new_pylon
}

/// The support joints of structure type `type_id` standing on
/// `extension` (its model's joints held by a support or spring), `base`
/// for a pole; with `all` (every foot alike) first.
fn support_joints(model: &Model, type_id: Option<&str>, extension: Option<&str>) -> Vec<String> {
    let mut out = vec![ohl_line::feet::ALL_FEET.to_owned()];
    let Some((types, _)) = model.types.as_ref() else {
        return out;
    };
    let Some(t) = type_id.and_then(|id| types.get(id)) else {
        return out;
    };
    let sections = model.section_library().unwrap_or_default();
    let path = types.path(&t.id);
    let dir = path
        .and_then(std::path::Path::parent)
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let fe = if let Some(file) = &t.model {
        ohl_structures::file_beside(&dir, file)
            .and_then(|path| ohl_structures_fe::Model::load_with(&path, &sections))
            .ok()
    } else if t.members_designed() {
        path.and_then(|p| ohl_structures_fe::Model::load_extended(p, &sections, extension).ok())
    } else {
        None
    };
    match fe {
        Some(m) => out.extend(
            m.nodes
                .iter()
                .filter(|n| n.is_support())
                .map(|n| n.id.clone()),
        ),
        None if ohl_structures_fe::pole::structure_pole(
            t,
            &dir,
            &sections,
            Err("only looked for"),
        )
        .is_some() =>
        {
            out.push(ohl_line::feet::POLE_BASE.to_owned());
        }
        None => {}
    }
    out
}

/// The structure window's foot movements (decided 2026-11-16): the measured
/// movements of its feet from the design, with their source and date —
/// kept with the structure by the window's Apply (one undoable step).
fn feet_ui(ui: &mut egui::Ui, f: &mut StructureForm, model: &Model) {
    let n = f
        .foot_movements
        .feet
        .iter()
        .filter(|x| !x.is_zero())
        .count();
    egui::CollapsingHeader::new(if n == 0 {
        "Foot movements (measured): none".to_owned()
    } else {
        format!("Foot movements (measured): {}", f.foot_movements.summary())
    })
    .id_salt("structure-feet")
    .show(ui, |ui| {
        ui.label(
            egui::RichText::new(
                "The structure is modelled from its design plans; what its feet did since \
                 (a foundation settled, a leg pushed out, a pole's base tilted) is measured \
                 here. Its points move with them (the views, every rigid solve, the reference \
                 state), and a structure on more feet than it needs is strained by a foot \
                 moved apart from the others: the structure checks take the larger of with \
                 and without them. Structure axes: across to the right, ahead, up; tilt: the \
                 axis leaning to the right and ahead.",
            )
            .small()
            .weak(),
        );
        let read_for = (f.type_read(model).map(str::to_owned), f.extension.clone());
        if f.support_joints
            .as_ref()
            .is_none_or(|b| (&b.0, &b.1) != (&read_for.0, &read_for.1))
        {
            let joints = support_joints(model, read_for.0.as_deref(), read_for.1.as_deref());
            f.support_joints = Some(Box::new((read_for.0, read_for.1, joints)));
        }
        let joints = f
            .support_joints
            .as_ref()
            .map(|b| b.2.clone())
            .unwrap_or_default();
        egui::Grid::new("structure-feet-about")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("source");
                ui.add(
                    egui::TextEdit::singleline(&mut f.foot_movements.source)
                        .desired_width(220.0)
                        .hint_text("who measured, how"),
                );
                ui.end_row();
                ui.label("date");
                ui.add(
                    egui::TextEdit::singleline(&mut f.foot_movements.date)
                        .desired_width(120.0)
                        .hint_text("2026-05-12"),
                );
                ui.end_row();
            });
        let mut remove = None;
        egui::Grid::new("structure-feet")
            .num_columns(7)
            .striped(true)
            .show(ui, |ui| {
                for h in [
                    "foot",
                    "across",
                    "ahead",
                    "up",
                    "tilt right",
                    "tilt ahead",
                    "",
                ] {
                    ui.label(egui::RichText::new(h).small().strong());
                }
                ui.end_row();
                for (k, foot) in f.foot_movements.feet.iter_mut().enumerate() {
                    egui::ComboBox::from_id_salt(("structure-foot", k))
                        .selected_text(if foot.joint.is_empty() {
                            "(choose)"
                        } else {
                            foot.joint.as_str()
                        })
                        .width(90.0)
                        .show_ui(ui, |ui| {
                            for j in &joints {
                                let words = if j == ohl_line::feet::ALL_FEET {
                                    "all (every foot alike)".to_owned()
                                } else {
                                    j.clone()
                                };
                                ui.selectable_value(&mut foot.joint, j.clone(), words);
                            }
                        });
                    for c in 0..3 {
                        let mut mm = foot.translation[c] * 1e3;
                        if crate::style::field(
                            ui,
                            egui::DragValue::new(&mut mm)
                                .speed(1.0)
                                .max_decimals(1)
                                .suffix(" mm"),
                        )
                        .changed()
                        {
                            foot.translation[c] = mm / 1e3;
                        }
                    }
                    for c in 0..2 {
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut foot.tilt_deg[c])
                                .speed(0.01)
                                .range(-10.0..=10.0)
                                .max_decimals(3)
                                .suffix("°"),
                        );
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text("Take this foot away")
                        .clicked()
                    {
                        remove = Some(k);
                    }
                    ui.end_row();
                }
            });
        if let Some(k) = remove {
            f.foot_movements.feet.remove(k);
        }
        if ui
            .small_button("+ foot")
            .on_hover_text("A measured foot: choose its support joint (or all)")
            .clicked()
        {
            let taken: Vec<&str> = f
                .foot_movements
                .feet
                .iter()
                .map(|x| x.joint.as_str())
                .collect();
            let next = joints
                .iter()
                .skip(1)
                .find(|j| !taken.contains(&j.as_str()))
                .or_else(|| joints.first())
                .cloned()
                .unwrap_or_default();
            f.foot_movements.feet.push(ohl_line::feet::FootMovement {
                joint: next,
                ..Default::default()
            });
        }
        if joints.len() == 1 {
            ui.label(
                egui::RichText::new(
                    "No structure model to name its feet: only \"all\" (the structure moved as \
                     one body) can be taken.",
                )
                .small()
                .weak(),
            );
        }
        if let Err(e) = f.feet_value() {
            ui.colored_label(ui.visuals().warn_fg_color, egui::RichText::new(e).small());
        }
    });
}

/// What the structure window's preview shows, as a key (built again when
/// it changes), and its labels.
pub(super) fn structure_preview_key(
    f: &StructureForm,
    model: &Model,
) -> (u64, Vec<crate::preview3d::Label>) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{f:?}").hash(&mut h);
    model.line.display.ahead_deg.to_bits().hash(&mut h);
    if let Some(s) = model.line.structure(&f.id) {
        format!("{:?}{:?}", s.strings, s.wires).hash(&mut h);
    }
    let g = structure_geometry(f, model);
    let mut labels = compass_labels(f, model, &g);
    let orange = egui::Color32::from_rgb(255, 160, 80);
    let blue = egui::Color32::from_rgb(110, 200, 255);
    for (l, p) in &g.points {
        labels.push(([p[0], p[1], p[2] + 0.8], l.clone(), orange));
    }
    for (l, p, set) in &g.wires {
        let text = set.map_or(l.clone(), |s| format!("{l} (set {s})"));
        labels.push(([p[0], p[1], p[2] - 0.8], text, blue));
    }
    (h.finish(), labels)
}

/// The structure in its own axes (base at 0): its type's, or its own
/// points with the strings it has.
pub(super) fn structure_geometry(
    f: &StructureForm,
    model: &Model,
) -> crate::type_workspace::Geometry {
    let none = ohl_structures::InsulatorLibrary::default();
    if let Some((types, insulators)) = &model.types
        && let Some(t) = f.type_read(model).and_then(|id| types.get(id))
    {
        let mut g = crate::type_workspace::geometry(t, insulators);
        // The base at 0.
        let foot = t.foot_level();
        let down = |p: &mut [f64; 3]| p[2] -= foot;
        g.joints.iter_mut().for_each(|j| down(&mut j.1));
        g.members.iter_mut().for_each(|m| {
            down(&mut m.1);
            down(&mut m.2)
        });
        g.points.iter_mut().for_each(|p| down(&mut p.1));
        g.wires.iter_mut().for_each(|w| down(&mut w.1));
        g.strings.iter_mut().for_each(|s| {
            down(&mut s.1);
            down(&mut s.2)
        });
        g.sticks.iter_mut().flatten().for_each(down);
        return g;
    }
    let _ = &none;
    let mut g = crate::type_workspace::Geometry {
        points: f.points.iter().map(|p| (p.label.clone(), p.at)).collect(),
        ..Default::default()
    };
    if let Some(s) = model.line.structure(&f.id) {
        let local = |p| to_local(s.position, s.orientation_deg, p);
        g.wires = s
            .wires
            .iter()
            .map(|w| (w.label.clone(), local(w.position), w.set))
            .collect();
        let at = |l: &str| {
            g.points
                .iter()
                .find(|p| p.0 == l)
                .map(|p| p.1)
                .or_else(|| g.wires.iter().find(|w| w.0 == l).map(|w| w.1))
        };
        g.strings = s
            .strings
            .iter()
            .filter_map(|x| Some((x.label.clone(), at(&x.top)?, at(&x.wire)?)))
            .collect();
    }
    // A mast to the highest point and arms to the points.
    let top = g.points.iter().map(|p| p.1[2]).fold(5.0, f64::max);
    g.sticks.push(vec![[0.0; 3], [0.0, 0.0, top]]);
    for (_, p) in &g.points {
        g.sticks.push(vec![[0.0, 0.0, p[2]], *p]);
    }
    g
}

/// The compass's radius: beyond the structure's reach in plan.
pub(super) fn compass_radius(g: &crate::type_workspace::Geometry) -> f64 {
    let reach = g
        .points
        .iter()
        .map(|p| p.1)
        .chain(g.wires.iter().map(|w| w.1))
        .chain(g.joints.iter().map(|j| j.1))
        .chain(g.sticks.iter().flatten().copied())
        .map(|p| p[0].hypot(p[1]))
        .fold(3.0, f64::max);
    (reach * 1.25).max(0.35 * height(g))
}

/// The structure's height (its highest point).
pub(super) fn height(g: &crate::type_workspace::Geometry) -> f64 {
    g.points
        .iter()
        .map(|p| p.1)
        .chain(g.wires.iter().map(|w| w.1))
        .chain(g.sticks.iter().flatten().copied())
        .map(|p| p[2])
        .fold(0.0, f64::max)
}

/// Where a plan angle of the project's convention points, in the
/// structure's axes (clockwise seen from above, ahead at the project's
/// angle ahead).
pub(crate) fn compass_direction(angle: f64, ahead: f64) -> [f64; 2] {
    let phi = (angle - ahead).to_radians();
    [phi.sin(), phi.cos()]
}

pub(super) fn compass_labels(
    f: &StructureForm,
    model: &Model,
    g: &crate::type_workspace::Geometry,
) -> Vec<crate::preview3d::Label> {
    compass_texts(
        compass_radius(g),
        model.line.display.ahead_deg,
        Some(f.orientation_deg),
        0.0,
    )
}

/// The compass's texts (radius `r`, at height `z`): the four angles as
/// the project counts them (`ahead`), with ahead, right, back, left; and
/// north when the structure's orientation is known.
pub(crate) fn compass_texts(
    r: f64,
    ahead: f64,
    orientation: Option<f64>,
    z: f64,
) -> Vec<crate::preview3d::Label> {
    let r = r * 1.12;
    let mut out = Vec::new();
    let grey = egui::Color32::from_rgb(200, 200, 200);
    for a in [0.0, 90.0, 180.0, 270.0] {
        let d = compass_direction(a, ahead);
        let word = match ((a - ahead).rem_euclid(360.0)).round() as i64 {
            0 => " ahead",
            90 => " right",
            180 => " back",
            270 => " left",
            _ => "",
        };
        out.push(([d[0] * r, d[1] * r, z], format!("{a:.0}°{word}"), grey));
    }
    if let Some(o) = orientation {
        let o = o.to_radians();
        out.push((
            [o.sin() * r * 0.8, o.cos() * r * 0.8, z],
            "N".into(),
            egui::Color32::from_rgb(120, 170, 255),
        ));
    }
    out
}

/// The compass on the ground (radius `r`, at height `z`): a ring with
/// ticks every 15° as the project counts them, ahead (green) and right
/// (red) from the centre, north (blue) when the orientation is known.
pub(crate) fn draw_compass(
    s: &mut ohl_render::Scene,
    r: f64,
    ahead: f64,
    orientation: Option<f64>,
    z: f64,
) {
    let ring: Vec<[f64; 3]> = (0..=72)
        .map(|k| {
            let t = f64::from(k) * std::f64::consts::TAU / 72.0;
            [r * t.cos(), r * t.sin(), z]
        })
        .collect();
    s.polyline(&ring, [110, 115, 125, 255], 1.5);
    for k in 0..24 {
        let d = compass_direction(f64::from(k) * 15.0, ahead);
        let inner = if k % 6 == 0 {
            0.82
        } else if k % 2 == 0 {
            0.9
        } else {
            0.95
        };
        s.polyline(
            &[
                [d[0] * r * inner, d[1] * r * inner, z],
                [d[0] * r, d[1] * r, z],
            ],
            [150, 155, 165, 255],
            1.5,
        );
    }
    s.polyline(
        &[[0.0, 0.0, z], [0.0, r * 0.75, z]],
        [90, 200, 90, 255],
        3.0,
    );
    s.polyline(
        &[[0.0, 0.0, z], [r * 0.75, 0.0, z]],
        [230, 80, 70, 255],
        3.0,
    );
    if let Some(o) = orientation {
        let o = o.to_radians();
        s.polyline(
            &[[0.0, 0.0, z], [o.sin() * r * 0.6, o.cos() * r * 0.6, z]],
            [120, 170, 255, 255],
            2.0,
        );
    }
}

/// The structure window's preview: the ground's compass, the structure's
/// sticks, points, strings and wire points.
pub(super) fn structure_scene(f: &StructureForm, model: &Model) -> ohl_render::Scene {
    let g = structure_geometry(f, model);
    let mut s = ohl_render::Scene::new([0.0; 3]);
    let r = compass_radius(&g);
    let ahead = model.line.display.ahead_deg;
    draw_compass(&mut s, r, ahead, Some(f.orientation_deg), 0.0);
    for l in &g.sticks {
        s.polyline(l, [215, 215, 220, 255], 2.0);
    }
    for (_, a, b, _) in &g.members {
        s.polyline(&[*a, *b], [215, 215, 220, 255], 1.5);
    }
    for (_, a, b) in &g.strings {
        s.polyline(&[*a, *b], [120, 180, 255, 255], 2.5);
    }
    for (_, p) in &g.points {
        s.point(*p, [255, 150, 60, 255], 9.0);
    }
    for (_, p, _) in &g.wires {
        s.point(*p, [90, 200, 255, 255], 9.0);
    }
    s
}

/// A new structure's post support ([`crate::editors::PostSupport`]).
trait WithPostSupport: Sized {
    /// With a post insulator standing on a pedestal: a point on top of the
    /// pedestal, an upright post on it, its wire point at its top.
    fn with_post_support(self, p: Option<crate::editors::PostSupport>) -> Result<Self, String>;
}

impl WithPostSupport for Structure {
    fn with_post_support(mut self, p: Option<crate::editors::PostSupport>) -> Result<Self, String> {
        let Some(p) = p else {
            return Ok(self);
        };
        if !(p.pedestal.is_finite() && p.pedestal >= 0.0) {
            return Err("the pedestal's height must be 0 m or more".into());
        }
        if !(p.length.is_finite() && p.length >= 0.01) {
            return Err("the post's length must be above 0 m".into());
        }
        let free = |s: &Structure, stem: &str| {
            std::iter::once(stem.to_owned())
                .chain((2..).map(|n| format!("{stem}.{n}")))
                .find(|l| s.point(l).is_none() && s.wire(l).is_none() && s.string(l).is_none())
                .expect("a free label")
        };
        let base = free(&self, "PED");
        let at = |z: f64| to_global(self.position, self.orientation_deg, [0.0, 0.0, z]);
        self.points.push(StructurePoint {
            description: "top of the pedestal".into(),
            label: base.clone(),
            position: at(p.pedestal),
            joint: None,
            offset: [0.0; 3],
            unlinked: false,
        });
        let wire = free(&self, &format!("W{}", p.set));
        self.wires.push(ohl_line::WirePoint {
            description: "top of the post".into(),
            label: wire.clone(),
            position: at(p.pedestal + p.length),
            set: Some(p.set),
            weight: 0.0,
        });
        let post = free(&self, &format!("P{}", p.set));
        self.strings.push(ohl_line::InsulatorString {
            description: "post insulator on its pedestal".into(),
            label: post,
            top: base,
            wire,
            length: p.length,
            angle_deg: 180.0,
            post: true,
            ..Default::default()
        });
        Ok(self)
    }
}

/// A new structure without a type as a **post support** (2026-11-14): a
/// post insulator standing on a pedestal, made with it in one step.
fn post_support_ui(ui: &mut egui::Ui, f: &mut StructureForm) {
    ui.separator();
    let mut on = f.post_support.is_some();
    if ui
        .checkbox(&mut on, "a post insulator on a pedestal (post support)")
        .on_hover_text(
            "Made with it in one step: a point on top of the pedestal, an upright post \
             insulator standing on it, its wire point at its top with the set given — a \
             section or a jumper can end there. Change the post afterwards with Edit on it.",
        )
        .changed()
    {
        f.post_support = on.then(Default::default);
    }
    let Some(p) = &mut f.post_support else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label("pedestal");
        value(ui, &mut p.pedestal, 0.1, " m").on_hover_text("Its height above the base");
        p.pedestal = p.pedestal.max(0.0);
        ui.label("post");
        value(ui, &mut p.length, 0.05, " m").on_hover_text("The post insulator's length");
        p.length = p.length.max(0.01);
        ui.label("set");
        crate::style::field(ui, egui::DragValue::new(&mut p.set).range(1..=9999));
    });
    ui.colored_label(
        ui.visuals().error_fg_color,
        "NOT ON THE SAFE SIDE for its foundation: the pedestal itself carries no load of its \
         own here (its weight, the wind on it) — only the post's and the wires', so the \
         foundation loads are too low. A structure type for the pedestal gives them.",
    );
}
