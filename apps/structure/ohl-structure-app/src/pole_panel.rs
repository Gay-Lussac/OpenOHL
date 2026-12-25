// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Pole panels: in Pole (Body menu) the pole's outside lines (its
//! outline by height, round or polygonal; drawn in 3D as a wireframe),
//! in Pole design (Design menu) what the pole check needs (material,
//! wall or a hollow section of the section library, strength). A `.ohlp` pole
//! named by the file is brought into it in one step. Every change is one
//! edit of the file (one undo step; a value dragged is one step).

use crate::tables::hold;
use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_sections::{SectionLibrary, Shape};
use ohl_structure_edit::pole::{self as pole_edit, POLE_FIELDS};
use ohl_structures::pole::POLE_MATERIALS;
use ohl_structures::structures::StructureKind;
use ohl_structures::{InlinePole, PoleRef, PoleShape, StructureType};

use crate::app::{StructureApp, error_label};
use crate::section_picker::{self, Choice, heading};

/// The Pole panels' state between frames.
#[derive(Default)]
pub struct PoleState {
    /// The section library next to the file (its folder and its Sections
    /// folder), read once per folder.
    library: Option<(PathBuf, Result<SectionLibrary, String>)>,
}

impl PoleState {
    /// The section library given (`--sections`, as the members read it),
    /// else that of the folder `dir` (it and its Sections folder), read
    /// when first asked.
    fn library(&mut self, dir: &Path, given: Option<&Path>) -> &Result<SectionLibrary, String> {
        let from = given.unwrap_or(dir);
        if self.library.as_ref().is_none_or(|l| l.0 != from) {
            if let Some(g) = given {
                self.library = Some((g.to_path_buf(), ohl_structure_link::section_library(g)));
                return &self.library.as_ref().expect("read above").1;
            }
            let mut lib = SectionLibrary::default();
            let mut err = None;
            for d in [dir.to_path_buf(), dir.join("Sections")] {
                if !d.is_dir() {
                    continue;
                }
                match SectionLibrary::load(&d) {
                    Ok(l) => {
                        lib.merge(l);
                    }
                    Err(e) => err = Some(e),
                }
            }
            self.library = Some((dir.to_path_buf(), err.map_or(Ok(lib), Err)));
        }
        &self.library.as_ref().expect("read above").1
    }
}

/// Whether the structure shows the Pole panels: a pole, or a structure of
/// kind pole.
pub fn has_pole(t: &StructureType) -> bool {
    t.pole.is_some() || t.kind == StructureKind::Pole
}

/// The `.ohlp` file a `pole = "…"` names, next to the structure file: by
/// file name, else the one with that id.
pub(crate) fn pole_file(dir: &Path, name: &str) -> Option<PathBuf> {
    if ohl_core::files::has_extension(Path::new(name), "ohlp") {
        return ohl_structures::file_beside(dir, name).ok();
    }
    ohl_core::files::files_with_extension(dir, "ohlp")
        .into_iter()
        .find(|p| {
            std::fs::read_to_string(p)
                .ok()
                .and_then(|t| t.parse::<toml::Table>().ok())
                .and_then(|t| t.get("id").and_then(|v| v.as_str()).map(str::to_owned))
                .as_deref()
                == Some(name)
        })
}

