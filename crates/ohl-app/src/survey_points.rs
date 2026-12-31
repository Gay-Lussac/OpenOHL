// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Terrain › Survey points (O37): the survey points kept with
//! the ground surface (O28 question 1) — one point changed, points turned
//! off or on, codes changed inside an area (the whole survey, a rectangle
//! typed, or a box or lasso drawn in the plan with Alt + drag). Each Apply
//! is one session command ([`ohl_session::Command::ChangeSurvey`]): only
//! the points changed are logged, one undo takes it back; the ground and
//! the targets are made again from the points on
//! ([`Model::take_survey_change`]), so the clearance results on the ground
//! are out of date.

use eframe::egui;
use ohl_session::Command;
use ohl_session::survey::{State, StoredSurvey, SurveyChange, SurveyRow};

use crate::model::Model;

/// The page and section the window's intro opens.
pub const HELP: (&str, &str) = ("user-guide/terrain-surfaces", "survey-points");

/// The most points listed in the window (all of them are changed).
const LISTED: usize = 200;

/// Where the points changed together lie, in plan.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum AreaPick {
    /// Every point of the survey.
    #[default]
    Whole,
    /// A rectangle: lowest x, y, highest x, y, m.
    Rect([f64; 4]),
    /// A polygon drawn in the plan (a box: its four corners), m.
    Polygon(Vec<[f64; 2]>),
}

impl AreaPick {
    /// Whether plan point `x`, `y` is inside (a polygon: the even-odd
    /// rule; on a rectangle's edge: inside).
    pub fn contains(&self, x: f64, y: f64) -> bool {
        match self {
            Self::Whole => true,
            Self::Rect([a, b, c, d]) => x >= *a && x <= *c && y >= *b && y <= *d,
            Self::Polygon(p) => {
                let mut inside = false;
                let n = p.len();
                for i in 0..n {
                    let (a, b) = (p[i], p[(i + n - 1) % n]);
                    if (a[1] > y) != (b[1] > y)
                        && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]
                    {
                        inside = !inside;
                    }
                }
                inside
            }
        }
    }

    /// In words.
    pub fn words(&self) -> String {
        match self {
            Self::Whole => "the whole survey".into(),
            Self::Rect([a, b, c, d]) => format!("x {a:.2}–{c:.2} m, y {b:.2}–{d:.2} m"),
            Self::Polygon(p) => format!("the area drawn in the plan ({} corners)", p.len()),
        }
    }
}

/// Which points of the area are changed, by their state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Which {
    /// Every one.
    #[default]
    Any,
    /// Those on.
    On,
    /// Those turned off or filtered out on import.
    Left,
}

/// What the points inside the area become.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AreaAction {
    /// Turned off: in neither the terrain nor the targets.
    #[default]
    Off,
    /// Turned on.
    On,
    /// Given this code (the class scheme then sorts them).
    Code(String),
}

/// One point being changed in the window.
#[derive(Debug, Clone, PartialEq)]
pub struct PointEdit {
    /// Its place in the survey.
    pub index: usize,
    /// x, y, z as typed, m.
    pub xyz: [String; 3],
    /// Its code as typed.
    pub code: String,
    /// On.
    pub on: bool,
}

/// The window.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SurveyPointsWindow {
    /// The area.
    pub area: AreaPick,
    /// A rectangle's corners as typed: x min, y min, x max, y max.
    pub corners: [String; 4],
    /// Code patterns (`*`, `?`, separated by commas; empty: every code).
    pub codes: String,
    /// Which states.
    pub which: Which,
    /// What they become.
    pub action: AreaAction,
    /// One point being changed.
    pub edit: Option<PointEdit>,
    /// The last result, and whether it is an error.
    pub status: Option<(String, bool)>,
}

