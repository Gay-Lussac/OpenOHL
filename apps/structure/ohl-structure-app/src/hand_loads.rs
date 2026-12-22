// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Loads without a line** (2026-12-21): one window that makes the load
//! cases of a structure that stands in no line yet. One table, a row per
//! kind of wire: its attachment points, and either the numbers of the line
//! (weight, width, wind span, weight span, tension —
//! [`ohl_structure_loads::WireLoad`]) or the forces themselves; the forces
//! per point are shown in the row as they are typed. Written as point loads
//! of an ordinary load case, wind from both sides at once; said to be typed
//! by hand in the results and the report
//! ([`ohl_structure_loads::typed_by_hand`]).

use eframe::egui;
use ohl_structure_edit as edit;
use ohl_structure_loads::{
    BodyWindLoad, Direction, LineValues, LoadCaseRecipe, OwnLoads, Pick, PointLoad, Pull, Side,
    StructureLoadCases, WindFrom, WireLoad, parse_sets, targets,
};
use ohl_structures::StructureType;

use crate::app::StructureApp;

/// The window's title.
pub const TITLE: &str = "Loads without a line";

/// Its section of the manual.
pub const PAGE: (&str, &str) = ("user-guide/structure-loads", "loads-without-a-line");

/// One kind of wire.
#[derive(Debug, Clone, PartialEq)]
pub struct WireRow {
    /// The attachment points: set numbers, ranges, or labels.
    pub at: String,
    /// The numbers of the line.
    pub wire: WireLoad,
    /// The forces typed instead: right, ahead, down, N.
    pub typed: Option<[f64; 3]>,
}

/// The window.
#[derive(Debug, Clone, PartialEq)]
pub struct HandLoads {
    /// The case's name.
    pub name: String,
    /// The wind on the wires, Pa.
    pub wind: f64,
    /// The wind on the body, Pa (none: as on the wires).
    pub body_wind: Option<f64>,
    /// Another case with the wind from the other side.
    pub both_sides: bool,
    /// The line's angle, degrees, positive to the right.
    pub angle: f64,
    /// Factor on every force of the wires and on the wind on the body.
    pub factor: f64,
    /// Factor on the structure's own weight.
    pub self_weight: f64,
    /// The wires.
    pub rows: Vec<WireRow>,
    /// What was last added.
    pub said: Option<String>,
}

impl HandLoads {
    /// For structure `t`: a row per kind of string, with its weight and
    /// its wind area.
    pub fn new(t: &StructureType) -> Self {
        let mut rows: Vec<(Option<Side>, Vec<String>, WireRow)> = Vec::new();
        for x in targets(t, &LineValues::default()) {
            if x.sets.is_empty() {
                continue;
            }
            let strings = || t.strings.iter().filter(|s| s.top == x.label);
            let weight: f64 = strings().filter_map(|s| s.weight).map(|w| w.si()).sum();
            let area: f64 = strings().filter_map(|s| s.wind_area).map(|w| w.si()).sum();
            let same = rows.iter_mut().find(|r| {
                r.0 == x.side && r.2.wire.string_weight == weight && r.2.wire.string_area == area
            });
            match same {
                Some(r) => r.1.push(x.label),
                None => rows.push((
                    x.side,
                    vec![x.label],
                    WireRow {
                        at: String::new(),
                        wire: WireLoad {
                            string_weight: weight,
                            string_area: area,
                            pull: match x.side {
                                Some(Side::Ahead) => Pull::Ahead,
                                Some(Side::Back) => Pull::Back,
                                None => Pull::Both,
                            },
                            ..WireLoad::default()
                        },
                        typed: None,
                    },
                )),
            }
        }
        Self {
            name: "Wind".into(),
            wind: 0.0,
            body_wind: None,
            both_sides: true,
            angle: 0.0,
            factor: 1.0,
            self_weight: 1.0,
            rows: rows
                .into_iter()
                .map(|(_, labels, r)| WireRow {
                    at: labels.join(", "),
                    ..r
                })
                .collect(),
            said: None,
        }
    }