impl StructureApp {
    /// Body › Pole: shape, embedment, the outline rows, + Height; a named
    /// `.ohlp` brought in.
    pub(crate) fn pole_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType) {
        let Some(f) = &mut self.file else {
            return;
        };
        let dir = f
            .path()
            .and_then(Path::parent)
            .unwrap_or(Path::new("."))
            .to_path_buf();
        match &t.pole {
            Some(PoleRef::File(name)) => {
                ui.label(format!(
                    "The pole is the file \"{name}\" next to this one (level 3, checked by the \
                     pole check). Bring it into this file to edit its outline and design here."
                ));
                if ui
                    .button("Bring it into this file")
                    .on_hover_text(
                        "Its diameters become a two-height outline from the feet, its other \
                         fields are copied: the pole check gives the same numbers",
                    )
                    .clicked()
                {
                    let read = pole_file(&dir, name)
                        .ok_or_else(|| format!("no .ohlp file \"{name}\" in {}", dir.display()))
                        .and_then(|p| {
                            std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
                        });
                    self.message = Some(
                        match read.and_then(|text| {
                            f.edit("bring the pole in", |doc, t| {
                                pole_edit::bring_in(doc, t, &text)
                            })
                        }) {
                            Ok(()) => ("the pole is now described in this file".into(), false),
                            Err(e) => (e, true),
                        },
                    );
                }
                return;
            }
            None => {
                ui.label(
                    egui::RichText::new(
                        "No pole yet: its outline (diameters by height) makes level 2.",
                    )
                    .weak(),
                );
                if ui
                    .button("Describe the pole")
                    .on_hover_text("An outline from the feet to the top, to be adjusted")
                    .clicked()
                {
                    let r = f.edit("pole outline", pole_edit::add_outline_row);
                    if let Err(e) = r {
                        self.message = Some((e, true));
                    }
                }
                paste_a_pole(ui, "Paste a pole");
                return;
            }
            Some(PoleRef::Inline(_)) => {}
        }
        let p: &InlinePole = t.pole.as_ref().and_then(PoleRef::inline).expect("inline");
        ui.horizontal_wrapped(|ui| {
            ui.label("cross-section").on_hover_text(
                "Round, or a regular polygon (its diameters across flats, as poles are made)",
            );
            let mut shape = p.shape;
            egui::ComboBox::from_id_salt("pole-shape")
                .selected_text(shape.key())
                .width(90.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut shape, PoleShape::Round, "round");
                    ui.selectable_value(&mut shape, PoleShape::Polygon, "polygon");
                });
            let mut sides = p.sides.unwrap_or(12);
            let r = ui.add_enabled(
                shape == PoleShape::Polygon,
                egui::DragValue::new(&mut sides)
                    .range(3..=64)
                    .suffix(" sides"),
            );
            if shape != p.shape || r.changed() {
                f.edit("pole shape", |doc, _| {
                    pole_edit::set_shape(doc, shape, sides)
                });
            }
            ui.separator();
            ui.label("embedment")
                .on_hover_text("Depth in the ground: the pole's length is its height plus this");
            let mut e = p.embedment.map_or(0.0, |e| e.si());
            let r = ui.add(
                egui::DragValue::new(&mut e)
                    .speed(0.05)
                    .range(0.0..=20.0)
                    .max_decimals(3)
                    .suffix(" m"),
            );
            hold(f, &r, "pole embedment");
            if r.changed() {
                let text = if e > 0.0 {
                    format!("{e:.3} m")
                } else {
                    String::new()
                };
                let _ = f.edit("pole embedment", |doc, _| {
                    pole_edit::set_field(doc, "embedment", &text)
                });
            }
        });
        ui.separator();
        ui.strong("Outline").on_hover_text(
            "The pole's outside lines, from the feet (the ground line) up: a diameter at each \
             height, linear between them",
        );
        let rings = p.rings();
        let mut drop: Option<usize> = None;
        let mut change: Option<(usize, f64, f64)> = None;
        egui::Grid::new("pole-outline")
            .striped(true)
            .show(ui, |ui| {
                for h in ["", "z [m]", "diameter [mm]", "circumference [mm]", ""] {
                    crate::style::header(ui, h, "");
                }
                ui.end_row();
                for (k, &(z, d)) in rings.iter().enumerate() {
                    ui.label(format!("{}", k + 1));
                    let (mut z2, mut mm) = (z, d * 1000.0);
                    let a = crate::style::field(
                        ui,
                        egui::DragValue::new(&mut z2).speed(0.05).max_decimals(3),
                    );
                    hold(f, &a, "pole row");
                    let b = crate::style::field(
                        ui,
                        egui::DragValue::new(&mut mm)
                            .speed(1.0)
                            .range(1.0..=10_000.0)
                            .max_decimals(1),
                    );
                    hold(f, &b, "pole row");
                    if a.changed() || b.changed() {
                        change = Some((k, z2, mm / 1000.0));
                    }
                    let around = match p.polygon_sides() {
                        Some(n) => f64::from(n) * d * (std::f64::consts::PI / f64::from(n)).tan(),
                        None => std::f64::consts::PI * d,
                    };
                    crate::style::num_label(ui, format!("{:.0}", around * 1000.0));
                    if ui
                        .small_button("🗑")
                        .on_hover_text("Delete this height")
                        .clicked()
                    {
                        drop = Some(k);
                    }
                    ui.end_row();
                }
            });
        if let Some((k, z, d)) = change
            && let Err(e) = f.edit("pole row", |doc, t| {
                pole_edit::set_outline_row(doc, t, k, z, d)
            })
        {
            self.message = Some((e, true));
        }
        if let Some(k) = drop {
            f.edit("delete pole height", |doc, _| {
                pole_edit::remove_outline_row(doc, k)
            });
        }
        let mut copy = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("+ Height")
                .on_hover_text("A height half-way up the top step (or the top, with one height)")
                .clicked()
                && let Err(e) = f.edit("add pole height", |doc, t| {
                    pole_edit::add_outline_row(doc, t).map(drop_usize)
                })
            {
                self.message = Some((e, true));
            }
            if ui
                .button("Remove the pole")
                .on_hover_text("Its outline and design (Undo brings them back)")
                .clicked()
            {
                f.edit("remove the pole", |doc, _| pole_edit::remove_pole(doc));
            }
            copy = ui
                .button("Copy the pole")
                .on_hover_text(
                    "Its outline and design, with its cross-section and material, to the \
                     clipboard: for another structure",
                )
                .clicked();
            paste_a_pole(ui, "Paste a pole in its place");
        });
        if !p.is_3d() {
            ui.label(egui::RichText::new("Diameters at two heights at least make level 2.").weak());
        }
        if copy {
            self.copy_pole(ui.ctx());
        }
    }

    /// Design › Pole: material, wall or a section of the section library,
    /// strength and the other fields of the pole check; what level 3
    /// still lacks.
    pub(crate) fn pole_design_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType) {
        let Some(f) = &mut self.file else {
            return;
        };
        let Some(p) = t.pole.as_ref().and_then(PoleRef::inline) else {
            ui.label(match &t.pole {
                Some(PoleRef::File(name)) => format!(
                    "The pole is the file \"{name}\": its design is there (Body › Pole brings \
                     it into this file)."
                ),
                _ => "No pole outline yet (Body › Pole).".into(),
            });
            return;
        };
        let dir = f
            .path()
            .and_then(Path::parent)
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let doc_pole = |doc: &toml_edit::DocumentMut, k: &str| -> String {
            doc.get("pole")
                .and_then(|p| p.get(k))
                .map(|v| match v.as_str() {
                    Some(s) => s.to_owned(),
                    None => v.to_string().trim().to_owned(),
                })
                .unwrap_or_default()
        };
        // The values offered beside a field: the materials of the library
        // (their yield stresses, their elasticities), as written, with
        // whose they are.
        let mut offered: [Vec<(String, String)>; 2] = Default::default();
        egui::Grid::new("pole-design").striped(true).show(ui, |ui| {
            // Material: one of four.
            ui.strong("material");
            let now = p.material.clone().unwrap_or_default();
            let mut chosen = now.clone();
            egui::ComboBox::from_id_salt("pole-material")
                .selected_text(if chosen.is_empty() { "—" } else { &chosen })
                .width(110.0)
                .show_ui(ui, |ui| {
                    for m in POLE_MATERIALS {
                        ui.selectable_value(&mut chosen, m.to_owned(), m);
                    }
                });
            if chosen != now {
                let _ = f.edit("pole material", |doc, _| {
                    pole_edit::set_field(doc, "material", &chosen)
                });
            }
            ui.end_row();
            // A hollow section of the section library: every one, a pole of
            // another shape takes the section's.
            ui.strong("cross-section").on_hover_text(
                "A hollow cross-section of the cross-section library (the one given, else next \
                 to the file), a pole's shaft or a round tube: its wall, and its material's \
                 yield stress, elasticity and density when not typed. One of another shape than \
                 the outline changes the pole's shape to its own, and the diameter at the \
                 ground to its width (Body \u{203a} Pole)",
            );
            let fits: Vec<(String, String, Option<u32>, f64)> =
                match self.pole.library(&dir, self.sections_path.as_deref()) {
                    Ok(lib) => {
                        for m in lib.materials.iter() {
                            if let Some(y) = m.yield_strength {
                                offered[0].push((number(y / 1e6) + " MPa", m.name.clone()));
                            }
                            offered[1].push((number(m.elasticity / 1e9) + " GPa", m.name.clone()));
                        }
                        lib.sections
                            .iter()
                            .filter_map(|s| {
                                let (sides, d, t, shape) = match &s.shape {
                                    Shape::PolygonalHollow { sides, d, t } => {
                                        (Some(*sides), *d, *t, format!("{sides} sides, "))
                                    }
                                    Shape::CircularHollow { d, t } => {
                                        (None, *d, *t, "round, ".to_owned())
                                    }
                                    _ => return None,
                                };
                                let what = format!("{shape}{} × {:.1} mm", mm(d), t * 1000.0);
                                Some((s.id.clone(), what, sides, d))
                            })
                            .collect()
                    }
                    Err(_) => Vec::new(),
                };
            let now = p.section.clone().unwrap_or_default();
            let shapes: Vec<Choice> = (fits.iter())
                .map(|(id, what, sides, _)| Choice {
                    id: id.clone(),
                    text: format!("{id}  {what}"),
                    group: heading(match sides {
                        Some(_) => "polygonal_hollow",
                        None => "circular_hollow",
                    }),
                    ..Choice::default()
                })
                .collect();
            let chosen = ui
                .add_enabled_ui(!fits.is_empty() || !now.is_empty(), |ui| {
                    let shown = if now.is_empty() { "— (typed)" } else { &now };
                    let (chosen, r) = section_picker::pick(
                        ui,
                        "pole-section",
                        (&now, shown),
                        Some(170.0),
                        Some("— (wall typed)"),
                        &shapes,
                    );
                    r.on_disabled_hover_text(
                        "No hollow cross-section in a cross-section library (.ohlsec) next to \
                         the file: type the wall",
                    );
                    chosen
                })
                .inner;
            if let Some(chosen) = chosen {
                let (sides, d) = fits
                    .iter()
                    .find(|f| f.0 == chosen)
                    .map_or((None, 0.0), |f| (f.2, f.3));
                if let Err(e) = f.edit("pole section", |doc, t| {
                    pole_edit::set_section(doc, t, &chosen, sides, d)
                }) {
                    self.message = Some((e, true));
                }
            }
            ui.end_row();
            // Solid: no hollow (wall = "solid"), level 3's wall.
            ui.strong("solid").on_hover_text(
                "A solid pole (wall = \"solid\"): no hollow. Ticked, it stands for the wall \
                 thickness; unticked, the wall is not given until typed or a cross-section is chosen",
            );
            let now = pole_edit::is_solid(f.doc());
            let mut solid = now;
            ui.checkbox(&mut solid, "no hollow");
            if solid != now {
                let what = if solid {
                    "pole solid"
                } else {
                    "pole not solid"
                };
                if let Err(e) = f.edit(what, |doc, _| pole_edit::set_solid(doc, solid)) {
                    self.message = Some((e, true));
                }
            }
            ui.end_row();
            for (field, tip) in POLE_FIELDS {
                if matches!(field, "material" | "section" | "embedment") {
                    continue;
                }
                let current = doc_pole(f.doc(), field);
                // Of no use to this material and not given: not shown.
                if current.is_empty()
                    && !pole_edit::field_for(
                        field,
                        p.material.as_deref(),
                        p.polygon_sides().is_some(),
                    )
                {
                    continue;
                }
                let label = match field {
                    "yield" => "yield stress".to_owned(),
                    f => f.replace('_', " "),
                };
                ui.strong(label).on_hover_text(tip);
                if let Some(choices) = choices(field) {
                    // One of a few: a list.
                    let mut chosen = current.clone();
                    egui::ComboBox::from_id_salt(("pole-choice", field))
                        .selected_text(if chosen.is_empty() { "—" } else { &chosen })
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut chosen, String::new(), "—");
                            for c in choices {
                                ui.selectable_value(&mut chosen, c.clone(), c);
                            }
                        })
                        .response
                        .on_hover_text(tip);
                    if chosen != current
                        && let Err(e) = f.edit(&format!("pole {field}"), |doc, _| {
                            pole_edit::set_field(doc, field, &chosen)
                        })
                    {
                        self.message = Some((e, true));
                    }
                    ui.end_row();
                    continue;
                }
                let key = format!("pole:{field}");
                let buf = self.buffers.entry(key.clone()).or_insert(current.clone());
                let r = ui.add(
                    egui::TextEdit::singleline(buf)
                        .desired_width(150.0)
                        .hint_text(tip),
                );
                if r.lost_focus() && *buf != current {
                    let typed = buf.clone();
                    match f.edit(&format!("pole {field}"), |doc, _| {
                        pole_edit::set_field(doc, field, &typed)
                    }) {
                        Ok(()) => {
                            self.buffers.remove(&key);
                            self.message = None;
                        }
                        Err(e) => self.message = Some((e, true)),
                    }
                } else if !r.has_focus() && *buf != current {
                    *buf = current.clone();
                }
                // Values offered (typed ones win): the library materials',
                // the wood class's.
                let offers: Vec<(String, String)> = match field {
                    "yield" => offered[0].clone(),
                    "elasticity" if p.material.as_deref() == Some("wood") => wood_offer(p),
                    "elasticity" => offered[1].clone(),
                    _ => Vec::new(),
                };
                if current.is_empty() && !offers.is_empty() {
                    if p.section.is_some() {
                        ui.weak("the cross-section's material's");
                    } else {
                        ui.menu_button("take…", |ui| {
                            for (value, whose) in &offers {
                                if ui.button(format!("{value} — {whose}")).clicked() {
                                    let _ = f.edit(&format!("pole {field}"), |doc, _| {
                                        pole_edit::set_field(doc, field, value)
                                    });
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text(
                            "Values of the cross-section library's materials (steel), or of the \
                             strength class (wood: its 5 % modulus, on the safe side); a typed \
                             value wins",
                        );
                    }
                }
                ui.end_row();
            }
        });
        let trouble = class_trouble(p);
        if let Some(e) = &trouble {
            ui.add(
                egui::Label::new(egui::RichText::new(e).color(ui.visuals().warn_fg_color)).wrap(),
            );
        }
        if !p.capacity.is_empty() {
            ui.label(format!(
                "{} capacity row(s) by height ([[pole.capacity]], edited in the file)",
                p.capacity.len()
            ));
        }
        self.pole_density_ui(ui, p, &dir);
        let lacks = p.missing_for_design();
        if lacks.is_empty() {
            // What the check would leave out, each with what makes it safe.
            let stiffness = (!pole_edit::has_stiffness(p)).then_some(
                "NOT ON THE SAFE SIDE: no elasticity: the bending from the pole's lean (P-Delta) \
                 is left out, so the usage is too low (a slender wood pole's by a quarter \
                 and more); to make it safe, give the elasticity",
            );
            let notes: Vec<&str> = [stiffness, pole_edit::strength_note(p)]
                .into_iter()
                .flatten()
                .collect();
            for n in &notes {
                ui.add(
                    egui::Label::new(egui::RichText::new(*n).color(ui.visuals().warn_fg_color))
                        .wrap(),
                );
            }
            if notes.is_empty() && trouble.is_none() {
                ui.colored_label(
                    crate::app::ok_color(ui),
                    "The pole check can read the pole (level 3).",
                );
            }
            ui.weak(
                "The arms are drawn only: neither designed nor checked here. The check is of the \
                 shaft above the ground: the foundation is not checked.",
            );
        } else {
            for l in lacks {
                error_label(ui, l);
            }
        }
        if let Err(e) = self.pole.library(&dir, self.sections_path.as_deref()) {
            error_label(ui, format!("cross-section library not read: {e}"));
        }
    }
}

