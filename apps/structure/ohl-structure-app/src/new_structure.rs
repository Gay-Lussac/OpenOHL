// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **New structure** window (its picture and dimensions since
//! 2026-12-21): on the left what to start from — a shape (the structure
//! templates, every dimension of them changed here), a structure there is
//! already (copied under a new id), or an empty one — and its id and name;
//! on the right its front view, drawn with its heights and widths as they
//! are changed. Create… asks where and writes it
//! ([`crate::start::create`]).

use std::path::PathBuf;

use eframe::egui;
use ohl_structures::templates::{PylonTemplate, Role, Values};
use ohl_structures::{LibraryItem, StructureType};

use crate::app::{StructureApp, error_label};
use crate::start::{KINDS, NEW_STRUCTURE_PAGE, NewStructure, Source, text_of};

/// The dimensions of a template as changed in the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Sizes {
    /// Of which template file and role.
    pub of: (PathBuf, Role),
    /// The template as read.
    pub template: PylonTemplate,
    /// The values.
    pub values: Values,
}

impl Sizes {
    /// The template of `path` with its default dimensions.
    pub fn read(path: &std::path::Path, role: Role) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let template = PylonTemplate::parse(path, &text).map_err(|e| e.to_string())?;
        Ok(Self {
            of: (path.to_path_buf(), role),
            values: template.defaults(role),
            template,
        })
    }

    /// Built for `role`: the strings of that role, the dimensions kept.
    pub fn turn_to(&mut self, role: Role) {
        let new = self.template.defaults(role);
        self.values = Values {
            dimensions: std::mem::take(&mut self.values.dimensions),
            ..new
        };
        self.of.1 = role;
    }
}

/// A structure file read to be copied.
#[derive(Debug, Clone, PartialEq)]
pub struct Copied {
    /// The file.
    pub path: PathBuf,
    /// Its text.
    pub text: String,
    /// As read.
    pub structure: StructureType,
}

impl Copied {
    /// Of file `path`.
    pub fn read(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self {
            path: path.to_path_buf(),
            structure: StructureType::parse(path, &text).map_err(|e| e.to_string())?,
            text,
        })
    }

    /// Its text under a new id and name; everything else as it is.
    pub fn text_as(&self, id: &str, name: &str) -> Result<String, String> {
        let mut doc: toml_edit::DocumentMut =
            self.text.parse().map_err(|e| format!("not TOML: {e}"))?;
        doc["id"] = toml_edit::value(id);
        doc["name"] = toml_edit::value(name);
        Ok(doc.to_string())
    }
}

/// A point of the front view.
struct Hang {
    label: String,
    x: f64,
    z: f64,
    /// How far the wire hangs below it.
    string: f64,
}

/// What the picture shows: the points, the top, the members' lines.
struct Face {
    points: Vec<Hang>,
    top: f64,
    foot: f64,
    lines: Vec<[[f64; 2]; 2]>,
}

/// The front view of what `n` makes.
fn face_of(n: &NewStructure) -> Result<Face, String> {
    match &n.source {
        Source::Empty => Ok(Face {
            points: vec![Hang {
                label: "A1".into(),
                x: 0.0,
                z: 10.0,
                string: 0.0,
            }],
            top: 10.0,
            foot: 0.0,
            lines: Vec::new(),
        }),
        Source::Template(..) => {
            let s = n.sizes.as_ref().ok_or("the template does not read")?;
            let points = s.template.face(&s.values.dimensions)?;
            let highest = points.iter().map(|p| p.up).fold(0.0, f64::max);
            Ok(Face {
                top: s
                    .template
                    .mast(&s.values.dimensions)?
                    .unwrap_or(highest)
                    .max(highest),
                foot: 0.0,
                points: points
                    .into_iter()
                    .map(|p| Hang {
                        string: match (s.of.1, p.earth) {
                            (Role::Strain, _) => 0.0,
                            (_, true) => s.values.earth_length,
                            (_, false) => s.values.string_length,
                        },
                        label: p.label,
                        x: p.across,
                        z: p.up,
                    })
                    .collect(),
                lines: Vec::new(),
            })
        }
        Source::Copy(_) => {
            let t = &n.copied.as_ref().ok_or("the structure to copy")?.structure;
            let at: std::collections::HashMap<&str, [f64; 2]> = t
                .nodes
                .iter()
                .map(|j| (j.id.as_str(), [j.point[0].si(), j.point[2].si()]))
                .collect();
            let points: Vec<Hang> = t
                .points
                .iter()
                .map(|p| {
                    let [x, _, z] = p.position().map(|v| v.si());
                    Hang {
                        label: p.label.clone(),
                        x,
                        z,
                        string: 0.0,
                    }
                })
                .collect();
            let foot = t.foot_level();
            Ok(Face {
                top: points
                    .iter()
                    .map(|p| p.z)
                    .chain(at.values().map(|p| p[1]))
                    .fold(foot + 1.0, f64::max),
                foot,
                lines: t
                    .members
                    .iter()
                    .filter_map(|m| {
                        Some([*at.get(m.nodes[0].as_str())?, *at.get(m.nodes[1].as_str())?])
                    })
                    .collect(),
                points,
            })
        }
    }
}