    /// The force of row `r` at each of its points, wind blowing `to` (+1:
    /// to the right, −1: to the left), unfactored: right, ahead, down.
    fn force(&self, r: &WireRow, to: f64) -> [f64; 3] {
        match r.typed {
            // Typed forces go with the wind: from the other side mirrored.
            Some([right, ahead, down]) => [right * to, ahead, down],
            None => r.wire.force(self.wind * to, self.angle.to_radians()),
        }
    }

    /// The sides the wind blows to: one case each.
    fn sides(&self) -> Vec<f64> {
        let wind = self.wind > 0.0
            || self.body_wind.is_some_and(|p| p > 0.0)
            || self
                .rows
                .iter()
                .any(|r| r.typed.is_some_and(|f| f[0] != 0.0));
        match self.both_sides && wind {
            true => vec![1.0, -1.0],
            false => vec![1.0],
        }
    }

    /// The load cases, or what lacks.
    pub fn cases(&self, t: &StructureType) -> Result<Vec<LoadCaseRecipe>, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("a name for the load case".into());
        }
        let mut at = Vec::new();
        for r in &self.rows {
            at.push(points_of(t, &r.at)?);
        }
        let sides = self.sides();
        let body = self.body_wind.unwrap_or(self.wind);
        let mut out = Vec::new();
        for to in &sides {
            let from = match *to > 0.0 {
                true => WindFrom::Left,
                false => WindFrom::Right,
            };
            let mut c = LoadCaseRecipe::new(&match sides.len() {
                2 => format!("{name}, {}", from.words()),
                _ => name.to_owned(),
            });
            c.description = format!(
                "{}{}",
                ohl_structure_loads::TYPED_BY_HAND[..1].to_uppercase(),
                &ohl_structure_loads::TYPED_BY_HAND[1..]
            );
            let mut own = OwnLoads {
                self_weight: Some(self.self_weight),
                ..OwnLoads::default()
            };
            if body > 0.0 {
                own.wind.push(BodyWindLoad {
                    from,
                    pressure: Some(body),
                    pressure_of: None,
                    factor: self.factor,
                    ..BodyWindLoad::new(from)
                });
            }
            for (r, labels) in self.rows.iter().zip(&at) {
                let f = self.force(r, *to).map(|x| x * self.factor);
                let note = match r.typed {
                    Some(_) => "forces typed".to_owned(),
                    None => format!(
                        "{}{}",
                        r.wire.words(self.wind * to, self.angle.to_radians()),
                        match self.factor == 1.0 {
                            true => String::new(),
                            false => format!("; × {}", self.factor),
                        }
                    ),
                };
                let ways = [
                    (Direction::Right, Direction::Left),
                    (Direction::Ahead, Direction::Back),
                    (Direction::Down, Direction::Up),
                ];
                for (v, (plus, minus)) in f.into_iter().zip(ways) {
                    // Away from zero to the newton: never less than worked out.
                    let n = (v.abs() - 1e-6).ceil();
                    if n >= 1.0 {
                        own.point.push(PointLoad {
                            value: n,
                            direction: if v > 0.0 { plus } else { minus },
                            points: Some(Pick::These(labels.clone())),
                            sets: Vec::new(),
                            phases: Vec::new(),
                            note: note.clone(),
                        });
                    }
                }
            }
            if own.point.is_empty() {
                return Err(
                    "a force at a point: a weight and a weight span, or the forces themselves"
                        .into(),
                );
            }
            c.structure = Some(own);
            out.push(c);
        }
        Ok(out)
    }

    /// Points with a wire that no row names.
    fn left_out(&self, t: &StructureType) -> Vec<String> {
        let named: Vec<String> = self
            .rows
            .iter()
            .filter_map(|r| points_of(t, &r.at).ok())
            .flatten()
            .collect();
        targets(t, &LineValues::default())
            .into_iter()
            .filter(|x| !x.sets.is_empty() && !named.contains(&x.label))
            .map(|x| x.label)
            .collect()
    }
}

