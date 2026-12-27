// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Equipment** (2026-12-27; ROADMAP O21, built, in active development, not
//! approved yet): what is fixed to the structure beside its strings — a
//! switch, an antenna, a platform, a cable end — in one table with the form of
//! the row picked. Every edit is written at once and is one undo step; the
//! loads are made in `ohl_loads::equipment`.

use std::collections::HashMap;

use eframe::egui;
use ohl_structure_edit::equipment::{self as edit, EQUIPMENT_FIELDS};
use ohl_structure_edit::{StructureFile, equipment_lacks};
use ohl_structures::{Equipment, StructureType};

use crate::app::StructureApp;
use crate::tables::text_cell;

/// The window's title.
pub const TITLE: &str = "Equipment";

/// Its section of the manual.
pub const PAGE: (&str, &str) = (
    "user-guide/structure-loads",
    "equipment-fixed-to-the-structure",
);

/// The window.
#[derive(Debug, Clone, Default)]
pub struct EquipmentWindow {
    /// The piece picked (its place in the list).
    pub picked: usize,
    /// What is being typed.
    buffers: HashMap<String, String>,
    /// Why the last value typed was not taken.
    wrong: Option<String>,
}

/// What a button of the window asks for.
enum Asked {
    Add,
    Copy,
    Paste,
    Duplicate,
    Delete,
}

/// An edit asked for: what it is, in words, and how it is written.
type Edit = (
    String,
    Box<dyn FnOnce(&mut toml_edit::DocumentMut) -> Result<(), String>>,
);

fn place_words(t: &StructureType, e: &Equipment) -> String {
    let at = |p: [f64; 3]| format!("{:.2}; {:.2}; {:.2} m", p[0], p[1], p[2]);
    match (&e.joint, e.at) {
        (Some(j), None) => format!("joint {j}"),
        (Some(j), Some(p)) => format!("joint {j}, middle at {}", at(p.map(|v| v.si()))),
        (None, _) => t.equipment_place(e).map_or("?".to_owned(), at),
    }
}

/// The table: a row per piece; the one clicked is picked.
fn table(ui: &mut egui::Ui, t: &StructureType, picked: &mut usize) {
    egui::ScrollArea::vertical()
        .id_salt("equipment-table")
        .max_height(180.0)
        .show(ui, |ui| {
            egui::Grid::new("equipment-rows")
                .num_columns(6)
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for (h, tip) in [
                        ("name", "Click a row to change it below"),
                        ("where", "The joint it is fixed to, or its middle"),
                        ("weight [kN]", "With its brackets"),
                        (
                            "drag × area [m²]",
                            "For a wind across the line; for a wind along it",
                        ),
                        ("box [m]", "Right of the line × ahead × up"),
                        ("lacks", "What its loads need and is not given"),
                    ] {
                        ui.strong(h).on_hover_text(tip);
                    }
                    ui.end_row();
                    for (k, e) in t.equipment.iter().enumerate() {
                        if ui.selectable_label(*picked == k, e.name(k)).clicked() {
                            *picked = k;
                        }
                        ui.label(place_words(t, e));
                        let or = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{v:.2}"));
                        ui.label(or(e.weight.map(|w| w.si() / 1e3)));
                        ui.label(e.drag_areas().map(or).join("; "));
                        ui.label(e.box_size().map_or("—".to_owned(), |s| {
                            s.map(|v| format!("{v:.2}")).join(" × ")
                        }));
                        match equipment_lacks(t, e) {
                            v if v.is_empty() => ui.label("nothing"),
                            v => ui.colored_label(ui.visuals().error_fg_color, v.join(", ")),
                        };
                        ui.end_row();
                    }
                });
        });
}

