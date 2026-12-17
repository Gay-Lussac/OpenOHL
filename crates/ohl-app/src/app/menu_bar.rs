// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The menus: File, the menu bar, the commands run, the snap and model
//! panels, the plugins' checks.

use super::*;
use crate::menu::Command;

/// The open file's entries of the File menu: Save, every import and
/// export, the bill of materials.
pub(super) fn file_entries(ui: &mut egui::Ui, r: &mut Ready, out: &mut Vec<crate::menu::Command>) {
    use crate::menu::Command;
    if let Some(n) = r.model.remote.as_mut().and_then(|x| x.network.as_mut())
        && ui
            .button("Working set…")
            .on_hover_text("On a network: what you work on, a route added, saved by name")
            .clicked()
    {
        n.window = true;
        ui.close();
    }
    if Command::Save.menu_item(ui) {
        out.push(Command::Save);
        ui.close();
    }
    let busy = r.survey_job.is_some();
    ui.menu_button("Import", |ui| {
        if ui
            .button("Into the line…")
            .on_hover_text(
                "Read a file into the line you work on (built-in formats and those of the \
                 plugins); one command, undoable",
            )
            .clicked()
        {
            r.plugin_request = Some(PluginRequest::Import);
            ui.close();
        }
        if ui
            .add_enabled(
                r.model.session().is_some(),
                egui::Button::new("Another project into this one…"),
            )
            .on_hover_text(
                "Another program's project (a project plugin reads it) brought into this \
                 project: into the line you work on or a new branch, its routes this \
                 project's or new, what appears in both settled one by one",
            )
            .clicked()
        {
            r.import_into.show();
            ui.close();
        }
        if ui
            .add_enabled(!busy, egui::Button::new("LiDAR points (LAS/LAZ)…"))
            .on_hover_text("Add LiDAR tiles to the project's point cloud (or a new one)")
            .clicked()
        {
            r.survey_import = Some(crate::survey_io::ImportDialog::new(&r.model));
            ui.close();
        }
        if ui
            .button("Terrain surface (TIN)…")
            .on_hover_text(
                "Terrain › Terrain surfaces, at its import: a surface file (built-in formats \
                 and those of the plugins) kept in the project",
            )
            .clicked()
        {
            r.surfaces.show(&r.model);
            ui.close();
        }
        ui.separator();
        crate::backgrounds::import_entries(ui, r);
        crate::height_model::import_entry(ui, r);
    });
    if ui
        .add_enabled(
            r.model.session().is_some(),
            egui::Button::new("Join routes from another project…"),
        )
        .on_hover_text(
            "One model for a line and its branches: another project file's routes joined into \
             this project — ids clashing renamed, library entries mapped, twin towers offered \
             to become one shared tower (none ticked); one change, one revision",
        )
        .clicked()
    {
        r.join_routes.show(None);
        ui.close();
    }
    ui.menu_button("Export", |ui| {
        if ui
            .button("The line…")
            .on_hover_text(
                "Write the line and its solved wires in a format (built-in or from a plugin)",
            )
            .clicked()
        {
            r.plugin_request = Some(PluginRequest::Export);
            ui.close();
        }
        if ui
            .add_enabled(
                !busy && r.model.cloud.is_some(),
                egui::Button::new("LiDAR points (LAS/LAZ)…"),
            )
            .on_hover_text("Write the project's point cloud (or part of it) to a LAS/LAZ file")
            .clicked()
        {
            r.survey_export = Some(Default::default());
            ui.close();
        }
        if ui
            .button("Terrain surfaces (TIN)…")
            .on_hover_text("Terrain › Terrain surfaces: export a surface kept in the project")
            .clicked()
        {
            r.surfaces.show(&r.model);
            ui.close();
        }
        if ui
            .add_enabled(
                r.model.library_dir.is_some(),
                egui::Button::new("Libraries…"),
            )
            .on_hover_text(
                "Write the project's libraries (wires, structure types, insulators, weather \
                 cases) as files into a folder: to share them or compare them",
            )
            .clicked()
        {
            ui.close();
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                r.status = Some(match r.model.export_libraries(&dir) {
                    Ok(n) => (
                        format!("{n} library files written to {}", dir.display()),
                        false,
                    ),
                    Err(e) => (format!("export: {e}"), true),
                });
            }
        }
    });
    // The plugins (OHL-Design UI review, 2026-10-26: out of the
    // menu bar).
    ui.separator();
    ui.menu_button("Plugins", |ui| {
        if ui
            .button("Plugin manager…")
            .on_hover_text("The plugins installed and found: turn on or off, install, remove")
            .clicked()
        {
            r.plugin_request = Some(PluginRequest::Manager);
            ui.close();
        }
        if ui
            .button("Python console")
            .on_hover_text(
                "Scripts driving the project through the ohl module: read the line and results, \
                 edit with session commands (undoable)",
            )
            .clicked()
        {
            r.open_page = Some((Tab::Python, None));
            ui.close();
        }
    });
}

/// Plans & sheets (OHL-Design UI review, 2026-10-26: the drawings
/// out of File › Export; 2026-11-08: one item per drawing, each its own
/// window): the profile sheets, the route and situation plans, the phase
/// plan, a plan set, the bill of materials.
pub(super) fn plans_menu(ui: &mut egui::Ui, r: &mut Ready) {
    if ui
        .button("Profile sheets…")
        .on_hover_text(
            "The routes' profile sheets and profile exports: SVG, DXF, PDF, PNG, CSV, XML, at \
             chosen scales and station range",
        )
        .clicked()
    {
        let (rules, markers) = drawing_checks(r);
        r.drawings.set_checks(rules, markers);
        r.drawings.open();
        ui.close();
    }
    ui.separator();
    // The other plans, apart from the sheets (decided 2026-10-24), each
    // its own window (2026-11-08).
    {
        use crate::drawings::PlanKind;
        for (kind, hover) in [
            (
                PlanKind::Route,
                "The whole route north up at a small scale over the project's drawings and \
                 orthophotos",
            ),
            (
                PlanKind::Situation,
                "The route in parts north up at a large scale over the cadastral survey and \
                 orthophotos",
            ),
        ] {
            if ui
                .button(format!("{}…", kind.title()))
                .on_hover_text(hover)
                .clicked()
            {
                let (rules, markers) = drawing_checks(r);
                r.drawings.set_checks(rules, markers);
                r.plans.of(kind).show();
                ui.close();
            }
        }
        ui.separator();
        if ui
            .button(format!("{}…", PlanKind::Phase.title()))
            .on_hover_text("The structures where the phase arrangement changes, each wire labelled")
            .clicked()
        {
            let (rules, markers) = drawing_checks(r);
            r.drawings.set_checks(rules, markers);
            r.plans.phase.show();
            ui.close();
        }
        ui.separator();
        if ui
            .button("Plan set…")
            .on_hover_text(
                "Several drawings in one go (the sheets, the route, situation and phase \
                 plans), as a plugin's plan set lists them",
            )
            .clicked()
        {
            let (rules, markers) = drawing_checks(r);
            r.drawings.set_checks(rules, markers);
            let dirs = r.drawings.template_plugin_dirs().to_vec();
            r.plans.set.show_sets(&dirs);
            ui.close();
        }
    }
    ui.separator();
    if ui
        .button("Reports…")
        .on_hover_text(
            "The line summary, the criteria report and the structure heights as printable \
             pages, KML and shapefiles",
        )
        .clicked()
    {
        r.reports.show(&r.model, r.case);
        ui.close();
    }
    ui.separator();
    ui.menu_button("Bill of materials", |ui| {
        if ui
            .button("Wires…")
            .on_hover_text(
                "The wire lengths of each wire type (and their stringing), priced with a cost file",
            )
            .clicked()
        {
            r.bom.open(&r.model, ui.ctx());
            ui.close();
        }
        if ui
            .button("Parts…")
            .on_hover_text(
                "What the structures are built from, per part, by the parts library: their \
                 types, extensions and insulator assemblies",
            )
            .clicked()
        {
            r.parts.open(&r.model);
            ui.close();
        }
        ui.label(
            egui::RichText::new("Hardware (spacers, dampers): in ohl bom, not here yet")
                .small()
                .weak(),
        );
    });
}