/// The places of the points of `kept` inside `area`, of a code matching
/// one of `codes` (comma-separated patterns; empty: any; a point without
/// a code matches only an empty list), in the states `which`.
pub fn inside(kept: &StoredSurvey, area: &AreaPick, codes: &str, which: Which) -> Vec<usize> {
    let patterns: Vec<&str> = codes
        .split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    kept.points
        .iter()
        .enumerate()
        .filter(|(_, p)| match which {
            Which::Any => true,
            Which::On => p.state == State::On,
            Which::Left => p.state != State::On,
        })
        .filter(|(_, p)| {
            patterns.is_empty()
                || patterns
                    .iter()
                    .any(|c| ohl_core::pattern::matches(c, p.code.trim()))
        })
        .filter(|(_, p)| area.contains(p.xyz[0], p.xyz[1]))
        .map(|(k, _)| k)
        .collect()
}

/// The changes `action` makes of the points at `places` (those it leaves
/// as they are not given).
pub fn area_changes(
    kept: &StoredSurvey,
    places: &[usize],
    action: &AreaAction,
) -> Vec<SurveyChange> {
    places
        .iter()
        .filter_map(|&k| {
            let from = kept.points.get(k)?;
            let mut to = from.clone();
            match action {
                AreaAction::Off => to.state = State::Off,
                AreaAction::On => to.state = State::On,
                AreaAction::Code(c) => c.trim().clone_into(&mut to.code),
            }
            (to != *from).then(|| SurveyChange {
                index: k as u64,
                from: from.clone(),
                to,
            })
        })
        .collect()
}

/// The change of one point as typed (`Err`: a coordinate not a number;
/// `Ok(None)`: nothing changed). A point turned on that was filtered out
/// is on; one left off keeps its state.
pub fn point_change(kept: &StoredSurvey, e: &PointEdit) -> Result<Option<SurveyChange>, String> {
    let from = kept
        .points
        .get(e.index)
        .ok_or_else(|| format!("no survey point {}", e.index + 1))?;
    let mut xyz = [0.0; 3];
    for (k, (v, name)) in e.xyz.iter().zip(["x", "y", "z"]).enumerate() {
        xyz[k] = v
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or_else(|| format!("{name} \"{v}\": a number, m"))?;
    }
    // The digits shown (mm) kept as stored when not retyped.
    for (k, v) in xyz.iter_mut().enumerate() {
        if format!("{:.3}", from.xyz[k]) == format!("{v:.3}") {
            *v = from.xyz[k];
        }
    }
    let state = match (e.on, from.state) {
        (true, _) => State::On,
        (false, State::On) => State::Off,
        (false, s) => s,
    };
    let to = SurveyRow {
        xyz,
        code: e.code.trim().to_owned(),
        line: from.line.clone(),
        state,
    };
    Ok((to != *from).then(|| SurveyChange {
        index: e.index as u64,
        from: from.clone(),
        to,
    }))
}

impl PointEdit {
    /// Point `index` of `kept` as it is.
    pub fn of(kept: &StoredSurvey, index: usize) -> Option<Self> {
        let p = kept.points.get(index)?;
        Some(Self {
            index,
            xyz: p.xyz.map(|v| format!("{v:.3}")),
            code: p.code.clone(),
            on: p.state == State::On,
        })
    }
}

fn state_words(s: State) -> &'static str {
    match s {
        State::On => "on",
        State::Off => "off",
        State::Filtered => "filtered",
    }
}

