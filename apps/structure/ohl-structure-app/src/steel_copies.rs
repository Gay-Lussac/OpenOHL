// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Design › Cross-sections & materials › Cross-section library › **Same
//! profiles in another steel** (2026-12-25; built, in active development,
//! not approved yet): the cross-sections ticked in the list below, or a
//! whole file, copied into another steel of the library
//! ([`ohl_structure_edit::section_steel`]), written into one file as one
//! step of the undo.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use eframe::egui;
use ohl_sections::SectionLibrary;
use ohl_structure_edit::section_steel::{self as steel, Entry, Plan, Source};
use ohl_ui::tool_window::{self, Keys, Pressed};

use crate::app::{StructureApp, error_label};
use crate::section_editor::{LibraryFile, file_name, write};

/// Its section of the manual.
pub const GUIDE: (&str, &str) = (
    "user-guide/section-library",
    "the-same-profiles-in-another-steel",
);

/// The form's state, while it is open.
#[derive(Debug, Clone, Default)]
pub struct SteelCopies {
    /// The steel chosen (empty: none yet).
    pub steel: String,
    /// The cross-sections ticked, by id.
    pub ticked: BTreeSet<String>,
    /// Up to which thickness a material is given, as typed (mm), of those
    /// whose id does not say it.
    pub typed: BTreeMap<String, String>,
}

impl SteelCopies {
    /// The materials of the steel chosen, each with its range.
    pub fn entries(&self, lib: &SectionLibrary) -> Vec<Entry> {
        let all = steel::steels(lib);
        let typed = |m: &str| {
            let mm: f64 = (self.typed.get(m)?.trim().trim_end_matches("mm").trim())
                .parse()
                .ok()?;
            (mm > 0.0 && mm.is_finite()).then_some(mm / 1e3)
        };
        (all.get(&self.steel).into_iter().flatten())
            .map(|m| Entry {
                material: m.clone(),
                up_to: steel::up_to_in_id(m).or_else(|| typed(m)),
            })
            .collect()
    }

    /// What would be written: the ticked ones in the library's order.
    pub fn plan(&self, lib: &SectionLibrary) -> Plan {
        let picked: Vec<String> = (lib.sections.iter())
            .filter(|s| self.ticked.contains(&s.id))
            .map(|s| s.id.clone())
            .collect();
        steel::plan(lib, &picked, &self.steel, &self.entries(lib))
    }
}