/// The menus after File, by task (OHL-Design UI review,
/// 2026-10-26): Edit (with Snap and Tools), View (pages, cases shown,
/// layers, UI scale), Project (Terrain, Structures, Sections, Criteria;
/// named Line until 2026-12-11),
/// Checks, Plans & sheets, Versions, Help (the plugins in File).
/// Commands go to `out`.
pub(super) fn menus(
    ui: &mut egui::Ui,
    r: &mut Ready,
    dock: &mut DockState<Tab>,
    out: &mut Vec<crate::menu::Command>,
    customize: &mut bool,
    about: &mut bool,
    ui_scale: &mut f32,
) {
    ui.menu_button("Edit", |ui| edit_menu(ui, r, out));
    crate::menu::options_menu(ui, "View", |ui| {
        view_menu(ui, r, dock, out, customize, ui_scale)
    });
    // The project's data by task (OHL-Design UI review, 2026-10-26):
    // terrain, structures, sections, criteria. Named Project since
    // 2026-12-11 (decided: a project may hold several routes, or parts of
    // them, as the exports made give it), Line before.
    ui.menu_button("Project", |ui| line_menu(ui, r, out));
    ui.menu_button("Checks", |ui| checks_menu(ui, r, out));
    ui.menu_button("Plans & sheets", |ui| plans_menu(ui, r));
    crate::menu::options_menu(ui, "Versions", |ui| versions_menu(ui, r));
    ui.menu_button("Help", |ui| help_menu(ui, r, about));
}

/// A command as a menu entry: clicked, it goes to `out` and the menu closes.
fn item(ui: &mut egui::Ui, c: Command, out: &mut Vec<Command>) {
    if c.menu_item(ui) {
        out.push(c);
        ui.close();
    }
}

/// Edit: undo and redo, the selection, Snap and Tools.
fn edit_menu(ui: &mut egui::Ui, r: &mut Ready, out: &mut Vec<Command>) {
    let editable = r.model.can_edit().is_ok();
    // A viewer undoes their own notes and kept measurements.
    ui.add_enabled_ui(r.model.may_undo(), |ui| {
        item(ui, Command::Undo, out);
        item(ui, Command::Redo, out);
    });
    ui.add_enabled_ui(editable, |ui| {
        item(ui, Command::DeleteSelected, out);
    });
    item(ui, Command::ClearSelection, out);
    item(ui, Command::GoTo, out);
    ui.separator();
    crate::menu::options_menu(ui, "Snap: what can be clicked", |ui| {
        snap_panel(ui, &mut r.snaps)
    });
    ui.separator();
    // A tick menu (the option below): ticking it keeps the menu open;
    // choosing a tool closes it.
    crate::menu::options_menu(ui, "Tools", |ui| {
        item(ui, Command::Inventory, out);
        // Theme by theme, a line between them (as the inventory groups them).
        let mut theme = "";
        for t in crate::tools::Tool::ALL {
            if t.theme() != theme {
                // The Structures group ends with its command (a window,
                // no tool held).
                if theme == "Structures" {
                    item(ui, Command::NewPylon, out);
                }
                ui.separator();
                theme = t.theme();
            }
            let held = r.hotbar.tool() == t;
            let mut b = egui::Button::selectable(held, (t.image(ui.ctx(), 16.0), t.name()))
                .image_tint_follows_text_color(true);
            if let Some(k) = t.key() {
                b = b.shortcut_text(k);
            }
            if ui.add(b).on_hover_text(t.help()).clicked() {
                out.push(Command::Hold(t));
                ui.close();
            }
        }
        if ui
            .button("Measurements panel")
            .on_hover_text("The measurements made: copy, CSV")
            .clicked()
        {
            r.measuring.open = true;
            ui.close();
        }
        crate::menu::options_menu(ui, "Display options", |ui| {
            ui.label(
                egui::RichText::new("Kept measurements and notes (yours only)")
                    .small()
                    .weak(),
            );
            crate::measure::others_ticks(ui, &mut r.model.section_display);
        });
    });
}