/// The attachment points `typed` names: labels, set numbers and ranges.
pub fn points_of(t: &StructureType, typed: &str) -> Result<Vec<String>, String> {
    let all = targets(t, &LineValues::default());
    let mut out: Vec<String> = Vec::new();
    for word in typed
        .split([';', ','])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let found: Vec<String> = if all.iter().any(|x| x.label == word) {
            vec![word.to_owned()]
        } else {
            let sets = parse_sets(word).map_err(|_| {
                format!("\"{word}\" is no attachment point, set number or range of sets (1-6)")
            })?;
            for s in &sets {
                if !all.iter().any(|x| x.sets.contains(s)) {
                    return Err(format!("no attachment point carries set {s}"));
                }
            }
            all.iter()
                .filter(|x| x.sets.iter().any(|s| sets.contains(s)))
                .map(|x| x.label.clone())
                .collect()
        };
        for l in found {
            if !out.contains(&l) {
                out.push(l);
            }
        }
    }
    match out.is_empty() {
        true => Err("the attachment points of a row: sets (1-6) or labels".into()),
        false => Ok(out),
    }
}

/// A number with its unit: shown and typed in `unit`, kept in SI.
fn number(
    ui: &mut egui::Ui,
    v: &mut f64,
    unit: f64,
    (suffix, decimals): (&str, usize),
    range: std::ops::RangeInclusive<f64>,
    name: &str,
    tip: &str,
) {
    let mut x = *v / unit;
    let speed = match decimals {
        0 => 1.0,
        1 => 0.1,
        _ => 0.02,
    };
    let r = ui
        .add(
            egui::DragValue::new(&mut x)
                .speed(speed)
                .max_decimals(decimals)
                .range(range)
                .suffix(suffix),
        )
        .on_hover_text(tip);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if r.changed() {
        *v = x * unit;
    }
}

const COLUMNS: [(&str, &str); 9] = [
    (
        "at",
        "The attachment points of this wire: set numbers (1, 2), a range (1-6), or the points' \
         labels. Every point named gets the row's forces",
    ),
    (
        "weight N/m",
        "Weight per metre of everything that hangs there (the whole bundle), with its ice",
    ),
    (
        "width mm",
        "What the wind blows on: the wire's diameter with its ice, times the wires of the bundle",
    ),
    ("wind span m", "Half the span back and half the span ahead"),
    (
        "weight span m",
        "From the lowest point of the wire back to the lowest point ahead; negative: it pulls up",
    ),
    (
        "tension kN",
        "The horizontal tension of the whole bundle in this load case",
    ),
    (
        "pulls",
        "Both sides: back and ahead alike, only the line's angle is left. One side: a dead end, \
         or a broken wire",
    ),
    (
        "string kN; m²",
        "The insulator string: its weight and the area the wind blows on",
    ),
    (
        "each point: right; ahead; down kN",
        "What Add the case writes at every point of the row, with the factor. Tick to type the \
         forces themselves",
    ),
];