/// The front view with its dimensions: heights in a chain on the right,
/// the distance from the axis at each point.
fn picture(ui: &mut egui::Ui, n: &NewStructure) {
    let size = egui::vec2(380.0, 470.0);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "Front view"));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let small = egui::FontId::proportional(10.5);
    let (fg, weak) = (
        ui.visuals().strong_text_color(),
        ui.visuals().weak_text_color(),
    );
    painter.text(
        rect.left_top() + egui::vec2(8.0, 6.0),
        egui::Align2::LEFT_TOP,
        "Front view, looking ahead along the line (m)",
        small.clone(),
        weak,
    );
    let face = match face_of(n) {
        Ok(f) => f,
        Err(e) => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                e,
                egui::FontId::proportional(13.0),
                ui.visuals().warn_fg_color,
            );
            return;
        }
    };
    let half = face
        .points
        .iter()
        .map(|p| p.x.abs())
        .chain(face.lines.iter().flatten().map(|p| p[0].abs()))
        .fold(2.0, f64::max);
    let high = (face.top - face.foot).max(1.0);
    // Room for the heights on the right, the labels on both sides.
    let (left, right, up, down) = (62.0, 112.0, 40.0, 24.0);
    let scale =
        (f64::from(size.x - left - right) / (2.0 * half)).min(f64::from(size.y - up - down) / high);
    let middle = rect.left() + left + (size.x - left - right) / 2.0;
    let at = |x: f64, z: f64| {
        egui::pos2(
            middle + (x * scale) as f32,
            rect.bottom() - down - ((z - face.foot) * scale) as f32,
        )
    };
    let end = rect.right() - 8.0;
    painter.line_segment(
        [
            egui::pos2(rect.left() + 8.0, at(0.0, face.foot).y),
            egui::pos2(end, at(0.0, face.foot).y),
        ],
        egui::Stroke::new(1.0, weak),
    );
    if face.lines.is_empty() {
        painter.line_segment(
            [at(0.0, face.foot), at(0.0, face.top)],
            egui::Stroke::new(2.0, fg),
        );
        for p in &face.points {
            painter.line_segment([at(0.0, p.z), at(p.x, p.z)], egui::Stroke::new(1.5, fg));
        }
    }
    for [a, b] in &face.lines {
        painter.line_segment(
            [at(a[0], a[1]), at(b[0], b[1])],
            egui::Stroke::new(0.8, weak),
        );
    }
    let blue = egui::Color32::from_rgb(90, 200, 220);
    for p in &face.points {
        let (top, wire) = (at(p.x, p.z), at(p.x, p.z - p.string));
        if p.string > 0.0 {
            painter.line_segment(
                [top, wire],
                egui::Stroke::new(2.0, egui::Color32::from_rgb(220, 180, 90)),
            );
        }
        painter.circle_filled(wire, 3.5, blue);
        painter.circle_stroke(top, 3.0, egui::Stroke::new(1.5, fg));
        let (anchor, shift) = match p.x < 0.0 {
            true => (egui::Align2::RIGHT_CENTER, -7.0),
            false => (egui::Align2::LEFT_CENTER, 7.0),
        };
        painter.text(
            wire + egui::vec2(shift, 0.0),
            anchor,
            &p.label,
            small.clone(),
            fg,
        );
        if p.x.abs() > 0.05 {
            painter.text(
                at(p.x / 2.0, p.z) + egui::vec2(0.0, -2.0),
                egui::Align2::CENTER_BOTTOM,
                format!("{:.1}", p.x.abs()),
                small.clone(),
                weak,
            );
        }
    }
    // The heights, one chain: ground, each level, the top.
    let mut levels: Vec<f64> = face.points.iter().map(|p| p.z).chain([face.top]).collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    let x = rect.right() - 70.0;
    let line = egui::Stroke::new(1.0, weak);
    let mut below = face.foot;
    for z in std::iter::once(face.foot).chain(levels) {
        let y = at(0.0, z).y;
        painter.line_segment([egui::pos2(x - 5.0, y), egui::pos2(x + 5.0, y)], line);
        if z > below {
            painter.line_segment([egui::pos2(x, at(0.0, below).y), egui::pos2(x, y)], line);
            let mid = (y + at(0.0, below).y) / 2.0;
            // Between two levels close to each other: no room, no number.
            if at(0.0, below).y - y > 11.0 {
                painter.text(
                    egui::pos2(x - 6.0, mid),
                    egui::Align2::RIGHT_CENTER,
                    format!("{:.1}", z - below),
                    small.clone(),
                    weak,
                );
            }
            painter.text(
                egui::pos2(x + 8.0, y),
                egui::Align2::LEFT_CENTER,
                format!("{:.1} up", z - face.foot),
                small.clone(),
                fg,
            );
        }
        below = z;
    }
}