/// View: the pages, the route worked on, the cases shown, layers, the UI scale.
fn view_menu(
    ui: &mut egui::Ui,
    r: &mut Ready,
    dock: &mut DockState<Tab>,
    out: &mut Vec<Command>,
    customize: &mut bool,
    ui_scale: &mut f32,
) {
    item(ui, Command::FitViews, out);
    ui.separator();
    ui.label(egui::RichText::new("Pages").small().weak());
    let mut page = |ui: &mut egui::Ui, tab: Tab| {
        let mut open = dock.find_tab(&tab).is_some();
        if ui.checkbox(&mut open, tab.title()).changed() {
            if open {
                open_page(dock, tab);
            } else {
                close_page(dock, tab);
            }
        }
    };
    for tab in Tab::VIEWS.into_iter().filter(|t| !t.advanced()) {
        page(ui, tab);
    }
    crate::menu::options_menu(ui, "Advanced", |ui| {
        for tab in Tab::VIEWS.into_iter().filter(|t| t.advanced()) {
            page(ui, tab);
        }
    });
    crate::help::guide_button(ui, "Views", crate::plan::VIEWS_HELP);
    ui.separator();
    // Ticks keep it open.
    crate::menu::options_menu(ui, "Working on", |ui| {
        working_on_menu(ui, r);
    });
    // Towers shared by several routes (phase 8): the routes this user
    // edits, and the routes made out of date. Ticks keep it open.
    if r.model.remote.is_none() && r.model.editing.is_ok() && r.model.line.routes.len() > 1 {
        crate::menu::options_menu(ui, "Editable routes (working set)", |ui| {
            working_set_menu(ui, r);
        });
    }
    item(ui, Command::DisplayCases, out);
    if ui
            .button("Cross-section… (C)")
            .on_hover_text(
                "A cut across the line at a station or a structure: a 3D panel of its own, holding only the slab",
            )
            .clicked()
        {
            r.open_cut_dialog();
            ui.close();
        }
    crate::menu::options_menu(ui, "Profile aspect ratio", |ui| {
        // Remembered with the other display choices when the app saves.
        crate::profile::ratio_menu(ui, &mut r.model.profile_ratio);
    });
    crate::menu::options_menu(ui, "Sheet preview", |ui| r.drawings.preview_menu(ui));
    // Ticks keep it open; this user's, remembered with the project.
    crate::menu::options_menu(ui, "Lines on the ground beside the line", |ui| {
        let routes = crate::ground_lines::routes(&r.model.line);
        // The weather cases and project lines the lines take: those
        // displayed (decided 2026-10-22).
        let displayed = crate::ground_lines::Displayed::of(&r.model, r.case)
            .cases()
            .iter()
            .filter_map(|&k| r.model.cases.get(k).map(|c| c.case.name.clone()))
            .collect::<Vec<_>>()
            .join(", ");
        let projects: Vec<String> = if r.visible.contains(&Layer::OtherLines) {
            r.model.other_lines.iter().map(|o| o.name.clone()).collect()
        } else {
            Vec::new()
        };
        let mut build = false;
        crate::ground_lines::menu(
            ui,
            &mut r.model.ground_lines,
            &routes,
            &displayed,
            &projects,
            r.model.sources.corridor,
            r.ground_lines.drawn.as_deref(),
            &mut build,
        );
        // Terrain › Terrain surfaces, at Build from LiDAR.
        if build {
            r.surfaces.show(&r.model);
        }
    });
    crate::menu::options_menu(ui, "Layers", |ui| {
        // In the Layers list's groups.
        for (k, (group, layers)) in crate::scene::LAYER_GROUPS.iter().enumerate() {
            if k > 0 {
                ui.separator();
            }
            ui.label(egui::RichText::new(*group).small().weak());
            for layer in *layers {
                let mut on = r.visible.contains(layer);
                if ui.checkbox(&mut on, layer.name()).changed() {
                    if on {
                        r.visible.insert(*layer);
                    } else {
                        r.visible.remove(layer);
                    }
                }
            }
        }
    });
    ui.separator();
    // A tick menu: it stays open (the scale kept between runs).
    crate::menu::options_menu(ui, "UI scale", |ui| crate::style::scale_menu(ui, ui_scale));
    // The snap marker and the snap distance (kept between runs): ticking
    // keeps the menu open (it is one).
    ohl_ui::snap_marker::Settings::menu(ui);
    if ui.button("Customize the quick bar…").clicked() {
        *customize = true;
        ui.close();
    }
}