impl SurveyPointsWindow {
    /// The window, when the ground keeps survey points, else a sentence
    /// of how to get there; the command to apply (the caller applies it:
    /// one undo step), with what it does in words.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        open: &mut bool,
        model: &Model,
    ) -> Option<(String, Command)> {
        let mut out = None;
        let mut close = false;
        crate::menu::window("Survey points")
            .open(open)
            .default_width(620.0)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Survey points", HELP);
                ui.add(
                    egui::Label::new(
                        "The survey points kept with the ground surface: change one point, \
                         turn points off or on, or change their code inside an area. Each \
                         Apply is one change of the project, undone in one step.",
                    )
                    .wrap(),
                );
                ohl_ui::tool_window::label(
                    ui,
                    "more",
                    "A point turned off (or filtered out on import) is in neither the terrain \
                     nor the targets of the clearance checks; every check reading the survey \
                     says how many are left out. The ground and the coded targets are made \
                     again from the points on after each change, and the clearance results on \
                     the ground are then out of date. Alt + drag in the plan draws a box (Alt + \
                     Shift + drag: a lasso) as the area.",
                );
                let Some((name, kept)) = model.survey.as_ref().and_then(|s| s.kept.as_ref()) else {
                    ui.label(
                        "The ground is not a surface keeping survey points. Import a survey \
                         file (CSV, XYZ) in Project › Terrain › Terrain surfaces (TIN) and make \
                         it the ground (Active).",
                    );
                    close = ui.button("Close").clicked();
                    return;
                };
                let [on, off, filtered] = kept.counts();
                ui.label(format!(
                    "Surface {name}: {} points — {on} on, {off} turned off (grey rings in the \
                     plan and profile), {filtered} filtered out on import (not drawn)",
                    kept.points.len()
                ));
                ui.add_space(4.0);
                out = self.area_ui(ui, model, name, kept);
                ui.separator();
                if let Some(c) = self.point_ui(ui, name, kept) {
                    out = Some(c);
                }
                if let Some((s, bad)) = &self.status {
                    if *bad {
                        ohl_ui::messages::error_label(ui, s);
                    } else {
                        ui.label(s);
                    }
                }
                ui.separator();
                close = ui
                    .button("Close")
                    .on_hover_text("Escape: closes; what was applied stays (Undo takes it back)")
                    .clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        if close {
            *open = false;
        }
        out
    }

    /// The area part: what is inside, what it becomes, Apply.
    fn area_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        name: &str,
        kept: &StoredSurvey,
    ) -> Option<(String, Command)> {
        let _ = model;
        ohl_ui::tool_window::heading(
            ui,
            "Inside an area",
            "The points inside the area, of the codes and states chosen, are changed together \
             by one Apply.",
        );
        let mut out = None;
        ui.horizontal(|ui| {
            ui.label("Area");
            if ui
                .radio(self.area == AreaPick::Whole, "Whole survey")
                .clicked()
            {
                self.area = AreaPick::Whole;
            }
            let rect = matches!(self.area, AreaPick::Rect(_));
            if ui.radio(rect, "Rectangle").clicked() && !rect {
                self.area = self.typed_rect().unwrap_or(AreaPick::Rect([0.0; 4]));
            }
            let drawn = matches!(self.area, AreaPick::Polygon(_));
            ui.add_enabled(false, egui::RadioButton::new(drawn, "Drawn in the plan"))
                .on_disabled_hover_text(
                    "Alt + drag in the plan: a box; Alt + Shift + drag: a lasso",
                );
        });
        if matches!(self.area, AreaPick::Rect(_)) {
            ui.horizontal(|ui| {
                for (k, label) in ["x min", "y min", "x max", "y max"].iter().enumerate() {
                    ui.label(format!("{label} (m)"));
                    if ui
                        .add(egui::TextEdit::singleline(&mut self.corners[k]).desired_width(80.0))
                        .changed()
                        && let Some(r) = self.typed_rect()
                    {
                        self.area = r;
                    }
                }
            });
        }
        ui.label(egui::RichText::new(self.area.words()).small().weak());
        ui.horizontal(|ui| {
            ui.label("Codes");
            ui.add(
                egui::TextEdit::singleline(&mut self.codes)
                    .hint_text("all")
                    .desired_width(140.0),
            )
            .on_hover_text(
                "Patterns separated by commas (* any text, ? one character); empty: every code",
            );
            ui.label("Points");
            for (w, label) in [
                (Which::Any, "all"),
                (Which::On, "on"),
                (Which::Left, "off or filtered"),
            ] {
                if ui.radio(self.which == w, label).clicked() {
                    self.which = w;
                }
            }
        });
        let places = inside(kept, &self.area, &self.codes, self.which);
        ui.horizontal(|ui| {
            ui.label("Make them");
            if ui.radio(self.action == AreaAction::Off, "off").clicked() {
                self.action = AreaAction::Off;
            }
            if ui.radio(self.action == AreaAction::On, "on").clicked() {
                self.action = AreaAction::On;
            }
            let coding = matches!(self.action, AreaAction::Code(_));
            if ui.radio(coding, "of code").clicked() && !coding {
                self.action = AreaAction::Code(String::new());
            }
            if let AreaAction::Code(c) = &mut self.action {
                ui.add(egui::TextEdit::singleline(c).desired_width(100.0));
            }
        });
        let changes = area_changes(kept, &places, &self.action);
        ui.label(format!(
            "{} point(s) inside, {} of them changed by Apply",
            places.len(),
            changes.len()
        ));
        let why = (changes.is_empty()).then_some("nothing to change");
        let label = format!("Apply to {} point(s)", changes.len());
        if ui
            .add_enabled(
                why.is_none(),
                egui::Button::new(egui::RichText::new(label).strong()),
            )
            .on_disabled_hover_text(why.unwrap_or_default())
            .clicked()
        {
            let what = match &self.action {
                AreaAction::Off => "turned off".to_owned(),
                AreaAction::On => "turned on".to_owned(),
                AreaAction::Code(c) => format!("given code {}", c.trim()),
            };
            out = Some((
                format!(
                    "{} survey point(s) of {name} {what} ({})",
                    changes.len(),
                    self.area.words()
                ),
                Command::ChangeSurvey {
                    surface: name.to_owned(),
                    points: changes,
                },
            ));
        }
        // The first of them listed; a row's Edit fills the point below.
        egui::ScrollArea::vertical()
            .max_height(180.0)
            .id_salt("survey-points-list")
            .show(ui, |ui| {
                egui::Grid::new("survey-points-grid")
                    .striped(true)
                    .show(ui, |ui| {
                        for h in ["#", "x (m)", "y (m)", "z (m)", "code", "state", ""] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for &k in places.iter().take(LISTED) {
                            let p = &kept.points[k];
                            ui.label(format!("{}", k + 1));
                            for v in p.xyz {
                                ui.label(format!("{v:.3}"));
                            }
                            ui.label(&p.code);
                            ui.label(state_words(p.state));
                            if ui.small_button("Edit").clicked() {
                                self.edit = PointEdit::of(kept, k);
                            }
                            ui.end_row();
                        }
                    });
                if places.len() > LISTED {
                    ui.label(
                        egui::RichText::new(format!(
                            "the first {LISTED} of {} listed; Apply changes them all",
                            places.len()
                        ))
                        .small()
                        .weak(),
                    );
                }
            });
        out
    }

    /// The rectangle typed (none: a corner not a number, or none inside).
    fn typed_rect(&self) -> Option<AreaPick> {
        let v: Vec<f64> = self
            .corners
            .iter()
            .map(|c| c.trim().parse::<f64>().ok().filter(|x| x.is_finite()))
            .collect::<Option<_>>()?;
        (v[0] < v[2] && v[1] < v[3]).then(|| AreaPick::Rect([v[0], v[1], v[2], v[3]]))
    }

    /// One point: its coordinates, code and whether it is on.
    fn point_ui(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        kept: &StoredSurvey,
    ) -> Option<(String, Command)> {
        ohl_ui::tool_window::heading(
            ui,
            "One point",
            "Its coordinates (m, the project's system), its code and whether it is on. Edit in \
             a row of the list above fills it.",
        );
        let Some(e) = &mut self.edit else {
            ui.label(
                egui::RichText::new("Edit in a row of the list picks a point")
                    .small()
                    .weak(),
            );
            return None;
        };
        let mut out = None;
        ui.horizontal(|ui| {
            ui.label(format!("Point {}", e.index + 1));
            for (k, label) in ["x", "y", "z"].iter().enumerate() {
                ui.label(format!("{label} (m)"));
                ui.add(egui::TextEdit::singleline(&mut e.xyz[k]).desired_width(90.0));
            }
            ui.label("code");
            ui.add(egui::TextEdit::singleline(&mut e.code).desired_width(70.0));
            ui.checkbox(&mut e.on, "on");
        });
        let change = point_change(kept, e);
        if let Err(err) = &change {
            ohl_ui::messages::error_label(ui, err);
        }
        let ready = matches!(change, Ok(Some(_)));
        if ui
            .add_enabled(
                ready,
                egui::Button::new(egui::RichText::new("Apply to the point").strong()),
            )
            .on_disabled_hover_text("nothing changed, or a value not a number")
            .clicked()
            && let Ok(Some(c)) = change
        {
            out = Some((
                format!("survey point {} of {name} changed", e.index + 1),
                Command::ChangeSurvey {
                    surface: name.to_owned(),
                    points: vec![c],
                },
            ));
        }
        out
    }

    /// The area drawn in the plan (a box or a lasso, m) taken as the area.
    pub fn take_area(&mut self, polygon: Vec<[f64; 2]>) {
        if polygon.len() >= 3 {
            self.area = AreaPick::Polygon(polygon);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept() -> StoredSurvey {
        let row = |x: f64, y: f64, code: &str, state| SurveyRow {
            xyz: [x, y, 400.0],
            code: code.into(),
            line: String::new(),
            state,
        };
        StoredSurvey {
            points: vec![
                row(0.0, 0.0, "GND", State::On),
                row(10.0, 0.0, "ROAD1", State::On),
                row(10.0, 10.0, "GND", State::Off),
                row(0.0, 10.0, "", State::Filtered),
                row(5.0, 5.0, "ROAD2", State::On),
            ],
            max_edge: None,
        }
    }

    #[test]
    fn points_inside_an_area_by_code_and_state() {
        let k = kept();
        assert_eq!(
            inside(&k, &AreaPick::Whole, "", Which::Any),
            [0, 1, 2, 3, 4]
        );
        assert_eq!(inside(&k, &AreaPick::Whole, "road*", Which::Any), [1, 4]);
        assert_eq!(inside(&k, &AreaPick::Whole, "", Which::Left), [2, 3]);
        let r = AreaPick::Rect([-1.0, -1.0, 6.0, 6.0]);
        assert_eq!(inside(&k, &r, "", Which::On), [0, 4]);
        // A triangle drawn: (5, 5) inside, the corners (10, 10) not.
        let t = AreaPick::Polygon(vec![[-1.0, -1.0], [12.0, -1.0], [-1.0, 12.0]]);
        assert_eq!(inside(&k, &t, "", Which::Any), [0, 1, 3, 4]);
    }

    #[test]
    fn area_changes_give_only_the_points_changed() {
        let k = kept();
        let all = inside(&k, &AreaPick::Whole, "", Which::Any);
        let off = area_changes(&k, &all, &AreaAction::Off);
        assert_eq!(off.len(), 4, "the point off already left out");
        assert!(off.iter().all(|c| c.to.state == State::Off));
        let on = area_changes(&k, &all, &AreaAction::On);
        assert_eq!(on.iter().map(|c| c.index).collect::<Vec<_>>(), [2, 3]);
        let code = area_changes(&k, &[1, 4], &AreaAction::Code(" BLD ".into()));
        assert!(
            code.iter()
                .all(|c| c.to.code == "BLD" && c.to.state == State::On)
        );
    }

    #[test]
    fn one_point_changed_as_typed() {
        let k = kept();
        let mut e = PointEdit::of(&k, 1).unwrap();
        assert_eq!(point_change(&k, &e).unwrap(), None, "as it is");
        e.xyz[2] = "401.25".into();
        e.on = false;
        let c = point_change(&k, &e).unwrap().unwrap();
        assert_eq!(c.to.xyz, [10.0, 0.0, 401.25]);
        assert_eq!(c.to.state, State::Off);
        e.xyz[0] = "ten".into();
        assert!(point_change(&k, &e).is_err());
        // A filtered point left unticked stays filtered; ticked: on.
        let mut f = PointEdit::of(&k, 3).unwrap();
        f.code = "GND".into();
        assert_eq!(
            point_change(&k, &f).unwrap().unwrap().to.state,
            State::Filtered
        );
        f.on = true;
        assert_eq!(point_change(&k, &f).unwrap().unwrap().to.state, State::On);
    }
}