/// What the parameter `name` is called: `level_1` as `level 1`.
fn spoken(name: &str) -> String {
    name.replace('_', " ")
}

fn sizes_ui(ui: &mut egui::Ui, s: &mut Sizes) {
    let metres = |v: &mut f64, name: &str, ui: &mut egui::Ui| {
        let r = ui.add(
            egui::DragValue::new(v)
                .speed(0.1)
                .range(0.0..=200.0)
                .max_decimals(2)
                .suffix(" m"),
        );
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    };
    let kilonewtons = |v: &mut f64, name: &str, ui: &mut egui::Ui| {
        let mut kn = *v / 1e3;
        let r = ui.add(
            egui::DragValue::new(&mut kn)
                .speed(0.05)
                .range(0.0..=100.0)
                .max_decimals(3)
                .suffix(" kN"),
        );
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
        if r.changed() {
            *v = kn * 1e3;
        }
    };
    egui::Grid::new("new-structure-sizes")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for p in &s.template.parameters {
                let name = spoken(&p.name);
                ui.label(&p.description);
                if let Some(v) = s.values.dimensions.get_mut(&p.name) {
                    metres(v, &name, ui);
                }
                ui.weak(&name);
                ui.end_row();
            }
            ui.label("insulator string: length, weight");
            ui.horizontal(|ui| {
                metres(&mut s.values.string_length, "string length", ui);
                kilonewtons(&mut s.values.string_weight, "string weight", ui);
            });
            ui.weak("from the arm to the wire");
            ui.end_row();
            if !s.template.earths.is_empty() {
                ui.label("earth wire's clamp: length, weight");
                ui.horizontal(|ui| {
                    metres(&mut s.values.earth_length, "earth wire string length", ui);
                    kilonewtons(&mut s.values.earth_weight, "earth wire string weight", ui);
                });
                ui.weak("from the peak to the wire");
                ui.end_row();
            }
        });
}

impl StructureApp {
    /// The New structure window: what to start from with its sizes, the id
    /// and name, the picture, Create… (asks where).
    pub(crate) fn new_structure_window(&mut self, ctx: &egui::Context) {
        let Some(mut n) = self.new_structure.take() else {
            return;
        };
        let mut open = true;
        let mut create_at: Option<PathBuf> = None;
        egui::Window::new("New structure")
            .collapsible(false)
            .open(&mut open)
            .default_size([960.0, 780.0])
            .vscroll(true)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "New structure", NEW_STRUCTURE_PAGE);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(470.0);
                        left(ui, &mut n, &mut create_at);
                    });
                    ui.separator();
                    ui.vertical(|ui| picture(ui, &n));
                });
            });
        if let Some(p) = create_at {
            match self.create_structure(&p, &n) {
                Ok(()) => return,
                Err(e) => n.error = Some(e),
            }
        }
        if open {
            self.new_structure = Some(n);
        }
    }
}