/// Project: the project's data by task — Terrain, Structures, Sections,
/// Criteria (the menu was named Line until 2026-12-11).
fn line_menu(ui: &mut egui::Ui, r: &mut Ready, out: &mut Vec<Command>) {
    crate::menu::options_menu(ui, "Terrain", |ui| terrain_menu(ui, r, out));
    ui.menu_button("Structures", |ui| {
        use crate::library::LibraryKind;
        use crate::tables::TableKind;
        ui.label(egui::RichText::new("Libraries").small().weak());
        item(ui, Command::Library(LibraryKind::StructureTypes), out);
        item(ui, Command::Library(LibraryKind::Insulators), out);
        item(ui, Command::Library(LibraryKind::Parts), out);
        item(ui, Command::StringBuilder, out);
        if ui
            .button(crate::string_library_window::MENU)
            .on_hover_text(
                "Every string written inline (on the structures, in the project's structure \
                 types) gets an entry of the project's insulator library: a preview first, \
                 then one command",
            )
            .clicked()
        {
            r.open_string_library();
            ui.close();
        }
        ui.separator();
        ui.label(egui::RichText::new("Tables").small().weak());
        item(ui, Command::Table(TableKind::Structures), out);
        item(ui, Command::Table(TableKind::Strings), out);
        item(ui, Command::Table(TableKind::Insulators), out);
        item(ui, Command::Table(TableKind::StringShapes), out);
        // The load cases and which structures take them (decided
        // 2026-11-15: moved here from Criteria, the groups instead of the
        // per-structure and per-type sets).
        ui.separator();
        ui.label(egui::RichText::new("Load cases").small().weak());
        if ui
            .button("Load cases…")
            .on_hover_text(
                "The load case library: each case a weather case, the wires' condition, the \
                 factors, broken or removed wires, the wind, ice and snow on the structures",
            )
            .clicked()
        {
            out.push(Command::Library(LibraryKind::LoadCases));
            ui.close();
        }
        if ui
            .button("Load cases per group…")
            .on_hover_text(
                "Which structures take which load cases: groups of structures (picked, or by \
                 type, line angle, station, dead end), each ticking cases of the library; in no \
                 group, every case",
            )
            .clicked()
        {
            r.structure_groups.open = true;
            ui.close();
        }
        ui.separator();
        // Under the structures (decided 2026-11-14), not Plans & sheets.
        if ui
            .button("Staking table…")
            .on_hover_text(
                "Where each structure is set out on site: station, offset, line angle, spans, \
                 coordinates, ground and bearing, and the feet of the typed structures",
            )
            .clicked()
        {
            r.staking.open(&r.model, ui.ctx());
            ui.close();
        }
        ui.separator();
        crate::menu::options_menu(ui, "Display options", |ui| {
            ui.label(
                egui::RichText::new("Labels in each view (yours only)")
                    .small()
                    .weak(),
            );
            if r.model.section_display.structures_ui(ui) {
                r.refresh_views();
            }
        });
        // Adding structures is the Add structure tool (on an alignment
        // point: also on the other points of that alignment, one command);
        // New pylon from a template is in Edit › Tools (Structures).
        ui.separator();
        if ui
            .button("Spot structures…")
            .on_hover_text(
                "The least-cost structures along a route (proposal saved as a new line file)",
            )
            .clicked()
        {
            r.spot.open(&r.model);
            ui.close();
        }
        if ui
            .button("Angles around structures…")
            .on_hover_text(
                "Which angle means ahead along the line (string directions, the compass)",
            )
            .clicked()
        {
            r.angles_window = Some(r.model.line.display.ahead_deg);
            ui.close();
        }
    });
    ui.menu_button("Sections", |ui| {
            use crate::library::LibraryKind;
            use crate::tables::TableKind;
            ui.label(egui::RichText::new("Libraries").small().weak());
            item(ui, Command::Library(LibraryKind::Cables), out);
            ui.separator();
            ui.label(egui::RichText::new("Tables").small().weak());
            item(ui, Command::Table(TableKind::Sections), out);
            item(ui, Command::Table(TableKind::Jumpers), out);
            item(ui, Command::Table(TableKind::SpanObjects), out);
            item(ui, Command::Table(TableKind::LoadTypes), out);
            item(ui, Command::Table(TableKind::Spacers), out);
            item(ui, Command::Table(TableKind::Systems), out);
            item(ui, Command::Table(TableKind::ConductorPaths), out);
            item(ui, Command::Table(TableKind::Circuits), out);
            if ui
                .button("Wire colours from a plugin…")
                .on_hover_text(
                    "A plugin suggests a colour for each circuit and phase (e.g. a utility's \
                     colour table); shown first, applied as the sections' own colours, one \
                     command",
                )
                .clicked()
            {
                r.wire_colours.show();
                ui.close();
            }
            ui.separator();
            ui.label(egui::RichText::new("Construction").small().weak());
            if ui
                .button("Stringing chart…")
                .on_hover_text(
                    "Per span the sag, horizontal tension, catenary constant and return-wave \
                     times of chosen sections over a range of temperatures, initial or final; \
                     CSV and a printable page",
                )
                .clicked()
            {
                r.stringing_chart.show();
                ui.close();
            }
            if ui
                .button("Clipping offsets of a pull…")
                .on_hover_text(
                    "The clipping offset at each suspension structure of one pull through one \
                     or several sections, sagged at one temperature and clipped in at another",
                )
                .clicked()
            {
                let section = match &r.selection {
                    crate::selection::Selection::Span { section, .. } => Some(section.clone()),
                    _ => None,
                };
                r.clipping_offsets.show(&r.model, section.as_deref());
                ui.close();
            }
            ui.separator();
            crate::menu::options_menu(ui, "Display options", |ui| {
                ui.label(
                    egui::RichText::new("How the wires are drawn and what is written next to them, in each view (yours only)")
                        .small()
                        .weak(),
                );
                if r.model.section_display.ui(ui) {
                    // Colours, line codes and arrows: drawn again.
                    r.refresh_views();
                }
            });
        });
    ui.menu_button("Criteria", |ui| {
            use crate::library::LibraryKind;
            use crate::tables::TableKind;
            if ui
                .button("Weather cases")
                .on_hover_text("Every weather case in one table: wind, ice, temperatures")
                .clicked()
            {
                out.push(Command::Table(TableKind::WeatherCases));
                ui.close();
            }
            if ui
                .button("Merge duplicate weather cases…")
                .on_hover_text(
                    "Weather cases with the same weather under other names merged into one, \
                     everything naming them following",
                )
                .clicked()
            {
                r.merge_cases.open = true;
                r.merge_cases.groups = None;
                ui.close();
            }
            if ui
                .button("Weather case groups…")
                .on_hover_text(
                    "Named groups of weather cases with a description, picked as one in the \
                     checks",
                )
                .clicked()
            {
                r.case_groups.show();
                ui.close();
            }
            item(ui, Command::Library(LibraryKind::WeatherCases), out);
            // The load cases and their groups: Project › Structures
            // (2026-11-15).
            if ui
                .button("Creep-Stretch…")
                .on_hover_text(
                    "The weather cases for the permanent stretch due to creep and due to load \
                     (sections calculated after Creep, after Load or for Max Sag)",
                )
                .clicked()
            {
                r.creep_stretch_window = Some(crate::route_parameters::current(&r.model).creep_stretch);
                ui.close();
            }
            if ui
                .button("Bimetallic conductor model…")
                .on_hover_text(
                    "What the outer strands of bimetallic cables do above the transition \
                     temperature: bird cage or compression (cables that give their own keep it)",
                )
                .clicked()
            {
                r.bimetallic_window = Some(crate::route_parameters::current(&r.model).bimetallic);
                ui.close();
            }
            if ui
                .button("Calculation options…")
                .on_hover_text(
                    "How the calculations are done in this project (a route with parameters of its \
                     own: on it, Parameters per route): what of the jumpers the \
                     sections carry at their clamps",
                )
                .clicked()
            {
                r.solver_window = Some(crate::route_parameters::current(&r.model).solver);
                ui.close();
            }
            if ui
                .button("Default values…")
                .on_hover_text(
                    "What new objects start with in this project and what the calculations take \
                     where nothing else gives a value (jumpers, insulators, Q, thermal, clearances); \
                     exported and imported as a file",
                )
                .clicked()
            {
                r.defaults_window = Some((crate::route_parameters::current(&r.model).defaults, None));
                ui.close();
            }
            if ui
                .button("Parameters per route…")
                .on_hover_text(
                    "Which routes carry parameters of their own (their sections solved and \
                     checked under them) and which take the project's",
                )
                .clicked()
            {
                r.route_parameters.open = true;
                ui.close();
            }
            if ui
                .button("Design code…")
                .on_hover_text(
                    "Weather and load cases from a design-code plugin and your parameter file",
                )
                .clicked()
            {
                r.design_code.open = true;
                ui.close();
            }
            // (Loads for structures is gone, 2026-11-15: a placed structure
            // gets its library cases only, through its groups.)
        });
}