impl StructureApp {
    /// The files the ticked cross-sections are in, and the file their
    /// copies go into.
    fn steel_target<'a>(
        &self,
        files: &'a [LibraryFile],
        plan: &Plan,
        to: &str,
    ) -> Option<(Vec<Source<'a>>, PathBuf)> {
        let of: BTreeSet<&str> = plan.copies.iter().map(|c| c.of.as_str()).collect();
        let mut sources = Vec::new();
        for f in files {
            let (Ok(lib), Some(doc)) = (&f.read, f.doc()) else {
                continue;
            };
            if lib.sections.iter().any(|s| of.contains(s.id.as_str())) {
                sources.push((f, doc));
            }
        }
        let at = self.section_library_at()?;
        let lib = &self.loads.sections;
        let own: BTreeSet<&str> = (lib.sections.iter())
            .filter(|s| of.contains(s.id.as_str()))
            .filter_map(|s| Some(lib.grade_key(s.material.as_deref()?)))
            .collect();
        let own = (own.len() == 1).then(|| own.first().copied()).flatten();
        let sources: Vec<Source> = (sources.into_iter())
            .map(|(f, doc)| Source {
                name: (f.path.file_name()).and_then(|n| n.to_str()).unwrap_or(""),
                text: &f.text,
                doc,
            })
            .collect();
        let into = match at.is_file() {
            // (One file is the library: nothing beside it is read.)
            true => at,
            false => at.join(steel::file_name(&sources, to, own)),
        };
        Some((sources, into))
    }

    /// The copies written into their file (one undo step): what was done,
    /// or why not.
    pub fn write_steel_copies(&mut self, ask: &SteelCopies) -> Result<String, String> {
        let at = self.section_library_at().ok_or("no structure open")?;
        let files = self.section_editor.files(&at);
        // (Read again, so that nothing written meanwhile is doubled.)
        let lib = match at.exists() {
            true => SectionLibrary::load(&at)?,
            false => SectionLibrary::default(),
        };
        let plan = ask.plan(&lib);
        if plan.copies.is_empty() {
            return Err("nothing to copy".into());
        }
        let (sources, into) = self
            .steel_target(&files, &plan, &ask.steel)
            .ok_or("no structure open")?;
        let before = match into.exists() {
            true => Some(
                std::fs::read_to_string(&into).map_err(|e| format!("{}: {e}", into.display()))?,
            ),
            false => None,
        };
        let after = steel::write(before.as_deref(), &sources, &plan.copies, &ask.steel)
            .map_err(|e| format!("{}: {e}", file_name(&into)))?;
        write(&into, &after)?;
        let n = plan.copies.len();
        let what = format!(
            "{n} {} in {}",
            if n == 1 {
                "cross-section"
            } else {
                "cross-sections"
            },
            ask.steel
        );
        self.library_edited(&what, &into, before, after);
        Ok(format!("{what} written into {}", file_name(&into)))
    }

    /// The form.
    pub(crate) fn steel_form(&mut self, ui: &mut egui::Ui, files: &[LibraryFile]) {
        let Some(mut ask) = self.section_editor.steel.take() else {
            return;
        };
        let lib = self.loads.sections.clone();
        // (A cross-section deleted or renamed meanwhile.)
        ask.ticked.retain(|id| lib.section(id).is_some());
        // (The tab scrolls sideways: texts are kept to the part seen.)
        let left = ui.max_rect().left();
        let seen = (ui.clip_rect().right() - left - 12.0).clamp(200.0, 900.0);
        ui.set_max_width(seen);
        ui.strong("Same profiles in another steel");
        tool_window::intro(
            ui,
            "Copies the cross-sections ticked in the list below into another steel of the \
             library, each with the entry of that steel for its thickness.",
            "The copies keep dimensions and values; their ids say the steel (L100x10-s235). A \
             profile thicker than every entry of the steel is refused and said, never given one \
             for thinner plates. They are written into one file beside the others, one step of \
             Edit > Undo. The cross-sections they are of, and the members, stay as they are.",
            "steel-copies",
            || crate::help::open_section(GUIDE.0, GUIDE.1),
        );
        egui::Grid::new("steel-copies")
            .num_columns(2)
            .show(ui, |ui| {
                tool_window::label(
                    ui,
                    "Steel",
                    "Of the materials below: those naming one grade are one steel, each for a \
                     range of thickness",
                );
                egui::ComboBox::from_id_salt("steel-copies-steel")
                    .selected_text(match ask.steel.as_str() {
                        "" => "choose",
                        s => s,
                    })
                    .show_ui(ui, |ui| {
                        for s in steel::steels(&lib).into_keys() {
                            ui.selectable_value(&mut ask.steel, s.clone(), s);
                        }
                    });
                ui.end_row();
                for e in ask.entries(&lib) {
                    let fy = (lib.material(&e.material))
                        .and_then(|m| m.yield_strength)
                        .map_or(String::new(), |y| format!(", fy {:.0} MPa", y / 1e6));
                    tool_window::label(
                        ui,
                        &e.material,
                        "Up to which thickness this entry's strength is given: read from the \
                         end of its id (-t16: up to 16 mm), else to be typed from the steel's \
                         table",
                    );
                    match steel::up_to_in_id(&e.material) {
                        Some(t) => {
                            ui.label(format!("up to {} mm{fy}", (t * 1e6).round() / 1e3));
                        }
                        None => {
                            ui.horizontal(|ui| {
                                ui.label("up to");
                                let v = ask.typed.entry(e.material.clone()).or_default();
                                ui.add(
                                    egui::TextEdit::singleline(v)
                                        .desired_width(50.0)
                                        .hint_text("40"),
                                );
                                ui.label(format!("mm{fy}"));
                            });
                        }
                    }
                    ui.end_row();
                }
                tool_window::label(
                    ui,
                    "Whole file",
                    "Ticks every cross-section of a file; the list below ticks one by one, or \
                     all the search finds",
                );
                ui.horizontal_wrapped(|ui| {
                    for f in files {
                        let Ok(l) = &f.read else { continue };
                        if l.sections.is_empty() {
                            continue;
                        }
                        let all = l.sections.iter().all(|s| ask.ticked.contains(&s.id));
                        let mut on = all;
                        if ui
                            .checkbox(
                                &mut on,
                                format!("{} ({})", file_name(&f.path), l.sections.len()),
                            )
                            .changed()
                        {
                            for s in &l.sections {
                                match on {
                                    true => ask.ticked.insert(s.id.clone()),
                                    false => ask.ticked.remove(&s.id),
                                };
                            }
                        }
                    }
                });
                ui.end_row();
            });
        let plan = match ask.steel.is_empty() {
            true => Plan::default(),
            false => ask.plan(&lib),
        };
        let why_not = match (ask.ticked.is_empty(), ask.steel.is_empty()) {
            (true, _) => "Tick the cross-sections to copy",
            (_, true) => "Choose the steel",
            _ => "None of those ticked can be copied: why is said above",
        };
        if plan.copies.is_empty() {
            ui.weak(format!("{} ticked. {why_not}.", ask.ticked.len()));
        } else if let Some((_, into)) = self.steel_target(files, &plan, &ask.steel) {
            let mut by: BTreeMap<&str, usize> = BTreeMap::new();
            for c in &plan.copies {
                *by.entry(&c.material).or_default() += 1;
            }
            let by: Vec<String> = by.iter().map(|(m, n)| format!("{n} in {m}")).collect();
            let (first, last) = (&plan.copies[0], &plan.copies[plan.copies.len() - 1]);
            let ids = match plan.copies.len() {
                1 => first.id.clone(),
                _ => format!("{} to {}", first.id, last.id),
            };
            ui.scope(|ui| {
                ui.set_max_width(seen);
                ui.label(format!(
                    "{} to write into {}: {ids} ({})",
                    plan.copies.len(),
                    file_name(&into),
                    by.join(", ")
                ));
            });
        }
        if !plan.refused.is_empty() {
            error_label(ui, format!("Not copied: {}", plan.refused.len()));
            egui::ScrollArea::vertical()
                .id_salt("steel-copies-refused")
                .max_height(100.0)
                .show(ui, |ui| {
                    ui.set_max_width(seen);
                    for (id, why) in &plan.refused {
                        ui.label(format!("{id}: {why}"));
                    }
                });
        }
        let pressed = tool_window::buttons(
            ui,
            "Write the copies",
            !plan.copies.is_empty(),
            Some(why_not),
            Keys::Escape,
        );
        // (Escape: with the tools' windows, `close_tool_window`.)
        let close = match pressed {
            Some(Pressed::Cancel) => true,
            Some(Pressed::Action) => {
                let done = self.write_steel_copies(&ask);
                let ok = done.is_ok();
                self.message = Some(match done {
                    Ok(m) => (m, false),
                    Err(e) => (e, true),
                });
                ok
            }
            None => false,
        };
        self.section_editor.steel = (!close).then_some(ask);
    }
}