/// The window's left side.
fn left(ui: &mut egui::Ui, n: &mut NewStructure, create_at: &mut Option<PathBuf>) {
    ui.strong("Start from");
    let mut chosen: Option<Source> = None;
    ui.label("a shape, its dimensions changed below:");
    for (p, _, name) in &n.templates {
        let on = matches!(&n.source, Source::Template(q, _) if q == p);
        if ui
            .radio(on, name)
            .on_hover_text(p.display().to_string())
            .clicked()
        {
            chosen = Some(Source::Template(p.clone(), n.role()));
        }
    }
    ui.horizontal(|ui| {
        let on = matches!(n.source, Source::Copy(_));
        let name = match &n.copied {
            Some(c) => format!("a structure you have: {}", c.structure.name),
            None => "a structure you have…".to_owned(),
        };
        let r = ui.radio(on, name).on_hover_text(
            "A copy of a structure file under a new id: its points, body, cross-sections, \
                 joints and load cases. It is calculated anew: no result is copied",
        );
        let other = n.copied.is_some() && ui.button("Another…").clicked();
        if (r.clicked() && n.copied.is_none()) || other {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Structure", &["ohls"])
                .pick_file()
            {
                chosen = Some(Source::Copy(p));
            }
        } else if r.clicked()
            && let Some(c) = &n.copied
        {
            chosen = Some(Source::Copy(c.path.clone()));
        }
    });
    let empty = matches!(n.source, Source::Empty);
    if ui
        .radio(empty, "nothing: one attachment point 10 m up")
        .clicked()
    {
        chosen = Some(Source::Empty);
    }
    if ui
        .button("Another template file (.ohlpt)…")
        .on_hover_text("A shape of your own, from a structure template file")
        .clicked()
        && let Some(p) = rfd::FileDialog::new()
            .add_filter("Structure template", &["ohlpt"])
            .pick_file()
    {
        chosen = Some(Source::Template(p, n.role()));
    }
    if let Some(s) = chosen {
        n.choose(s);
    }
    ui.separator();
    match &n.source {
        Source::Empty => {
            ui.horizontal(|ui| {
                ui.label("kind");
                for (k, words) in KINDS {
                    ui.radio_value(&mut n.kind, k.to_owned(), words);
                }
            });
        }
        Source::Template(..) => {
            let mut role = n.role();
            ui.horizontal(|ui| {
                ui.strong("Dimensions");
                ui.label("built for");
                ui.radio_value(&mut role, Role::Suspension, "suspension")
                    .on_hover_text("Strings hanging down, the wires going through");
                ui.radio_value(&mut role, Role::Strain, "strain")
                    .on_hover_text("Strings pulled along the line, the wires ending on both sides");
            });
            if role != n.role() {
                n.set_role(role);
            }
            if let Some(s) = &mut n.sizes {
                sizes_ui(ui, s);
            }
        }
        Source::Copy(_) => {
            if let Some(c) = &n.copied {
                let t = &c.structure;
                ui.label(format!(
                    "{} attachment points, {} members, {} load cases: copied as they are, to be \
                     changed and calculated anew.",
                    t.points.len(),
                    t.members.len(),
                    t.load_cases.len()
                ));
                ui.weak(c.path.display().to_string());
            }
        }
    }
    ui.separator();
    n.name_from_source();
    egui::Grid::new("new-structure")
        .num_columns(2)
        .show(ui, |ui| {
            let tip = "Names the file too: letters, digits, - _ and .";
            ui.label("id").on_hover_text(tip);
            ui.add(egui::TextEdit::singleline(&mut n.id).desired_width(260.0))
                .on_hover_text(tip);
            ui.end_row();
            ui.label("name");
            ui.add(egui::TextEdit::singleline(&mut n.name).desired_width(320.0));
            ui.end_row();
        });
    ui.checkbox(
        &mut n.examples,
        "Copy the example cross-sections, bolts and insulators beside it (invented, to try with)",
    )
    .on_hover_text(
        "The ones shipped with OpenOHL, into Sections/, Bolts/ and Insulators/ beside the new \
         file (a file there is kept). Their values are invented: to try with, not to build with. \
         Change or replace them later (File › Import, File › Export)",
    );
    ui.checkbox(
        &mut n.starters,
        "Copy European angles, their steels and metric bolts beside it (common sizes)",
    )
    .on_hover_text(format!(
        "92 angles of steel S355 into Sections/ and 21 bolts M12 to M30 into Bolts/ beside the new \
         file (a file there is kept). {}. Channels, round tubes and other steels: the Libraries \
         panel. The other structures of that folder can choose from them too",
        crate::starters::COMPARE
    ));
    let made = text_of(n);
    if let Some(e) = n.error.as_ref().or(made.as_ref().err()) {
        error_label(ui, e.as_str());
    }
    if ui
        .add_enabled(
            made.is_ok(),
            egui::Button::new(egui::RichText::new("Create…").strong()),
        )
        .on_hover_text("Choose where to write it")
        .on_disabled_hover_text("What is written above in red first")
        .clicked()
    {
        *create_at = rfd::FileDialog::new()
            .add_filter("Structure", &["ohls"])
            .set_file_name(format!("{}.ohls", n.id.trim()))
            .save_file()
            .map(|p| p.with_extension("ohls"));
    }
}