/// Checks: run on demand, the model unchanged.
fn checks_menu(ui: &mut egui::Ui, r: &mut Ready, out: &mut Vec<Command>) {
    ui.label(
        egui::RichText::new("Run on demand; the model is not changed")
            .small()
            .weak(),
    );
    if ui
        .button("Performed checks…")
        .on_hover_text(
            "The library of the checks saved on this branch: whether the line changed \
                 since, status, note; open one again, export, import",
        )
        .clicked()
    {
        r.check_library.show();
        ui.close();
    }
    ui.separator();
    ui.label(egui::RichText::new("Structure loads").strong());
    if ui
        .button("Compute structure loads")
        .on_hover_text(
            "Opens the Structure loads window: the loads on the structures at every attachment \
             and their usage, in the load cases their groups give them (Project › Structures › \
             Load cases…); nothing is computed until you press Run",
        )
        .clicked()
    {
        // Opening computes nothing: Run does (decided 2026-11-15: "i would
        // like to have to click on run to start it").
        r.loads.open = true;
        ui.close();
    }
    ui.separator();
    ui.label(egui::RichText::new("Clearances").strong());
    ui.label(egui::RichText::new(CLEARANCES_ABOUT).small().weak());
    ui.menu_button("Ground clearances", |ui| {
        ui.label(
            egui::RichText::new(
                "From the wires to the ground and the LiDAR points: the rules are typed \
                     in each window (it starts with the ground's) and kept in the project",
            )
            .small()
            .weak(),
        );
        if ui
            .button("Vertical clearances…")
            .on_hover_text(
                "Ground and LiDAR points straight under the wires, within a width on \
                     each side; rules by voltage, weather case, distance and target; the wind \
                     stepped; results in the window",
            )
            .clicked()
        {
            r.vertical_clearances.show(&r.model);
            ui.close();
        }
        if ui
            .button("Radial clearances…")
            .on_hover_text(
                "The direct distance from the wires to the ground and LiDAR points; rules \
                     by voltage, weather case, distance and target; the wind stepped; results \
                     in the window",
            )
            .clicked()
        {
            r.radial_clearances.show(&r.model);
            ui.close();
        }
    });
    // Ticks keep it open.
    crate::menu::options_menu(ui, "Wire clearances", |ui| {
        ui.label(
            egui::RichText::new(
                "Between the wires of this line and to exclusion zones: the rules of a \
                     rule file (.ohlr), in every weather case of its rules; results in the \
                     Clearances window (other lines: `ohl line --other-line`)",
            )
            .small()
            .weak(),
        );
        item(ui, Command::RunChecks, out);
        let c = &mut r.clearances;
        ui.checkbox(&mut c.auto, "also after every edit")
            .on_hover_text("The check runs again after each edit and change of weather case");
        if !c.files.is_empty() {
            ui.menu_button("Rule file", |ui| {
                let mut chosen = None;
                for (k, p) in c.files.iter().enumerate() {
                    let name = p
                        .file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                    if ui.radio(c.chosen == Some(k), name).clicked() {
                        chosen = Some(k);
                    }
                }
                if let Some(k) = chosen {
                    c.choose(k);
                }
            });
        }
        if ui
            .button("Add a rule file…")
            .on_hover_text("A clearance rule file (.ohlr) kept in the project")
            .clicked()
        {
            ui.close();
            add_rule_file(r);
        }
        if ui
            .button("Show results")
            .on_hover_text("Opens the Clearances window: its setup and its results")
            .clicked()
        {
            r.clearances.open = true;
            ui.close();
        }
    });
    // A line of its own beside the ground and wire clearances (decided
    // 2026-11-12: "move the internal clearances out of the wire
    // clearances. It should be another line with ground clearances and
    // wire clearances"; it sat at the end of Wire clearances since
    // 2026-10-27). One entry, no submenu of one item under the same name
    // (decided 2026-11-13: "if we need more we'll redesign this later").
    if ui
        .button("Internal clearances…")
        .on_hover_text(
            "From the wires to the structures: at each structure with a body (detail 2 or \
                 3), the conductors near it, its jumpers and its strings' live ends against \
                 its members, by rules typed in the window and kept in the project, per \
                 weather case; results in the window",
        )
        .clicked()
    {
        r.internal_clearances.show(&r.model);
        ui.close();
    }
    ui.separator();
    ui.label(egui::RichText::new("Thermal rating").strong());
    if ui
        .button("Thermal rating…")
        .on_hover_text(
            "Ampacity per section and ambient case (IEEE 738, CIGRE TB 601 / 207), and the \
                 highest temperature the clearances allow",
        )
        .clicked()
    {
        r.thermal.show(&r.model);
        ui.close();
    }
    ui.separator();
    ui.menu_button("Electrical", |ui| {
        if ui
            .button("Line parameters…")
            .on_hover_text(
                "Series impedance with earth return (Carson), the earth wires reduced out, \
                     and capacitance per circuit: positive and zero sequence per km and in total, \
                     from the wires as solved in a weather case",
            )
            .clicked()
        {
            r.line_parameters.show(r.case);
            ui.close();
        }
        if ui
            .button("Magnetic field…")
            .on_hover_text(
                "The magnetic flux density of the line's currents (Biot–Savart): profiles \
                     across the line, values at given points, an optional limit with the margin; \
                     3D from the wires as solved in a weather case, or 2D",
            )
            .clicked()
        {
            r.magnetic_field.show(r.case);
            ui.close();
        }
        if ui
            .button("Electric field…")
            .on_hover_text(
                "The electric field of the line's voltages (charges per wire from the \
                     potential coefficients, their images in the ground): profiles across the \
                     line, values at given points, an optional limit with the margin; 3D from \
                     the wires as solved in a weather case, or 2D",
            )
            .clicked()
        {
            r.electric_field.show(r.case);
            ui.close();
        }
        if ui
            .button("Buildings (fields)…")
            .on_hover_text(
                "The buildings near the line, found by a plugin with field presets from the \
                     point cloud's classes and the survey codes ticked: their cuts and places of \
                     sensitive use set up in the Magnetic field and Electric field windows, \
                     with a field plan template's limits and weather case",
            )
            .clicked()
        {
            r.building_fields.show(r.case);
            ui.close();
        }
        if ui
            .button("Lightning shielding…")
            .on_hover_text(
                "Whether the shielding wires keep lightning off the phases, along every span: \
                     by a fixed shielding angle or the rolling sphere (electrogeometric model), \
                     by the rules of a rule file",
            )
            .clicked()
        {
            r.lightning.show(&r.model);
            ui.close();
        }
    });
    ui.separator();
    ui.label(egui::RichText::new("Analyses").strong());
    if ui
        .button("Galloping ellipses…")
        .on_hover_text("Ellipses of the wires of each span by a galloping parameter file (.ohlg)")
        .clicked()
    {
        r.galloping.show(&r.model, r.case);
        ui.close();
    }
    if ui
        .button("Wire tensions…")
        .on_hover_text(
            "The tension of every span against the largest a rule allows: a factor of the \
                 wire type's rated tensile strength, per weather case",
        )
        .clicked()
    {
        r.wire_tensions.show(&r.model);
        ui.close();
    }
    if ui
        .button("Ice shedding…")
        .on_hover_text(
            "The jump of a wire when its ice drops (the simplified method: the static rise \
                 × a rebound factor), against the other wires of its span, by the rules of a \
                 rule file",
        )
        .clicked()
    {
        r.ice_shedding.show(&r.model);
        ui.close();
    }
    if ui
        .button("String checks…")
        .on_hover_text(
            "Every string as solved: its load and swing against its own limits and the \
                 rules', and the suspension strings' uplift, per weather case",
        )
        .clicked()
    {
        r.string_checks.show(&r.model);
        ui.close();
    }
    // The checks of the check plugins in use, in their own submenus
    // (none without them).
    let checks: Vec<(Vec<String>, ohl_io::checks::PluginCheck)> = r
        .model
        .checks
        .iter()
        .map(|c| (c.info.menu.clone(), c.clone()))
        .collect();
    if let Some(id) = plugin_checks_menu(ui, &checks) {
        if id == ohl_io::checks::PHASE_DISTANCE {
            r.phase_distance.show(&r.model);
        } else if id == ohl_io::checks::UNEQUAL_WIND {
            r.unequal_wind.show(&r.model);
        }
        ui.close();
    }
    if ui
        .button("Vegetation…")
        .on_hover_text("Vegetation points near the wires, growth and trees falling in")
        .clicked()
    {
        r.vegetation.show(r.case);
        ui.close();
    }
    if ui
        .button("Safety volumes…")
        .on_hover_text(
            "The space within a distance (by voltage) of the wires in every position of \
                 the weather cases, for work near the line; exported as DXF, IFC, KML",
        )
        .clicked()
    {
        r.safety_volume.show(r.case);
        ui.close();
    }
    if ui
        .button("As-built wires…")
        .on_hover_text("Catenaries fitted to the LiDAR wire points, against the model")
        .clicked()
    {
        r.wirefit.open = true;
        ui.close();
    }
}

