// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! File › Import › **Another project into this one…** (decided
//! 2026-10-25): another program's file read as a project (a project
//! plugin), then brought into the project open — into the project line
//! you work on, or a new project line made from it; each of its routes
//! said to be one of the project's or new; what appears twice listed, each
//! settled (keep the project's, take the imported one, keep both); the
//! towers in both listed, one line each, opened to their sets, each set
//! of the import settled (add or leave out; at another place than the
//! project's: keep the project's, take the imported one, or add it under
//! a new number); then its library files and its line written
//! ([`ohl_io::import_into`]).

use std::collections::BTreeMap;
use std::path::PathBuf;

use eframe::egui;
use ohl_io::import_into::{ImportMode, ImportOptions, ImportPlan, Resolution, SetState, Twice};
use ohl_io::projects::ImportedProject;

use crate::app::Ready;

/// The window's section of the manual.
pub const HELP: (&str, &str) = ("user-guide/import-export", "into-an-existing-project");

/// The window's state.
#[derive(Default)]
pub struct ImportInto {
    /// Shown.
    pub open: bool,
    /// The file to read.
    file: Option<PathBuf>,
    /// Format id (empty: from the extension).
    format: String,
    /// Options, `KEY=VALUE` separated by commas.
    options: String,
    /// Library files the export lacks, added (kind from the extension).
    libraries: Vec<PathBuf>,
    /// Clip the sections in at their stringing condition.
    clip_in: bool,
    /// The project read.
    read: Option<Box<ImportedProject>>,
    /// Into a new project line made from the one you work on.
    into_new: bool,
    /// Its name.
    new_name: String,
    /// The routes, the tolerance and the choices.
    how: ImportOptions,
    /// The plan, and the line and libraries revision it was made for.
    plan: Option<(Result<ImportPlan, String>, (u64, u64))>,
    /// Asked to make the plan again.
    stale: bool,
    /// What went wrong, or was done.
    status: Option<(String, bool)>,
}

impl ImportInto {
    /// Opens the window (a new import).
    pub fn show(&mut self) {
        *self = Self {
            open: true,
            how: ImportOptions {
                tolerance: ohl_io::import_into::DEFAULT_TOLERANCE,
                ..Default::default()
            },
            ..Self::default()
        };
    }
}

/// The library files of the project line open, of the kinds `kinds`.
fn project_libraries(model: &crate::model::Model, kinds: &[&str]) -> Vec<(String, String, String)> {
    let Some(s) = model.session() else {
        return Vec::new();
    };
    kinds
        .iter()
        .flat_map(|k| {
            s.library_files(k)
                .unwrap_or_default()
                .into_iter()
                .map(move |(n, t)| ((*k).to_owned(), n, t))
        })
        .collect()
}