impl StructureApp {
    /// A pole without a density (2026-12-21): its own weight is in no
    /// check, said, with the densities of the cross-section library's
    /// materials to take.
    fn pole_density_ui(&mut self, ui: &mut egui::Ui, p: &InlinePole, dir: &Path) {
        if p.density.is_some_and(|d| d.si() > 0.0) {
            return;
        }
        let library = self.pole.library(dir, self.sections_path.as_deref());
        let mut materials: Vec<(String, f64)> = Vec::new();
        if let Ok(lib) = library {
            // The cross-section's own material gives it.
            if p.density.is_none()
                && p.section
                    .as_deref()
                    .and_then(|id| lib.section(id))
                    .and_then(|s| lib.material_of(s))
                    .is_some_and(|m| m.density > 0.0)
            {
                return;
            }
            materials.extend(
                lib.materials
                    .iter()
                    .filter(|m| m.density > 0.0)
                    .map(|m| (m.id.clone(), m.density)),
            );
        }
        let [r, g, b, _] = crate::results_tab::NOT_SAFE_COLOUR;
        ui.colored_label(egui::Color32::from_rgb(r, g, b), NO_DENSITY);
        if materials.is_empty() {
            return;
        }
        let mut taken = None;
        egui::ComboBox::from_id_salt("pole-density")
            .selected_text("Take a material's density")
            .width(260.0)
            .show_ui(ui, |ui| {
                for (id, d) in &materials {
                    if ui
                        .selectable_label(false, format!("{id} — {d:.0} kg/m³"))
                        .clicked()
                    {
                        taken = Some(*d);
                    }
                }
            })
            .response
            .on_hover_text(
                "The materials of the cross-section library with their densities: the one \
                 picked is written as the pole's density (one undo step)",
            );
        if let (Some(d), Some(f)) = (taken, &mut self.file) {
            if let Err(e) = f.edit("pole density", |doc, _| {
                pole_edit::set_field(doc, "density", &format!("{d} kg/m3"))
            }) {
                self.message = Some((e, true));
            }
            self.buffers.remove("pole:density");
        }
    }
}