/// Versions: the line worked on and its uncommitted changes, committing,
/// the project lines, the history's windows, the offline copy, the lines
/// shown next to it ([`crate::project_lines::menu`]).
fn versions_menu(ui: &mut egui::Ui, r: &mut Ready) {
    crate::project_lines::menu(ui, r);
}

/// Help: the manual, About, Next steps, the controls of each view.
fn help_menu(ui: &mut egui::Ui, r: &mut Ready, about: &mut bool) {
    crate::help::manual_entries(ui, &mut r.status);
    if ui
        .button(format!("About {}", crate::APP_NAME))
        .on_hover_text("Its version, what it is, its licence")
        .clicked()
    {
        *about = true;
        ui.close();
    }
    ui.separator();
    if ui
        .button("Next steps")
        .on_hover_text(
            "What a line still needs, computed from the project: each step a link to \
                 where it is done",
        )
        .clicked()
    {
        r.open_page = Some((Tab::NextSteps, None));
        ui.close();
    }
    ui.menu_button("Controls", |ui| {
        for page in ControlsPage::ALL {
            if ui
                .button(page.name())
                .on_hover_text(format!(
                    "How the {} view is moved and used: the keys and mouse",
                    page.name()
                ))
                .clicked()
            {
                r.controls_window = Some(page);
                ui.close();
            }
        }
    });
}

/// Runs a command of the menus or the quick bar.
pub(super) fn run_command(
    ctx: &egui::Context,
    r: &mut Ready,
    dock: &mut DockState<Tab>,
    c: crate::menu::Command,
) {
    use crate::edit::Action;
    use crate::menu::Command;
    let editable = r.model.can_edit().is_ok();
    match c {
        Command::Undo if r.model.may_undo() => {
            r.perform(Action::Undo);
        }
        Command::Redo if r.model.may_undo() => {
            r.perform(Action::Redo);
        }
        Command::Undo | Command::Redo => {}
        Command::FitViews => {
            r.view3d.camera = None;
            r.plan.refit();
        }
        Command::ClearSelection => r.select(Selection::None),
        Command::DeleteSelected => {
            if editable {
                r.delete_selected();
            }
        }
        Command::GoTo => {
            r.goto = match &r.selection {
                Selection::Structure(id) => Some(id.clone()),
                _ => r.model.line.structures.first().map(|s| s.id.clone()),
            };
        }
        Command::Inventory => {
            r.inventory = true;
            if r.view3d.captured {
                crate::view3d::View3d::set_captured(&mut r.view3d.captured, ctx, false);
            }
            r.xsections.free_mouse(ctx);
        }
        Command::RunChecks => {
            r.clearances.stale = true;
            start_clearance_check(ctx, r);
            r.clearances.open = true;
        }
        Command::Library(k) => open_page(dock, Tab::Library(k)),
        Command::Save => r.save_all(),
        Command::DisplayCases => {
            let shown = r.model.shown(r.case);
            r.display_window = Some(DisplayWindow {
                ticks: (0..r.model.cases.len())
                    .map(|k| shown.contains(&k))
                    .collect(),
                mode: r.model.cases_shown,
            });
        }
        Command::Table(k) => open_page(dock, Tab::Table(k)),
        Command::Hold(t) => r.hotbar.hold(t),
        Command::NewPylon => {
            r.pylon_builder = Some(crate::pylon_builder::PylonBuilder::new(&r.model));
        }
        Command::StringBuilder => {
            // The selected string's assembly, else the one shown before.
            let id = match &r.selection {
                Selection::String { structure, label } => r
                    .model
                    .line
                    .structure(structure)
                    .and_then(|s| s.string(label))
                    .and_then(|x| x.insulator.clone()),
                _ => None,
            };
            r.string_builder.open_on(id.as_deref().unwrap_or(""));
        }
    }
}

pub(super) fn snap_panel(ui: &mut egui::Ui, snaps: &mut crate::selection::Snaps) {
    use crate::selection::Snap;
    ui.label(egui::RichText::new("What can be clicked").strong());
    for kind in Snap::ALL {
        let mut on = snaps.on(kind);
        if ui.checkbox(&mut on, kind.name()).changed() {
            if on {
                snaps.0.insert(kind);
            } else {
                snaps.0.remove(&kind);
            }
        }
    }
    ui.horizontal(|ui| {
        if ui.button("All").clicked() {
            snaps.0 = Snap::ALL.into_iter().collect();
        }
        if ui.button("None").clicked() {
            snaps.0.clear();
        }
        if ui.button("Default").clicked() {
            *snaps = crate::selection::Snaps::default();
        }
    });
    ui.label(
        egui::RichText::new(
            "At about the same distance, points win over the lines they sit on, structures over wires.",
        )
        .small(),
    );
}