fn rows_ui(ui: &mut egui::Ui, w: &mut HandLoads) {
    let mut gone = None;
    let n = w.rows.len();
    let shown: Vec<[f64; 3]> = w
        .rows
        .iter()
        .map(|r| w.force(r, 1.0).map(|x| x * w.factor))
        .collect();
    egui::ScrollArea::horizontal()
        .id_salt("hand-loads-rows")
        .show(ui, |ui| {
            egui::Grid::new("hand-loads")
                .striped(true)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    for (h, tip) in COLUMNS {
                        crate::style::header(ui, h, tip);
                    }
                    ui.label("");
                    ui.end_row();
                    for (k, r) in w.rows.iter_mut().enumerate() {
                        ui.add(egui::TextEdit::singleline(&mut r.at).desired_width(110.0))
                            .on_hover_text(COLUMNS[0].1);
                        let x = &mut r.wire;
                        ui.add_enabled_ui(r.typed.is_none(), |ui| {
                            let r = 0.0..=2_000.0;
                            number(ui, &mut x.weight, 1.0, ("", 2), r, "weight", COLUMNS[1].1);
                        });
                        ui.add_enabled_ui(r.typed.is_none(), |ui| {
                            let r = 0.0..=1_000.0;
                            number(ui, &mut x.width, 1e-3, ("", 1), r, "width", COLUMNS[2].1);
                        });
                        ui.add_enabled_ui(r.typed.is_none(), |ui| {
                            let r = 0.0..=5_000.0;
                            number(
                                ui,
                                &mut x.wind_span,
                                1.0,
                                ("", 0),
                                r,
                                "wind span",
                                COLUMNS[3].1,
                            );
                        });
                        ui.add_enabled_ui(r.typed.is_none(), |ui| {
                            let r = -5_000.0..=5_000.0;
                            let c = COLUMNS[4].1;
                            number(ui, &mut x.weight_span, 1.0, ("", 0), r, "weight span", c);
                        });
                        ui.add_enabled_ui(r.typed.is_none(), |ui| {
                            let r = 0.0..=2_000.0;
                            number(ui, &mut x.tension, 1e3, ("", 1), r, "tension", COLUMNS[5].1);
                        });
                        ui.add_enabled_ui(r.typed.is_none(), |ui| {
                            egui::ComboBox::from_id_salt(("hand-pull", k))
                                .selected_text(x.pull.words())
                                .width(90.0)
                                .show_ui(ui, |ui| {
                                    for p in Pull::ALL {
                                        ui.selectable_value(&mut x.pull, p, p.words());
                                    }
                                })
                                .response
                                .on_hover_text(COLUMNS[6].1);
                        });
                        ui.add_enabled_ui(r.typed.is_none(), |ui| {
                            ui.horizontal(|ui| {
                                let c = COLUMNS[7].1;
                                let r = 0.0..=100.0;
                                number(
                                    ui,
                                    &mut x.string_weight,
                                    1e3,
                                    ("", 2),
                                    r.clone(),
                                    "string weight",
                                    c,
                                );
                                number(ui, &mut x.string_area, 1.0, ("", 2), r, "string area", c);
                            });
                        });
                        ui.horizontal(|ui| {
                            let mut own = r.typed.is_some();
                            if ui
                                .checkbox(&mut own, "")
                                .on_hover_text(
                                    "Type the forces at each point instead of working them out \
                                     (the factor still multiplies them)",
                                )
                                .changed()
                            {
                                r.typed =
                                    own.then(|| shown[k].map(|x| (x / w.factor.max(1e-9)).round()));
                            }
                            match &mut r.typed {
                                Some(f) => {
                                    for (v, name) in f.iter_mut().zip(["right", "ahead", "down"]) {
                                        let r = -5_000.0..=5_000.0;
                                        let tip = "kN at each point (negative: the other way)";
                                        number(ui, v, 1e3, ("", 2), r, name, tip);
                                    }
                                }
                                None => {
                                    ui.strong(
                                        shown[k].map(|x| format!("{:.2}", x / 1e3)).join("; "),
                                    );
                                }
                            }
                        });
                        if ui
                            .add_enabled(n > 1, egui::Button::new("×"))
                            .on_hover_text("Remove this row")
                            .clicked()
                        {
                            gone = Some(k);
                        }
                        ui.end_row();
                    }
                });
        });
    if let Some(k) = gone {
        w.rows.remove(k);
    }
    if ui
        .button("+ Wire")
        .on_hover_text(
            "Another row: a point named in two rows gets both. Split a row for a broken wire: \
             its point alone, pulling on one side only",
        )
        .clicked()
    {
        let mut r = w.rows.last().cloned().unwrap_or(WireRow {
            at: String::new(),
            wire: WireLoad::default(),
            typed: None,
        });
        r.at.clear();
        w.rows.push(r);
    }
}