/// The window.
pub fn window(ctx: &egui::Context, r: &mut Ready, plugins: &mut crate::plugins::Plugins) {
    let w = &mut r.import_into;
    if !w.open {
        return;
    }
    plugins.want_formats();
    if let Some(read) = plugins.project_read.take() {
        match read {
            Ok(p) => {
                w.new_name = format!(
                    "import {}",
                    w.file
                        .as_ref()
                        .and_then(|f| f.file_stem())
                        .map_or(String::new(), |s| s.to_string_lossy().into_owned())
                );
                w.read = Some(p);
                w.stale = true;
                w.status = None;
            }
            Err(e) => w.status = Some((e, true)),
        }
    }
    // The plan, again when asked or when the project changed.
    let stamp = (r.model.line_version, r.model.revisions.libraries);
    if let Some(p) = &w.read
        && (w.stale || w.plan.as_ref().is_none_or(|(_, s)| *s != stamp))
    {
        // The project's types, insulators and wires too: its towers are
        // compared as they are in effect, its cables by id.
        let mut kinds: Vec<&str> = p.libraries.iter().map(|(k, ..)| k.as_str()).collect();
        kinds.extend(["structures", "insulators", "cables"]);
        kinds.sort_unstable();
        kinds.dedup();
        let libs = project_libraries(&r.model, &kinds);
        // The line as stored (typed structures not merged with their
        // types), as it is written back.
        let stored = r
            .model
            .session()
            .map_or_else(|| ohl_line::Line::clone(&r.model.line), |s| s.export());
        w.plan = Some((ohl_io::import_into::plan(&stored, &libs, p, &w.how), stamp));
        w.stale = false;
    }
    let formats: Vec<crate::plugins::FormatInfo> = plugins
        .formats
        .as_ref()
        .map(|f| f.projects.clone())
        .unwrap_or_default();
    let current = r.model.project_line();
    let routes: Vec<String> = r.model.line.routes.iter().map(|x| x.id.clone()).collect();
    let editable = r.model.can_edit();
    let mut open = true;
    let mut go = false;
    crate::menu::window("Import another project into this one")
        .id(egui::Id::new("import-into-project"))
        .open(&mut open)
        .default_width(760.0)
        .vscroll(false)
        .show(ctx, |ui| {
            crate::help::guide_button(ui, "Import another project into this one", HELP);
            // The window fits the screen: what is to settle scrolls, the
            // Import button stays below it (room kept for it, the summary
            // and the status).
            let body = (ctx.content_rect().bottom() - ui.cursor().top() - 140.0).max(120.0);
            egui::ScrollArea::vertical()
                .id_salt("import-into-body")
                .max_height(body)
                .auto_shrink([false, true])
                .show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "Another program's file (a project plugin reads it) brought into this \
                     project: you say how, which branch it goes into and whether its \
                     routes are this project's, and settle what appears in both. Nothing is \
                     changed until Import.",
                )
                .small()
                .weak(),
            );
            if let Err(why) = &editable {
                crate::menu::error_label(ui, format!("read-only: {why}"));
            }
            // 1. How.
            ui.separator();
            ui.label(egui::RichText::new("1. How").strong());
            for m in ImportMode::ALL {
                if ui
                    .radio_value(&mut w.how.mode, m, m.words())
                    .changed()
                {
                    w.stale = true;
                }
                ui.label(egui::RichText::new(m.sentence()).small().weak());
            }
            // 2. The file.
            ui.separator();
            ui.label(egui::RichText::new("2. The file").strong());
            if formats.is_empty() {
                crate::menu::error_label(
                    ui,
                    "No project format: install a project plugin (File › Plugins › Plugin manager).",
                );
            }
            ui.horizontal(|ui| {
                if ui.button("Choose the file…").clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_file()
                {
                    w.file = Some(p);
                    w.read = None;
                    w.plan = None;
                }
                ui.label(
                    w.file
                        .as_ref()
                        .map_or("no file".into(), |p| p.display().to_string()),
                );
            });
            ui.horizontal(|ui| {
                ui.label("format");
                egui::ComboBox::from_id_salt("import-into-format")
                    .selected_text(if w.format.is_empty() {
                        "from the extension"
                    } else {
                        w.format.as_str()
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut w.format, String::new(), "from the extension");
                        for f in &formats {
                            ui.selectable_value(&mut w.format, f.id.clone(), &f.id)
                                .on_hover_text(format!(
                                    "(.{}) {} — {}",
                                    f.extension, f.description, f.origin
                                ));
                        }
                    });
                ui.label("options");
                ui.add(
                    egui::TextEdit::singleline(&mut w.options)
                        .hint_text("KEY=VALUE, …")
                        .desired_width(200.0),
                );
            });
            ui.checkbox(
                &mut w.clip_in,
                "Clip the sections in at their stringing condition",
            );
            if crate::files::library_files_ui(ui, &mut w.libraries) && w.read.is_some() {
                w.status = Some((
                    "Library files changed: read the file again to bring them in.".into(),
                    false,
                ));
            }
            ui.horizontal(|ui| {
                if plugins.reading_project {
                    ui.spinner();
                    ui.label("reading…");
                } else if ui
                    .add_enabled(w.file.is_some(), egui::Button::new("Read the file"))
                    .clicked()
                    && let Some(file) = &w.file
                {
                    match ohl_io::parse_options(&w.options) {
                        Ok(options) => plugins.read_project(crate::plugins::ProjectRead {
                            path: file.clone(),
                            format: (!w.format.is_empty()).then(|| w.format.clone()),
                            options,
                            libraries: w.libraries.clone(),
                            clip_in: w.clip_in,
                        }),
                        Err(e) => w.status = Some((e, true)),
                    }
                }
            });
            let Some(read) = &w.read else {
                return;
            };
            ui.label(format!(
                "Read: {} structures, {} sections, {} jumpers, {} routes, {} library files.",
                read.line.structures.len(),
                read.line.sections.len(),
                read.line.jumpers.len(),
                read.line.routes.len(),
                read.libraries.len()
            ));

            // 3. Where it goes.
            ui.separator();
            ui.label(egui::RichText::new("3. Into which branch?").strong());
            ui.radio_value(
                &mut w.into_new,
                false,
                format!("{current} (the line you work on; one change, undoable)"),
            );
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut w.into_new,
                    true,
                    format!("a new branch made from {current}:"),
                )
                .on_hover_text(
                    "To look at it apart first; Versions › This branch › Bring in changes takes it into another \
                     line later",
                );
                ui.add_enabled(
                    w.into_new,
                    egui::TextEdit::singleline(&mut w.new_name).desired_width(220.0),
                );
            });

            // 4. The routes.
            ui.separator();
            ui.label(egui::RichText::new("4. Its routes").strong());
            // Not chosen: as the plan made it.
            let made = match &w.plan {
                Some((Ok(p), _)) => p.routes.clone(),
                _ => BTreeMap::new(),
            };
            for ir in &read.line.routes {
                let now = match w.how.routes.get(&ir.id) {
                    Some(x) => x.clone(),
                    None => made
                        .get(&ir.id)
                        .cloned()
                        .unwrap_or_else(|| routes.contains(&ir.id).then(|| ir.id.clone())),
                };
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}{}",
                        ir.id,
                        if ir.name.is_empty() || ir.name == ir.id {
                            String::new()
                        } else {
                            format!(" ({})", ir.name)
                        }
                    ));
                    ui.label("is");
                    let rows = r.model.object_rows(crate::object_list::Kind::Routes);
                    let how = crate::object_list::Choose {
                        current: Some(now.as_deref().unwrap_or("")),
                        first: &[("", "a new route")],
                        ..Default::default()
                    };
                    let text = match &now {
                        Some(e) => format!("this project's route {e}"),
                        None => "a new route".into(),
                    };
                    let id = ("import-into-route", &ir.id);
                    let (picked, _) =
                        crate::object_list::combo(ui, id, &rows, text, None, how);
                    if let Some(v) = picked {
                        w.how
                            .routes
                            .insert(ir.id.clone(), (!v.is_empty()).then_some(v));
                        w.stale = true;
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label("Alignment points and structures nearer than");
                if ui
                    .add(
                        egui::DragValue::new(&mut w.how.tolerance)
                            .range(0.01..=50.0)
                            .speed(0.05)
                            .suffix(" m"),
                    )
                    .changed()
                {
                    w.stale = true;
                }
                ui.label("in plan are the same place.");
            });

            let Some((plan, _)) = &w.plan else {
                return;
            };
            let plan = match plan {
                Ok(p) => p,
                Err(e) => {
                    crate::menu::error_label(ui, e.as_str());
                    return;
                }
            };
            let words = |m: &BTreeMap<&'static str, usize>| -> String {
                if m.is_empty() {
                    return "nothing".into();
                }
                m.iter()
                    .map(|(k, n)| format!("{n} {k}{}", if *n == 1 { "" } else { "s" }))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            // 5. What the import removes (Replace).
            if plan.mode == ImportMode::Replace {
                ui.separator();
                ui.label(egui::RichText::new("5. What the import removes").strong());
                removals(ui, plan, &mut w.how, &mut w.stale);
            }
            // 6. What appears twice.
            ui.separator();
            ui.label(egui::RichText::new("6. What appears in both").strong());
            ui.label(format!("Added: {}.", words(&plan.added)));
            ui.label(format!(
                "The same in both (left as they are): {}.",
                words(&plan.identical)
            ));
            if !plan.missing_types.is_empty() {
                crate::menu::error_label(
                    ui,
                    format!(
                        "After the import these structures' types are in no structure type \
                         file of the project: {}",
                        plan.missing_types
                            .iter()
                            .map(|(s, t)| format!("{s} ({t})"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
            }
            if !plan.shared.is_empty() {
                towers(ui, plan, &mut w.how, &mut w.stale);
            }
            if plan.duplicates.is_empty() {
                ui.label("Nothing appears in both with other values.");
            } else {
                ui.horizontal(|ui| {
                    ui.label("All:");
                    for res in Resolution::ALL {
                        if ui.button(res.words()).clicked() {
                            for d in plan.duplicates.iter().filter(|d| d.choices().contains(&res)) {
                                w.how.choices.insert(d.key.clone(), res);
                            }
                            w.stale = true;
                        }
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("import-into-duplicates")
                    .max_height(260.0)
                    .show(ui, |ui| {
                        egui::Grid::new("import-into-duplicates-grid")
                            .striped(true)
                            .num_columns(5)
                            .spacing([10.0, 4.0])
                            .show(ui, |ui| {
                                for h in ["", "this project's", "imported", "what differs", ""] {
                                    ui.strong(h);
                                }
                                ui.end_row();
                                for d in &plan.duplicates {
                                    ui.label(d.kind);
                                    ui.label(&d.existing);
                                    ui.label(match d.twice {
                                        Twice::SameId => d.imported.clone(),
                                        Twice::SamePlace => {
                                            format!("{} (at the same place)", d.imported)
                                        }
                                    });
                                    ui.label(d.differences.join(", "));
                                    egui::ComboBox::from_id_salt(("import-into-choice", &d.key))
                                        .selected_text(d.resolution.words())
                                        .show_ui(ui, |ui| {
                                            for &res in d.choices() {
                                                if ui
                                                    .selectable_label(
                                                        d.resolution == res,
                                                        res.words(),
                                                    )
                                                    .clicked()
                                                {
                                                    w.how.choices.insert(d.key.clone(), res);
                                                    w.stale = true;
                                                }
                                            }
                                        });
                                    ui.end_row();
                                }
                            });
                    });
            }
            // What is not on the safe side: in sight, not folded away.
            let (red, notes): (Vec<&String>, Vec<&String>) =
                (plan.notes.iter()).partition(|n| ohl_document::is_warning(n));
            crate::field_common::notes_ui(ui, "import-into-red", red.into_iter());
            if !plan.renamed.is_empty() || !notes.is_empty() {
                egui::CollapsingHeader::new(format!(
                    "Ids given to imported objects ({}) and notes ({})",
                    plan.renamed.len(),
                    notes.len()
                ))
                .id_salt("import-into-notes")
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("import-into-notes-scroll")
                        .max_height(160.0)
                        .show(ui, |ui| {
                            for (k, from, to) in &plan.renamed {
                                ui.label(
                                    egui::RichText::new(format!("{k} {from} is now {to}")).small(),
                                );
                            }
                            for n in notes {
                                ui.label(egui::RichText::new(n).small());
                            }
                        });
                });
            }
                });
            // Always in sight: what the import does, Import, the status.
            ui.separator();
            let ready = match &w.plan {
                Some((Ok(p), _)) => {
                    ui.label(summary(p));
                    true
                }
                _ => false,
            };
            ui.horizontal(|ui| {
                go = ui
                    .add_enabled(
                        ready
                            && editable.is_ok()
                            && !(w.into_new && w.new_name.trim().is_empty()),
                        egui::Button::new("Import"),
                    )
                    .clicked();
                if ui.button("Cancel").clicked() {
                    w.open = false;
                }
            });
            if let Some((t, e)) = &w.status {
                crate::menu::message(ui, t.as_str(), e.then_some(ui.visuals().error_fg_color));
            }
        });
    if !open {
        r.import_into.open = false;
    }
    if go {
        let result = apply(r);
        r.import_into.status = Some(match &result {
            Ok(m) => (m.clone(), false),
            Err(e) => (e.clone(), true),
        });
        if result.is_ok() {
            r.import_into.open = false;
            r.status = Some((r.import_into.status.clone().unwrap().0, false));
        }
    }
}