pub(super) fn model_panel(
    ui: &mut egui::Ui,
    r: &mut Ready,
    groups: &mut crate::scene::LayerGroups,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(egui::RichText::new("Layers").strong());
        // In their groups, each foldable (kept between runs).
        groups.ui(ui, &mut r.visible);
        if let Some(cam) = r.view3d.camera.as_mut() {
            ui.add(
                egui::Slider::new(&mut cam.exaggeration, 1.0..=10.0)
                    .text("height ×")
                    .logarithmic(true),
            );
        }
        ui.separator();
        // Only the routes worked on are calculated: the failures and
        // warnings below are theirs.
        if let Some(part) = r.model.worked_part() {
            ui.label(
                egui::RichText::new(format!(
                    "Calculated: the routes worked on ({} of {} sections); failures and warnings \
                     are theirs",
                    part.sections.len(),
                    r.model.line.sections.len()
                ))
                .small()
                .weak(),
            );
        }
        // Failures by weather case (the cases are chosen with Display
        // weather cases).
        // Each one a link: that weather case is shown and the views go to
        // the section or jumper (to its structure when it has no shape).
        let mut clicked: Option<(usize, String)> = None;
        let pending: Vec<&str> = r
            .model
            .cases
            .iter()
            .enumerate()
            .filter(|(k, _)| !r.model.drawn_up(*k))
            .map(|(_, c)| c.case.name.as_str())
            .collect();
        if !pending.is_empty() {
            ui.label(
                egui::RichText::new(format!("Solved when shown: {}", pending.join(", ")))
                    .small()
                    .weak(),
            );
        }
        for (k, c) in r.model.cases.iter().enumerate() {
            if c.failed.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(
                egui::RichText::new(format!(
                    "{}: {} sections or jumpers failed",
                    c.case.name,
                    c.failed.len()
                ))
                .color(ui.visuals().error_fg_color),
            )
            .id_salt(("failed", k))
            .default_open(c.failed.len() <= 10)
            .show(ui, |ui| {
                for f in &c.failed {
                    let (id, why) = f.split_once(": ").unwrap_or((f.as_str(), ""));
                    if ui
                        .link(egui::RichText::new(id).small())
                        .on_hover_text(why)
                        .clicked()
                    {
                        clicked = Some((k, id.to_owned()));
                    }
                    ui.label(egui::RichText::new(why).small().weak());
                }
            });
        }
        // Warnings of the solved sections (2026-10-22: a state beyond the
        // stress-strain curves' range; strings beyond their compression),
        // each a link like the failures; a long list scrolls.
        for (k, c) in r.model.cases.iter().enumerate() {
            let notes: Vec<(&str, &str)> = c
                .shapes
                .iter()
                .flat_map(|s| s.flags.iter().map(|f| (s.section.as_str(), f.as_str())))
                .collect();
            if notes.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(
                egui::RichText::new(format!("{}: {} warnings", c.case.name, notes.len()))
                    .color(ui.visuals().warn_fg_color),
            )
            .id_salt(("warnings", k))
            .default_open(notes.len() <= 10)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("warnings-scroll", k))
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for (id, f) in &notes {
                            if ui
                                .link(egui::RichText::new(*id).small())
                                .on_hover_text(*f)
                                .clicked()
                            {
                                clicked = Some((k, (*id).to_owned()));
                            }
                            ui.label(egui::RichText::new(*f).small().weak());
                        }
                    });
            });
        }
        if let Some((k, id)) = clicked {
            r.go_to_failure(k, &id);
        }
        left_out_ui(ui, r.model.library.skipped());
        ui.separator();
        // The file's name, its path on hover (never printed: as OHL-Structure's
        // header).
        let file = &r.model.sources.file;
        let name = file.file_name().map_or_else(
            || file.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        ui.label(egui::RichText::new(name).small())
            .on_hover_text(file.display().to_string());
        // What was read when the project opened: folded (a long list of
        // files and libraries).
        egui::CollapsingHeader::new(format!("Loaded ({} lines)", r.model.log.len()))
            .id_salt("load-log")
            .default_open(false)
            .show(ui, |ui| {
                for l in &r.model.log {
                    ui.label(egui::RichText::new(l).small());
                }
            });
    });
}

/// The wire types the wire library left out when it was read (they do
/// not read or do not check, or their id is taken), each with its reason,
/// beside the failures and warnings of the cases: the sections on them
/// find no wire. A long list scrolls.
fn left_out_ui(ui: &mut egui::Ui, skipped: &[ohl_cables::Skipped]) {
    if skipped.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(
        egui::RichText::new(format!(
            "Wire library: {} wire type{} left out",
            skipped.len(),
            if skipped.len() == 1 { "" } else { "s" }
        ))
        .color(ui.visuals().warn_fg_color),
    )
    .id_salt("wires-left-out")
    .default_open(skipped.len() <= 10)
    .show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("wires-left-out-scroll")
            .max_height(200.0)
            .show(ui, |ui| {
                for s in skipped {
                    ui.label(egui::RichText::new(s.to_string()).small().weak());
                }
            });
    });
}

/// The checks of the plugins as menus: each in its submenu (`menu`, outer
/// first), as its plugin gives it; the id of the one clicked. A check this
/// OpenOHL does not measure for is shown, not usable.
pub(super) fn plugin_checks_menu(
    ui: &mut egui::Ui,
    checks: &[(Vec<String>, ohl_io::checks::PluginCheck)],
) -> Option<String> {
    let mut clicked = None;
    let mut submenus: Vec<&String> = Vec::new();
    for (path, _) in checks {
        if let Some(first) = path.first()
            && !submenus.contains(&first)
        {
            submenus.push(first);
        }
    }
    for name in submenus {
        let inner: Vec<(Vec<String>, ohl_io::checks::PluginCheck)> = checks
            .iter()
            .filter(|(p, _)| p.first() == Some(name))
            .map(|(p, c)| (p[1..].to_vec(), c.clone()))
            .collect();
        ui.menu_button(name, |ui| {
            if let Some(id) = plugin_checks_menu(ui, &inner) {
                clicked = Some(id);
            }
        });
    }
    for (_, c) in checks.iter().filter(|(p, _)| p.is_empty()) {
        let known = [ohl_io::checks::PHASE_DISTANCE, ohl_io::checks::UNEQUAL_WIND]
            .contains(&c.info.id.as_str());
        let help = c
            .info
            .explanation
            .split("\n\n")
            .next()
            .unwrap_or_default()
            .replace('\n', " ");
        let b = ui
            .add_enabled(known, egui::Button::new(format!("{}…", c.info.title)))
            .on_hover_text(format!("{help} ({})", c.plugin))
            .on_disabled_hover_text(format!(
                "{}: this version of OpenOHL does not measure for \"{}\"",
                c.plugin, c.info.id
            ));
        if b.clicked() {
            clicked = Some(c.info.id.clone());
        }
    }
    clicked
}