/// Three lengths typed (a place, a box), or none of them.
fn three(
    ui: &mut egui::Ui,
    buffers: &mut HashMap<String, String>,
    key: &str,
    now: Option<[f64; 3]>,
    names: [&str; 3],
    tip: &str,
) -> Option<Result<Option<[f64; 3]>, String>> {
    let show = |v: Option<[f64; 3]>, i: usize| {
        v.map_or(String::new(), |v| {
            ohl_core::round::round_dp(v[i], 3).to_string()
        })
    };
    // The three are one value: written once all are typed (or none is left).
    let mut texts = [0, 1, 2].map(|i| {
        buffers
            .get(&format!("{key}/{i}"))
            .cloned()
            .unwrap_or_else(|| show(now, i))
    });
    let mut left = false;
    ui.horizontal(|ui| {
        for (i, text) in texts.iter_mut().enumerate() {
            let r = ui
                .add(
                    egui::TextEdit::singleline(text)
                        .desired_width(56.0)
                        .hint_text(names[i]),
                )
                .on_hover_text(format!("{}, m. {tip}", names[i]));
            if r.changed() {
                buffers.insert(format!("{key}/{i}"), text.clone());
            }
            left |= r.lost_focus();
        }
    });
    if !left || (0..3).all(|i| texts[i].trim() == show(now, i)) {
        return None;
    }
    let empty = texts.iter().filter(|x| x.trim().is_empty()).count();
    if empty > 0 && empty < 3 {
        return None; // still being typed
    }
    for i in 0..3 {
        buffers.remove(&format!("{key}/{i}"));
    }
    if empty == 3 {
        return Some(Ok(None));
    }
    let mut out = [0.0; 3];
    for (v, text) in out.iter_mut().zip(&texts) {
        match ohl_core::units::parse_finite(text.trim()) {
            Ok(x) => *v = x,
            Err(e) => return Some(Err(e)),
        }
    }
    Some(Ok(Some(out)))
}

/// The form of piece `k`: the edit asked for, if any.
fn form(
    ui: &mut egui::Ui,
    f: &StructureFile,
    k: usize,
    joint_picked: Option<String>,
    buffers: &mut HashMap<String, String>,
) -> Option<Result<Edit, String>> {
    let t = f.structure();
    let e = t.equipment.get(k)?;
    let name = e.name(k);
    let mut out: Option<Result<Edit, String>> = None;
    let set = |key: &'static str, text: String| -> Result<Edit, String> {
        Ok((
            format!("{name}: {key}"),
            Box::new(move |doc| edit::set_field(doc, k, key, &text)),
        ))
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("Name");
        let now = e.label.clone().unwrap_or_default();
        let id = format!("{k}/label");
        if let Some(text) = text_cell(ui, buffers, id, &now, "name", "Its name in the results") {
            out = Some(set("label", text));
        }
        ui.separator();
        ui.label("Joint");
        let id = format!("{k}/joint");
        let tip = "The joint of the lattice it is fixed to. On a pole: empty, its middle says \
                   where it is";
        let now = e.joint.clone().unwrap_or_default();
        let at = t.equipment_place(e).unwrap_or([0.0, 0.0, t.foot_level()]);
        let to = |joint: String| -> Result<Edit, String> {
            Ok((
                format!("{name}: joint"),
                Box::new(move |doc| {
                    let j = joint.trim();
                    edit::set_joint(doc, k, (!j.is_empty()).then_some(j), at)
                }),
            ))
        };
        if let Some(j) = text_cell(ui, buffers, id, &now, "joint", tip) {
            out = Some(to(j));
        }
        if let Some(j) = joint_picked.filter(|j| *j != now)
            && ui
                .button(format!("Fix it to {j}"))
                .on_hover_text("The joint selected in the 3D view")
                .clicked()
        {
            out = Some(to(j));
        }
    });
    ui.horizontal_wrapped(|ui| {
        let at = e.at.map(|p| p.map(|v| v.si()));
        let names = ["right", "ahead", "up"];
        let tip = "Where its loads act. Empty: in its joint. A distance to the joint is its \
                   lever: the moment goes into the joint too";
        ohl_ui::tool_window::label(ui, "Middle [m]", tip);
        match three(ui, buffers, &format!("{k}/at"), at, names, tip) {
            Some(Ok(p)) => {
                out = Some(Ok((
                    format!("{name}: place"),
                    Box::new(move |doc| edit::set_place(doc, k, p)),
                )));
            }
            Some(Err(why)) => out = Some(Err(why)),
            None => {}
        }
        ui.separator();
        let tip = "The box it is, or that holds it: drawn in 3D, the ice settles on it, and its \
                   sides are the wind areas where none is typed";
        ohl_ui::tool_window::label(ui, "Box [m]", tip);
        match three(ui, buffers, &format!("{k}/size"), e.box_size(), names, tip) {
            Some(Ok(p)) => {
                out = Some(Ok((
                    format!("{name}: box"),
                    Box::new(move |doc| edit::set_size(doc, k, p)),
                )));
            }
            Some(Err(why)) => out = Some(Err(why)),
            None => {}
        }
    });
    let row = (f.doc().get("equipment"))
        .and_then(|a| a.as_array_of_tables())
        .and_then(|a| a.get(k));
    egui::Grid::new("equipment-form")
        .num_columns(6)
        .spacing([10.0, 6.0])
        .show(ui, |ui| {
            for (n, field) in EQUIPMENT_FIELDS.iter().enumerate() {
                ohl_ui::tool_window::label(ui, field.heading, field.tip);
                let now = field_text(row.and_then(|r| r.get(field.key)), field.unit);
                let id = format!("{k}/{}", field.key);
                if let Some(text) = text_cell(ui, buffers, id, &now, "", field.tip) {
                    out = Some(set(field.key, text));
                }
                if n % 3 == 2 {
                    ui.end_row();
                }
            }
        });
    out
}