impl StructureApp {
    /// Opens the window.
    pub(crate) fn open_hand_loads(&mut self) {
        if let Some(f) = &self.file {
            self.hand_loads = Some(HandLoads::new(f.structure()));
        }
    }

    /// The window.
    pub(crate) fn hand_loads_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.hand_loads.take() else {
            return;
        };
        let Some(f) = &self.file else {
            return;
        };
        let t = f.structure_arc();
        let there: Vec<String> = edit::load_cases(f.doc())
            .iter()
            .map(|c| c.get("name").to_owned())
            .collect();
        let made = w.cases(&t);
        let mut open = true;
        let mut pressed = None;
        egui::Window::new(TITLE)
            .open(&mut open)
            .collapsible(false)
            .default_size([960.0, 420.0])
            .vscroll(true)
            .default_pos([20.0, 90.0])
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(
                    ui,
                    "What the wires do to the structure, from the numbers of a line that is not \
                     drawn yet, or typed. One load case at a time.",
                    "Written as an ordinary load case that you can change in the Load case \
                     editor; the results and the report say that it was typed by hand, not from \
                     a line. When the structure stands in a line, the line's own load cases take \
                     its place. The program adds no factor and proposes no wind or ice: they are \
                     those of the rules you design to.",
                    "hand-loads",
                    || crate::help::open_section(PAGE.0, PAGE.1),
                );
                egui::Grid::new("hand-loads-case")
                    .num_columns(4)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Load case");
                        ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(200.0));
                        let tip = "The line's change of direction here; positive: it turns to the \
                                   right, and its wires then pull to the right";
                        ui.label("Line angle").on_hover_text(tip);
                        number(
                            ui,
                            &mut w.angle,
                            1.0,
                            ("°", 1),
                            -180.0..=180.0,
                            "Line angle",
                            tip,
                        );
                        ui.end_row();
                        let tip = "Pressure across the line on the wires and strings, with the \
                                   drag coefficient in it. 0: a case without wind";
                        ui.label("Wind on the wires").on_hover_text(tip);
                        number(
                            ui,
                            &mut w.wind,
                            1.0,
                            (" Pa", 0),
                            0.0..=10_000.0,
                            "Wind on the wires",
                            tip,
                        );
                        let tip = "Pressure across the line on the structure itself (its shape's \
                                   drag is worked out by the program)";
                        ui.label("Wind on the structure").on_hover_text(tip);
                        ui.horizontal(|ui| {
                            let mut same = w.body_wind.is_none();
                            if ui.checkbox(&mut same, "as on the wires").changed() {
                                w.body_wind = (!same).then_some(w.wind);
                            }
                            if let Some(p) = &mut w.body_wind {
                                let r = 0.0..=10_000.0;
                                number(ui, p, 1.0, (" Pa", 0), r, "Wind on the structure", tip);
                            }
                        });
                        ui.end_row();
                        let tip = "Multiplies every force of the wires and the wind on the \
                                   structure. 1: as typed, for loads that have their factors in \
                                   them already";
                        ui.label("Factor on the loads").on_hover_text(tip);
                        number(ui, &mut w.factor, 1.0, ("", 2), 0.01..=10.0, "Factor", tip);
                        let tip = "Multiplies the structure's own weight";
                        ui.label("Factor on its own weight").on_hover_text(tip);
                        number(
                            ui,
                            &mut w.self_weight,
                            1.0,
                            ("", 2),
                            0.0..=10.0,
                            "Factor on its own weight",
                            tip,
                        );
                        ui.end_row();
                    });
                ui.checkbox(
                    &mut w.both_sides,
                    "Another case with the wind from the other side",
                )
                .on_hover_text(
                    "At an angle the wind from one side adds to the pull of the wires, from \
                         the other it works against it: both cases are needed to be on the safe \
                         side. Forces typed to the right are turned to the left in it",
                );
                ui.add_space(6.0);
                rows_ui(ui, &mut w);
                let mut warn = |text: String| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text).color(ui.visuals().warn_fg_color),
                        )
                        .wrap(),
                    );
                };
                let left = w.left_out(&t);
                if !left.is_empty() {
                    warn(format!("No load at {}: in no row.", left.join(", ")));
                }
                if !w.both_sides && w.wind > 0.0 {
                    warn(
                        "NOT ON THE SAFE SIDE: wind from the left only. From the right the wires \
                         and the structure can govern elsewhere; tick the other side, or add that \
                         case too."
                            .into(),
                    );
                }
                if w.rows.iter().any(|r| {
                    r.typed.is_none() && r.wire.tension == 0.0 && r.wire.pull != Pull::Both
                }) {
                    warn("Pulls on one side, but no tension is typed.".into());
                }
                if w.rows
                    .iter()
                    .any(|r| r.typed.is_none() && r.wire.string_weight == 0.0)
                {
                    warn(
                        "An insulator string has no weight here: type it, its weight hangs on the \
                         arm too."
                            .into(),
                    );
                }
                if w.angle != 0.0
                    && w.rows
                        .iter()
                        .any(|r| r.typed.is_none() && r.wire.tension == 0.0)
                {
                    warn("The line turns, but a wire has no tension typed: its pull is 0.".into());
                }
                let made = &made;
                match made {
                    Err(e) => {
                        ui.weak(format!("Still needed: {e}."));
                    }
                    Ok(cases) => {
                        for c in cases {
                            let own = c.structure.as_ref();
                            let mut sum = [0.0; 3];
                            for p in own.iter().flat_map(|o| &o.point) {
                                let n = match &p.points {
                                    Some(Pick::These(v)) => v.len() as f64,
                                    _ => 0.0,
                                };
                                let d = p.direction.table_vector();
                                for k in 0..3 {
                                    sum[k] += p.value * n * d[k];
                                }
                            }
                            ui.label(format!(
                                "{}\"{}\": all wires together {:.1} kN across, {:.1} kN along, \
                                 {:.1} kN down",
                                match there.contains(&c.name) {
                                    true => "Replaces ",
                                    false => "",
                                },
                                c.name,
                                sum[0] / 1e3,
                                sum[1] / 1e3,
                                sum[2] / 1e3,
                            ));
                        }
                    }
                }
                if let Some(s) = &w.said {
                    ui.colored_label(crate::app::ok_color(ui), s);
                }
                pressed = ohl_ui::tool_window::buttons(
                    ui,
                    match made.as_ref().map_or(1, Vec::len) {
                        2 => "Add the two cases",
                        _ => "Add the case",
                    },
                    made.is_ok(),
                    made.as_ref().err().map(String::as_str),
                    ohl_ui::tool_window::Keys::Escape,
                );
            });
        use ohl_ui::tool_window::Pressed;
        match (pressed, made) {
            (Some(Pressed::Action), Ok(cases)) => self.add_hand_cases(&mut w, cases),
            (Some(Pressed::Cancel), _) => open = false,
            _ => {}
        }
        if open {
            self.hand_loads = Some(w);
        }
    }

    /// The cases written: one undo step; the window stays for the next.
    fn add_hand_cases(&mut self, w: &mut HandLoads, cases: Vec<LoadCaseRecipe>) {
        let Some(f) = &mut self.file else {
            return;
        };
        let names: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
        let text = StructureLoadCases::new("", cases).to_toml();
        match f.edit(&format!("load case {}", w.name.trim()), |doc, _| {
            edit::merge_load_cases(doc, &text)
        }) {
            Ok(_) => {
                self.loads.recipe = edit::load_cases(f.doc())
                    .iter()
                    .position(|c| c.get("name") == names[0])
                    .unwrap_or(0);
                self.loads.shown = Some(names[0].clone());
                w.said = Some(format!(
                    "✔ Added: {}. Change the name and the values for the next case (ice, a broken \
                     wire); Cancel closes, what is added stays.",
                    names.join("; ")
                ));
                self.message = Some((format!("load cases added: {}", names.join("; ")), false));
            }
            Err(e) => self.message = Some((e, true)),
        }
    }
}