/// The project's ground clearance rules (Checks › Ground clearances ›
/// Vertical clearances, else the rule file chosen in Checks ›
/// Clearances) and the last clearance check's violations: what the
/// drawings take for the clearance line and the markers.
pub(super) fn drawing_checks(r: &Ready) -> (Vec<ohl_clearance::Rule>, Vec<([f64; 3], String)>) {
    let file = crate::clearance_zones::ZoneWindow::project_file(
        &r.model,
        ohl_clearance::zone::Measure::Vertical,
    );
    let ground = |rules: Vec<ohl_clearance::Rule>| -> Vec<ohl_clearance::Rule> {
        rules
            .into_iter()
            .filter(|x| x.target == ohl_clearance::Target::Ground && x.vertical.is_some())
            .collect()
    };
    let mut rules = if file.is_file() {
        ohl_clearance::RuleSet::load_with(&file, &(&r.model.line.defaults).into())
            .map(|s| ground(s.rules))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    if rules.is_empty()
        && let Some(Ok(chosen)) = &r.clearances.rules
    {
        rules = ground(chosen.clone());
    }
    let markers = match &r.clearances.report {
        Some(Ok(report)) => report
            .findings
            .iter()
            .map(|f| {
                (
                    f.at,
                    match f.band {
                        Some(b) => format!(
                            "{}: {}",
                            f.rule,
                            ohl_clearance::zone::screen_text(b, f.at, f.target)
                        ),
                        None => format!(
                            "{} {}: {:.2} m < {:.2} m",
                            f.rule, f.measure, f.distance, f.required
                        ),
                    },
                )
            })
            .collect(),
        _ => Vec::new(),
    };
    (rules, markers)
}

/// The help of View › Working on (its (?)).
pub(crate) const WORKING_ON_HELP: &str = "The routes you work on (yours only, remembered on \
     this computer). The tables, the check windows' lists and the profile keep to their objects \
     (a structure on two routes, a junction, is in both), and each list says how many it leaves \
     out. The calculations run on their objects only, and each result names the routes it \
     covers; a check that needs what is near reads the other routes within its reach, read-only, \
     and says which; a tower shared with another route carries that route's wires too; the \
     fields take every wire within their distance. Everything else is drawn faded in the 3D \
     view and the plan, or hidden. The views calculate these routes only, with everything their \
     results depend on (the results are the whole line's, to the bit): the other routes' wires \
     are drawn from their stringing data, \"not calculated: not worked on\", their jumpers not at \
     all; a check, sheet, report or export that needs them calculates them first. The case \"Each \
     section's own case\" and branches of other routes: the first still calculates the whole \
     line, a branch shown beside this one only the routes ticked. Every route ticked (All): the \
     whole line, as before; it is kept as your choice.";

/// View › Working on (O17 phase W, 2026-12-10; one route since
/// 2026-11-01): the routes worked on, ticked in a searchable list (none
/// or every one: all), the other routes faded or hidden, and what the
/// choice leaves out.
pub(crate) fn working_on_menu(ui: &mut egui::Ui, r: &mut Ready) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(
                "The lists and calculations keep to the routes ticked; the rest is drawn \
                 faded, not calculated (yours only)",
            )
            .small()
            .weak(),
        );
        crate::check_help::question(ui, WORKING_ON_HELP);
    });
    let items: Vec<crate::tick_list::Item> = r
        .model
        .line
        .routes
        .iter()
        .map(|x| {
            let label = if x.name.is_empty() || x.name == x.id {
                x.id.clone()
            } else {
                format!("{} ({})", x.name, x.id)
            };
            crate::tick_list::Item::new(x.id.clone(), label)
        })
        .collect();
    // None ticked (after None, before a tick) is the whole line too, shown
    // unticked until the next tick (kept while the menu is open).
    let none_id = egui::Id::new("working-on-none-ticked");
    let none_ticked = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(none_id))
        .unwrap_or(false);
    let large = r.model.line.sections.len() >= crate::first_routes::LARGE;
    let mut chosen: Option<Vec<String>> = match r.model.working_on() {
        // (None ticked on a large line: the routes before, until a tick.)
        Some(_) if none_ticked && large => Some(Vec::new()),
        Some(s) => Some(s.iter().cloned().collect()),
        None if none_ticked => Some(Vec::new()),
        None => None,
    };
    if crate::tick_list::tick_list(ui, "working-on", &items, &mut chosen, 220.0) {
        let none = chosen.as_ref().is_some_and(Vec::is_empty);
        ui.ctx().data_mut(|d| d.insert_temp(none_id, none));
        let before = r.model.work_routes.clone();
        // None ticked is a step to the next tick, not a choice of every
        // route: on a large line it is not calculated whole for it.
        if !(none && large) {
            r.model
                .set_work_routes(chosen.unwrap_or_default().into_iter().collect());
        }
        if r.model.work_routes != before {
            if let Some(id) = r.model.work_routes.first() {
                r.profile.show = Some(crate::profile::Show::Route(id.clone()));
            }
            r.clearances.stale = true;
            r.refresh_views();
        }
    }
    let mut hide = r.model.hide_other_routes;
    if ui
        .checkbox(&mut hide, "Hide the other routes")
        .on_hover_text(
            "The routes not ticked are not drawn in the 3D view and the plan (else faded); \
             their wires are still read by the checks that need what is near",
        )
        .changed()
    {
        r.model.hide_other_routes = hide;
        r.refresh_views();
    }
    let mut words = crate::model::left_out_words(&r.model);
    if large && ui.ctx().data(|d| d.get_temp::<bool>(none_id)) == Some(true) {
        words = format!("None ticked: until you tick a route, as before. {words}");
    }
    ui.label(egui::RichText::new(words).small().weak());
}

/// View › Editable routes: the routes this user edits (a working set:
/// towers shared with the others change only as long as those stay
/// connected, and mark them out of date) and the routes out of date.
fn working_set_menu(ui: &mut egui::Ui, r: &mut Ready) {
    ui.label(
        egui::RichText::new(
            "A tower shared with a route you do not tick changes only as long as that \
             route stays connected; its results are then marked out of date. Every route \
             ticked or none: as without a working set",
        )
        .small()
        .weak(),
    );
    let all: Vec<String> = r.model.line.routes.iter().map(|x| x.id.clone()).collect();
    let current = r.model.working_set();
    let mut every = current.is_none();
    if ui
        .checkbox(&mut every, "Every route (no working set)")
        .changed()
        && every
        && let Err(e) = r.model.set_working_set(None)
    {
        r.status = Some((e.to_string(), true));
    }
    let mut chosen = current.clone().unwrap_or_default();
    let mut changed = false;
    for id in &all {
        let mut on = current.as_ref().is_none_or(|w| w.contains(id));
        if ui.checkbox(&mut on, id).changed() {
            if current.is_none() {
                chosen = all.iter().cloned().collect();
            }
            if on {
                chosen.insert(id.clone());
            } else {
                chosen.remove(id);
            }
            changed = true;
        }
    }
    if changed {
        let set = (!chosen.is_empty()).then_some(chosen);
        if let Err(e) = r.model.set_working_set(set) {
            r.status = Some((e.to_string(), true));
        }
    }
    let stale = r.model.stale_routes();
    if !stale.is_empty() {
        ui.separator();
        ui.label(egui::RichText::new("Results out of date").strong());
        for (route, s) in &stale {
            let last = s.notices.last();
            let text = match last {
                Some(n) => format!(
                    "Route {route}: {} change(s) since log entry {} — last: {} by {} (entry {})",
                    s.count, s.since, n.what, n.user, n.seq
                ),
                None => format!("Route {route}: {} change(s)", s.count),
            };
            ui.label(
                egui::RichText::new(text)
                    .small()
                    .color(ui.visuals().warn_fg_color),
            );
            if ui
                .button(format!("Mark route {route} up to date"))
                .on_hover_text("After checking it again: the mark and its notices go")
                .clicked()
                && let Err(e) = r.model.clear_stale(route)
            {
                r.status = Some((e.to_string(), true));
            }
        }
    }
}