/// A value as the form shows it: without its unit where that is the
/// column's own, else as the file writes it.
fn field_text(v: Option<&toml_edit::Item>, unit: &str) -> String {
    let Some(v) = v else {
        return String::new();
    };
    match v.as_str() {
        Some(s) => match s.strip_suffix(unit) {
            Some(n) if !unit.is_empty() && n.trim().parse::<f64>().is_ok() => n.trim().to_owned(),
            _ => s.to_owned(),
        },
        None => v.to_string().trim().to_owned(),
    }
}

impl StructureApp {
    /// Opens the window.
    pub(crate) fn open_equipment(&mut self) {
        if self.file.is_some() {
            self.equipment = Some(EquipmentWindow::default());
        }
    }

    /// The window.
    pub(crate) fn equipment_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.equipment.take() else {
            return;
        };
        let joint = self.picked_joints().into_iter().next();
        let Some(f) = &self.file else {
            return;
        };
        let t = f.structure_arc();
        w.picked = w.picked.min(t.equipment.len().saturating_sub(1));
        let (mut open, mut asked, mut typed) = (true, None, None);
        egui::Window::new(TITLE)
            .open(&mut open)
            .collapsible(false)
            .default_size([820.0, 380.0])
            .vscroll(true)
            .default_pos([20.0, 90.0])
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(
                    ui,
                    "What is fixed to the structure beside its insulator strings: a switch, an \
                     antenna, a platform, a cable end.",
                    "Its weight, the wind on it and the ice and snow on it act in every load \
                     case, with the factors and the wind of that case. Equipment can also \
                     relieve a part of the structure: each case is worked out with it and \
                     without it, and the larger usage counts. The equipment itself, its \
                     brackets and their bolts are not checked. A load typed by hand for the same \
                     equipment in the load cases acts as well: take it out there.",
                    "equipment",
                    || crate::help::open_section(PAGE.0, PAGE.1),
                );
                let any = !t.equipment.is_empty();
                ui.horizontal(|ui| {
                    for (label, tip, on, what) in [
                        (
                            "+ Equipment",
                            "A new piece: at the joint selected, else the highest one; on a pole \
                             at its top",
                            true,
                            Asked::Add,
                        ),
                        (
                            "Duplicate",
                            "The row picked once more",
                            any,
                            Asked::Duplicate,
                        ),
                        (
                            "Copy",
                            "The row picked, for this structure or another",
                            any,
                            Asked::Copy,
                        ),
                        ("Paste", "The equipment copied last", true, Asked::Paste),
                        (
                            "Delete",
                            "The row picked (undo brings it back)",
                            any,
                            Asked::Delete,
                        ),
                    ] {
                        let b = ui.add_enabled(on, egui::Button::new(label));
                        if b.on_hover_text(tip).clicked() {
                            asked = Some(what);
                        }
                    }
                });
                if any {
                    ui.separator();
                    table(ui, &t, &mut w.picked);
                    ui.separator();
                    typed = form(ui, f, w.picked, joint, &mut w.buffers);
                } else {
                    ui.weak("No equipment yet.");
                }
                if let Some(e) = &w.wrong {
                    ohl_ui::messages::error_label(ui, egui::RichText::new(e));
                }
            });
        if let Some(asked) = asked {
            w.wrong = None;
            w.buffers.clear();
            self.equipment_asked(ctx, &mut w, &asked);
        }
        match typed {
            Some(Ok((what, write))) => {
                w.wrong = self.equipment_edit(&what, write).err();
            }
            Some(Err(why)) => w.wrong = Some(why),
            None => {}
        }
        if open {
            self.equipment = Some(w);
        }
    }

    /// One edit, one undo step; a file that would no longer read is left as
    /// it was, and why is said.
    fn equipment_edit(
        &mut self,
        what: &str,
        write: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<(), String>,
    ) -> Result<(), String> {
        let f = self.file.as_mut().ok_or("No structure open")?;
        let mut doc = f.doc().clone();
        write(&mut doc)?;
        if f.error().is_none() {
            StructureFile::parse(&doc.to_string(), f.path())?;
        }
        f.edit(what, |d, _| *d = doc);
        Ok(())
    }

    fn equipment_asked(&mut self, ctx: &egui::Context, w: &mut EquipmentWindow, asked: &Asked) {
        let Some(t) = self.file.as_ref().map(StructureFile::structure_arc) else {
            return;
        };
        let k = w.picked;
        let name = t.equipment.get(k).map(|e| e.name(k)).unwrap_or_default();
        let done = match asked {
            Asked::Add => {
                let (joint, at) = self.new_place(&t);
                w.picked = t.equipment.len();
                self.equipment_edit("equipment added", |doc| {
                    edit::add(doc, &t, joint.as_deref(), at);
                    Ok(())
                })
            }
            Asked::Duplicate | Asked::Copy => {
                let clip = (self.file.as_ref())
                    .and_then(|f| ohl_structure_edit::clip::copy_equipment(f.doc(), &t, &[k]));
                match (clip, asked) {
                    (Some(c), Asked::Copy) => {
                        ctx.copy_text(c.text());
                        self.message = Some((format!("copied: {}", c.of), false));
                        Ok(())
                    }
                    (Some(c), _) => {
                        w.picked = t.equipment.len();
                        self.equipment_edit(&format!("{name} duplicated"), |doc| {
                            ohl_structure_edit::clip::paste_equipment(doc, &c);
                            Ok(())
                        })
                    }
                    (None, _) => Ok(()),
                }
            }
            // The clipboard's text comes back as a paste, as from the menu.
            Asked::Paste => {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                Ok(())
            }
            Asked::Delete => self.equipment_edit(&format!("{name} deleted"), |doc| {
                edit::remove(doc, &[k]);
                Ok(())
            }),
        };
        w.wrong = done.err();
    }

    /// Where a new piece goes: the joint selected, else the highest; the top
    /// of a pole and of a structure without joints.
    fn new_place(&self, t: &StructureType) -> (Option<String>, [f64; 3]) {
        if t.pole.is_some() || t.nodes.is_empty() {
            let rings = t.pole.as_ref().and_then(|p| p.inline()).map(|p| p.rings());
            let top = (rings.into_iter().flatten().map(|r| r.0))
                .reduce(f64::max)
                .or_else(|| t.height.map(|h| h.si()))
                .unwrap_or_else(|| t.foot_level());
            return (None, [0.0, 0.0, top]);
        }
        let own = |j: &String| t.nodes.iter().any(|n| n.id == *j);
        let joint = self.picked_joints().into_iter().find(own).or_else(|| {
            (t.nodes.iter())
                .max_by(|a, b| a.point[2].si().total_cmp(&b.point[2].si()))
                .map(|n| n.id.clone())
        });
        (joint, [0.0, 0.0, t.foot_level()])
    }
}