/// One line on what the import does (below the scroll area, beside
/// Import).
fn summary(p: &ImportPlan) -> String {
    let n = |m: &BTreeMap<&'static str, usize>| m.values().sum::<usize>();
    let removed = p.removed.iter().filter(|r| !r.keep).count();
    let taken = p
        .duplicates
        .iter()
        .filter(|d| d.resolution == Resolution::TakeImported)
        .count()
        + p.shared
            .iter()
            .filter(|t| t.resolution == Resolution::TakeImported)
            .count();
    format!(
        "{}: {} added, {} taken from the import, {} removed, {} structures in both, {} the same.",
        match p.mode {
            ImportMode::Replace => "Replace",
            ImportMode::Add => "Add",
        },
        n(&p.added),
        taken,
        removed,
        p.shared.len(),
        n(&p.identical)
    )
}

/// What the import removes (Replace): the project's structures, sections
/// and jumpers in the stretch it covers that it has not, each removed or
/// kept (one at a removed structure goes with it).
fn removals(ui: &mut egui::Ui, plan: &ImportPlan, how: &mut ImportOptions, stale: &mut bool) {
    if plan.removed.is_empty() {
        ui.label("Nothing: the import covers no stretch of this line without its objects.");
        return;
    }
    ui.label(
        egui::RichText::new(
            "This project's objects between the import's structures that the import has not; the \
             line outside that stretch stays.",
        )
        .small()
        .weak(),
    );
    egui::Grid::new("import-into-removed-grid")
        .striped(true)
        .num_columns(4)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for h in ["", "this project's", "why", ""] {
                ui.strong(h);
            }
            ui.end_row();
            for r in &plan.removed {
                ui.label(r.kind);
                ui.label(&r.id);
                ui.label(&r.why);
                if r.fixed {
                    ui.label("removed with it");
                } else {
                    let mut keep = r.keep;
                    egui::ComboBox::from_id_salt(("import-into-remove", &r.key))
                        .selected_text(if keep { "keep" } else { "remove" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut keep, false, "remove");
                            ui.selectable_value(&mut keep, true, "keep");
                        });
                    if keep != r.keep {
                        if keep {
                            how.kept.insert(r.key.clone());
                        } else {
                            how.kept.remove(&r.key);
                        }
                        *stale = true;
                    }
                }
                ui.end_row();
            }
        });
}