/// Said in Pole design for a pole without a density.
pub(crate) const NO_DENSITY: &str = "No density: NOT ON THE SAFE SIDE. The pole's own weight is \
     left out of its check (its axial force and its P-Delta), so its usage can be too low. Give \
     its density above.";

/// A number shown without trailing zeros.
fn number(v: f64) -> String {
    let t = format!("{v:.3}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The values of a field that takes one of a few (none: typed).
fn choices(field: &str) -> Option<Vec<String>> {
    match field {
        "code" => Some(
            ohl_structure_link::plugin_check::pole::steel_codes()
                .into_iter()
                .map(str::to_owned)
                .collect(),
        ),
        // The timber code's own classes; its plugin missing: typed, and
        // said below the fields.
        "strength_class" => {
            let c = ohl_structure_link::wood_classes().ok()?;
            Some(c.strength.iter().map(|c| c.name.clone()).collect())
        }
        "moisture_class" => {
            let c = ohl_structure_link::wood_classes().ok()?;
            Some(c.moisture.iter().map(u8::to_string).collect())
        }
        _ => None,
    }
}

/// The elasticity offered for a wood pole: its strength class's 5 %
/// modulus (none without a class).
fn wood_offer(p: &InlinePole) -> Vec<(String, String)> {
    let class = p.strength_class.as_deref().and_then(|name| {
        let classes = ohl_structure_link::wood_classes().ok()?;
        Some((classes.title.as_str(), classes.class(name)?))
    });
    class
        .and_then(|(title, c)| {
            Some((
                format!("{} GPa", number(c.elasticity? / 1e9)),
                format!("{}, 5 % value ({title})", c.name),
            ))
        })
        .into_iter()
        .collect()
}

/// What is wrong with a wood pole's classes (none: nothing): one its code
/// does not know, or the code's plugin missing.
fn class_trouble(p: &InlinePole) -> Option<String> {
    if p.strength_class.is_none() && p.moisture_class.is_none() {
        return None;
    }
    match ohl_structure_link::wood_classes() {
        Ok(c) => c
            .unknown(p.strength_class.as_deref(), p.moisture_class)
            .map(|e| {
                format!(
                    "{e}: NOT ON THE SAFE SIDE: the pole is not checked by its class; choose \
                     one of these"
                )
            }),
        Err(e) => Some(format!(
            "NOT ON THE SAFE SIDE: the pole is not checked by its strength class: {e}"
        )),
    }
}

/// A width in millimetres, as shown.
/// The button that pastes a pole copied in this or another structure.
fn paste_a_pole(ui: &mut egui::Ui, words: &str) {
    if ui
        .button(words)
        .on_hover_text(
            "The pole copied with Copy the pole, here or in another window (one undo step). Its \
             points, strings and load cases do not come along",
        )
        .clicked()
    {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    }
}

fn mm(v: f64) -> String {
    format!("{:.0}", v * 1000.0)
}

/// An edit's row dropped (the button only adds).
fn drop_usize(_: usize) {}