/// The towers in both: one line each with its choice (this project's
/// tower or the imported one), opened to their sets side by side (the
/// project's and the imported wire point, world, m; how far apart), each
/// set of the import with its choices when the project's tower is kept.
fn towers(ui: &mut egui::Ui, plan: &ImportPlan, how: &mut ImportOptions, stale: &mut bool) {
    ui.label(
        egui::RichText::new(format!(
            "Structures in both ({}): kept once — this project's (its id, position, orientation and \
             type; the import's sets settled one by one) or the imported one (this project's \
             sets it lacks kept where what stays hangs on them).",
            plan.shared.len()
        ))
        .strong(),
    );
    let at = |p: Option<[f64; 3]>| {
        p.map_or("—".to_owned(), |p| {
            format!("{:.2}, {:.2}, {:.2}", p[0], p[1], p[2])
        })
    };
    egui::ScrollArea::vertical()
        .id_salt("import-into-towers")
        .max_height(260.0)
        .show(ui, |ui| {
            for t in &plan.shared {
                let taken = t.resolution == Resolution::TakeImported;
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt(("import-into-tower-choice", &t.key))
                        .selected_text(t.resolution.words())
                        .show_ui(ui, |ui| {
                            for res in [Resolution::KeepExisting, Resolution::TakeImported] {
                                if ui
                                    .selectable_label(t.resolution == res, res.words())
                                    .clicked()
                                {
                                    how.choices.insert(t.key.clone(), res);
                                    *stale = true;
                                }
                            }
                        });
                    ui.label(&t.existing);
                });
                egui::CollapsingHeader::new(t.summary())
                    .id_salt(("import-into-tower", &t.key))
                    .show(ui, |ui| {
                        egui::Grid::new(("import-into-sets", &t.key))
                            .striped(true)
                            .num_columns(5)
                            .spacing([10.0, 4.0])
                            .show(ui, |ui| {
                                for h in ["set", "this project's", "imported", "apart", ""] {
                                    ui.strong(h);
                                }
                                ui.end_row();
                                for s in &t.sets {
                                    ui.label(s.set.to_string());
                                    ui.label(at(s.existing));
                                    ui.label(at(s.imported));
                                    ui.label(
                                        s.distance().map_or(String::new(), |d| format!("{d:.2} m")),
                                    );
                                    match (s.state, s.choice) {
                                        (SetState::OnlyExisting, _) if taken => {
                                            ui.label(if s.kept_for.is_empty() {
                                                "this project's only: gone".to_owned()
                                            } else {
                                                format!(
                                                    "this project's only: kept for {}",
                                                    s.kept_for.join(", ")
                                                )
                                            });
                                        }
                                        (_, None) if taken => {
                                            ui.label("the imported one");
                                        }
                                        (SetState::OnlyExisting, _) => {
                                            ui.label("this project's only");
                                        }
                                        (SetState::Same, _) => {
                                            ui.label("the same attachment");
                                        }
                                        (_, Some(now)) => {
                                            let text = match s.new_set {
                                                Some(n) => format!("{} ({n})", now.words()),
                                                None => now.words().to_owned(),
                                            };
                                            egui::ComboBox::from_id_salt((
                                                "import-into-set",
                                                &s.key,
                                            ))
                                            .selected_text(text)
                                            .show_ui(
                                                ui,
                                                |ui| {
                                                    for &c in s.choices() {
                                                        if ui
                                                            .selectable_label(now == c, c.words())
                                                            .clicked()
                                                        {
                                                            how.sets.insert(s.key.clone(), c);
                                                            *stale = true;
                                                        }
                                                    }
                                                },
                                            );
                                        }
                                        (_, None) => {
                                            ui.label("");
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            }
        });
}

/// Writes the import: the new project line first (when asked), then the
/// library files, then the merged line (one command).
fn apply(r: &mut Ready) -> Result<String, String> {
    let w = &r.import_into;
    let Some(Ok(plan)) = w.plan.as_ref().map(|(p, _)| p.clone()) else {
        return Err("nothing to import".into());
    };
    let file = w
        .file
        .as_ref()
        .and_then(|f| f.file_name())
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    if w.into_new {
        let name = w.new_name.trim().to_owned();
        let from = r.model.project_line();
        r.model
            .project_op(
                "branch",
                ohl_server::Op::CreateLine {
                    name: name.clone(),
                    from,
                },
            )
            .map_err(|e| e.to_string())?;
        r.switch_line(&name);
        if r.model.project_line() != name {
            return Err(format!("could not work on the new branch {name}"));
        }
    }
    for (kind, name, text) in &plan.libraries {
        r.model
            .project_op(
                "import",
                ohl_server::Op::PutLibrary {
                    kind: kind.clone(),
                    name: name.clone(),
                    text: text.clone(),
                },
            )
            .map_err(|e| format!("library {kind}/{name}: {e}"))?;
    }
    // The line's types, wires… read again with the files written.
    if !plan.libraries.is_empty() {
        r.model
            .refresh_project_libraries()
            .map_err(|e| format!("the library files written, not read again: {e}"))?;
    }
    // Nothing new in the line (all of it the project's already): no
    // change to make.
    let unchanged = r.model.session().is_some_and(|s| s.export() == plan.line);
    let done = unchanged
        || r.perform(crate::edit::Action::Command {
            what: format!("imported {file} into {}", r.model.project_line()),
            command: ohl_session::Command::ReplaceLine {
                line: Box::new(plan.line.clone()),
            },
        });
    if !done {
        return Err("the line was not changed (see the status bar)".into());
    }
    Ok(format!(
        "imported {file} into {}: {} settled, {} library files written",
        r.model.project_line(),
        plan.duplicates.len(),
        plan.libraries.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn harness(name: &str) -> Harness<'static, App> {
        let model = crate::tests::synthetic_project(name);
        let mut h = Harness::builder()
            .with_size(egui::vec2(1500.0, 950.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        h
    }

    /// The first section's stringing tension in the line.
    fn tension(r: &Ready) -> f64 {
        match r.model.line.sections[0].stringing {
            ohl_line::Stringing::Tension {
                horizontal_tension, ..
            } => horizontal_tension,
            _ => panic!("the example strings in tension"),
        }
    }

    /// The import (as a project plugin gives it) with its first section
    /// strung 1 kN harder, added (Add); the choice for it given, if any.
    fn read_harder(r: &mut Ready, choice: Option<Resolution>) -> (String, f64) {
        let mut line = r.model.session().unwrap().export();
        let id = line.sections[0].id.clone();
        let before = tension(r);
        line.sections[0].stringing = ohl_line::Stringing::Tension {
            condition: ohl_line::StrungAt::Initial,
            horizontal_tension: before + 1000.0,
            temperature: 15.0,
        };
        r.import_into.show();
        r.import_into.how.mode = ImportMode::Add;
        r.import_into.file = Some(PathBuf::from("other.xml"));
        r.import_into.read = Some(Box::new(ImportedProject {
            line,
            libraries: Vec::new(),
            notes: Vec::new(),
        }));
        if let Some(c) = choice {
            r.import_into.how.choices.insert(format!("section:{id}"), c);
        }
        r.import_into.stale = true;
        (id, before)
    }

    /// The import read (the plugins' formats load meanwhile, a spinner:
    /// steps, not runs): the same line with its first section strung
    /// harder. The window lists it as appearing in both, kept as the
    /// project's by default; "take the imported one" for all and Import:
    /// the section changed, one change, undone at once.
    #[test]
    fn a_section_in_both_is_taken_from_the_import() {
        let mut h = harness("import-into");
        let (_, before) = read_harder(h.state_mut().ready().unwrap(), None);
        h.run_steps(6);
        let plan = |h: &mut Harness<'static, App>| {
            let r = h.state_mut().ready().unwrap();
            r.import_into.plan.as_ref().unwrap().0.clone().unwrap()
        };
        let p = plan(&mut h);
        assert_eq!(p.duplicates.len(), 1, "{:?}", p.duplicates);
        assert_eq!(p.duplicates[0].differences, ["stringing"]);
        h.get_by_label("take the imported one").scroll_to_me();
        h.run_steps(2);
        h.get_by_label("take the imported one").click();
        h.run_steps(6);
        assert_eq!(
            plan(&mut h).duplicates[0].resolution,
            Resolution::TakeImported
        );
        h.get_by_label("Import").click();
        h.run_steps(6);
        let r = h.state_mut().ready().unwrap();
        assert!(!r.import_into.open, "{:?}", r.import_into.status);
        assert!((tension(r) - before - 1000.0).abs() < 1e-9);
        r.model.undo().unwrap();
        assert!((tension(r) - before).abs() < 1e-9);
    }

    /// Into a new project line made from the one worked on: the line is
    /// made, worked on, and holds the import; the line left is unchanged.
    #[test]
    fn into_a_new_project_line() {
        let mut h = harness("import-into-new");
        let (before_line, before) = {
            let r = h.state_mut().ready().unwrap();
            let line = r.model.project_line();
            let (_, t) = read_harder(r, Some(Resolution::TakeImported));
            r.import_into.into_new = true;
            r.import_into.new_name = "imported".into();
            (line, t)
        };
        // The window grows to its height over some frames (its rows
        // with the new line's name, the user guide button above them).
        h.run_steps(12);
        h.get_by_label("Import").click();
        h.run_steps(6);
        let r = h.state_mut().ready().unwrap();
        assert_eq!(
            r.model.project_line(),
            "imported",
            "{:?}",
            r.import_into.status
        );
        assert!((tension(r) - before - 1000.0).abs() < 1e-9);
        r.switch_line(&before_line);
        assert!((tension(r) - before).abs() < 1e-9);
    }

    /// A tower in both: the import's T3 holds a set the project's has not
    /// (a wire point fixed to it, set 9). The window lists the tower in
    /// one line, opened to its sets side by side (three the same), set 9
    /// to be added by default; Import
    /// adds it to the project's T3 (its own wire point), nothing else
    /// changing.
    #[test]
    fn a_tower_in_both_lists_its_sets() {
        let mut h = harness("import-into-tower");
        {
            let r = h.state_mut().ready().unwrap();
            let mut line = r.model.session().unwrap().export();
            let t3 = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
            let mut w = t3.wires[0].clone();
            w.label = "W9".into();
            w.set = Some(9);
            w.position[2] += 3.0;
            t3.wires.push(w);
            r.import_into.show();
            r.import_into.how.mode = ImportMode::Add;
            r.import_into.file = Some(PathBuf::from("branch.xml"));
            r.import_into.read = Some(Box::new(ImportedProject {
                line,
                libraries: Vec::new(),
                notes: Vec::new(),
            }));
            r.import_into.stale = true;
        }
        h.run_steps(6);
        {
            let r = h.state_mut().ready().unwrap();
            let p = r.import_into.plan.as_ref().unwrap().0.clone().unwrap();
            assert!(p.duplicates.is_empty(), "{:?}", p.duplicates);
            assert_eq!(p.shared.len(), 1);
            assert_eq!(p.shared[0].existing, "T3");
        }
        let header = "T3: 3 sets in the project's, 4 in the imported";
        h.get_by_label_contains(header).scroll_to_me();
        h.run_steps(2);
        h.get_by_label_contains(header).click();
        h.run_steps(6);
        h.get_by_label("9");
        assert_eq!(h.get_all_by_label("the same attachment").count(), 3);
        {
            let r = h.state_mut().ready().unwrap();
            let p = r.import_into.plan.as_ref().unwrap().0.clone().unwrap();
            let s9 = p.shared[0].sets.iter().find(|s| s.set == 9).unwrap();
            assert_eq!(s9.choice, Some(ohl_io::import_into::SetChoice::Add));
        }
        h.get_by_label("Import").click();
        h.run_steps(6);
        let r = h.state_mut().ready().unwrap();
        assert!(!r.import_into.open, "{:?}", r.import_into.status);
        let t3 = r.model.session().unwrap().export();
        let t3 = t3.structure("T3").unwrap();
        assert_eq!(t3.wire_at_set(9).unwrap().label, "W9");
        assert_eq!(t3.wires.len(), 4);
    }

    /// A small screen (1280 × 720) and many things in both: forty free
    /// alignment points of the project a metre higher in the import, the
    /// first section strung harder, every tower's wires lower. What is to
    /// settle scrolls; Import stays on screen. The mode is the first
    /// choice: Add keeps the project's, Replace (the default) takes the
    /// imported ones; Import in Replace mode takes them, one change.
    #[test]
    fn the_window_fits_a_small_screen() {
        let model = crate::tests::synthetic_project_with("import-into-small", |l| {
            for k in 0..40 {
                l.alignment_points.push(ohl_line::AlignmentPoint::free(
                    &format!("F{k}"),
                    [5000.0 + 10.0 * k as f64, 0.0, 500.0],
                ));
            }
        });
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 720.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        {
            let r = h.state_mut().ready().unwrap();
            let (_, _) = read_harder(r, None);
            r.import_into.how.mode = ImportMode::Replace;
            let read = r.import_into.read.as_mut().unwrap();
            for p in &mut read.line.alignment_points {
                if p.id.starts_with('F') {
                    p.position[2] += 1.0;
                }
            }
            for s in &mut read.line.structures {
                for w in &mut s.wires {
                    w.position[2] -= 0.2;
                }
            }
        }
        h.run_steps(6);
        let plan = |h: &mut Harness<'static, App>| {
            let r = h.state_mut().ready().unwrap();
            r.import_into.plan.as_ref().unwrap().0.clone().unwrap()
        };
        let p = plan(&mut h);
        assert_eq!(p.mode, ImportMode::Replace);
        assert!(p.duplicates.len() > 40, "{}", p.duplicates.len());
        assert!(
            p.duplicates
                .iter()
                .all(|d| d.resolution == Resolution::TakeImported)
        );
        // Add: the project's kept.
        h.get_by_label(ImportMode::Add.words()).click();
        h.run_steps(6);
        let p = plan(&mut h);
        assert_eq!(p.mode, ImportMode::Add);
        assert!(
            p.duplicates
                .iter()
                .all(|d| d.resolution == Resolution::KeepExisting)
        );
        h.get_by_label(ImportMode::Replace.words()).click();
        h.run_steps(6);
        assert_eq!(plan(&mut h).mode, ImportMode::Replace);
        let import = h.get_by_label("Import").rect();
        assert!(
            import.min.y >= 0.0 && import.max.y <= 720.0 && import.max.x <= 1280.0,
            "{import:?}"
        );
        h.get_by_label("Import").click();
        h.run_steps(6);
        let r = h.state_mut().ready().unwrap();
        assert!(!r.import_into.open, "{:?}", r.import_into.status);
        let line = r.model.session().unwrap().export();
        assert_eq!(line.alignment_point("F0").unwrap().position[2], 501.0);
        r.model.undo().unwrap();
        let line = r.model.session().unwrap().export();
        assert_eq!(line.alignment_point("F0").unwrap().position[2], 500.0);
    }
}
