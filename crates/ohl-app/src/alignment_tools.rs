// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The windows of the alignment tools: the coordinates of a point placed
//! where nothing to take is near, or typed without a click (E, N and height
//! required; the height offered is the ground's at the E and N given, until
//! somebody types one: 2026-12-31), the route a new alignment belongs to (Enter; a route
//! is offered to be made when there is none), and the routes dropdown of
//! tick boxes with "+ New route…" used wherever routes are chosen.

use eframe::egui;
use ohl_line::Line;

/// What a point typed in the coordinate window is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordFor {
    /// The next point of the alignment being laid out.
    NewAlignment,
    /// A new point (Add alignment point): on no alignment, or put
    /// between the two closest points of the nearest alignment.
    AddAlignment,
    /// A point of the Edit alignment tool's new stretch.
    Reroute,
}

/// The coordinate window: where nothing to snap to was clicked.
#[derive(Debug, Clone, PartialEq)]
pub struct CoordDialog {
    /// What the point is for.
    pub purpose: CoordFor,
    /// East, north, height, as typed.
    pub text: [String; 3],
    /// Add alignment point: put between the two closest points of the
    /// nearest alignment (unticked: on no alignment).
    pub connect: bool,
    /// Tied under this structure (snapped onto it); untied, the
    /// coordinates can be typed.
    pub structure: Option<String>,
    /// How it was opened.
    from: Opened,
    /// The height last offered, as text, and the E and N it stands for, as
    /// text: another height in the field was typed by somebody.
    offered: Option<([String; 2], String)>,
    /// What there is to say about the height offered.
    said: Offer,
}

/// The width of the windows here, points.
const WIDTH: f32 = 380.0;

/// How the coordinate window was opened.
#[derive(Debug, Clone, PartialEq)]
enum Opened {
    /// A click where there was nothing to take.
    Click,
    /// Type coordinates….
    Typed,
    /// A click on something with a place of its own: what.
    Object(String),
}

/// The height the coordinate window offers.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Offer {
    /// Nothing looked for yet, or the place of what was clicked.
    #[default]
    None,
    /// The ground's there, m.
    Ground(f64),
    /// The ground does not reach there.
    Outside,
    /// The project has no ground.
    NoGround,
    /// The ground there is being made.
    Making,
    /// It could not be made: why.
    Failed(String),
}

impl Offer {
    /// What the window says, and whether something is to be done about it.
    fn words(&self) -> Option<(String, bool)> {
        Some(match self {
            Offer::None => return None,
            Offer::Ground(_) => ("The height is the ground's at this E and N.".into(), false),
            Offer::Outside => (
                "The ground does not reach this E and N: type the height.".into(),
                true,
            ),
            Offer::NoGround => (
                "The project has no ground surface: type the height.".into(),
                true,
            ),
            Offer::Making => ("Making the ground there for its height…".into(), false),
            Offer::Failed(why) => (
                format!("The ground there could not be made ({why}): type the height."),
                true,
            ),
        })
    }
}

fn written(v: f64) -> String {
    format!("{v:.3}")
}

/// The number written in `t` (an apostrophe between the thousands is read).
fn number(t: &str) -> Option<f64> {
    let t = t.trim().replace('\'', "");
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

impl CoordDialog {
    /// For a click at `at`: its E and N, the height still to be offered
    /// ([`CoordDialog::offer`]); without one, for coordinates to be typed.
    pub fn new(purpose: CoordFor, at: Option<[f64; 3]>) -> Self {
        Self {
            purpose,
            text: match at {
                Some(p) => [written(p[0]), written(p[1]), String::new()],
                None => Default::default(),
            },
            connect: false,
            structure: None,
            from: at.map_or(Opened::Typed, |_| Opened::Click),
            offered: None,
            said: Offer::None,
        }
    }

    /// For a click on `what`, which is at `p`.
    pub fn on(purpose: CoordFor, p: [f64; 3], what: String) -> Self {
        let text = p.map(written);
        let offered = Some(([text[0].clone(), text[1].clone()], text[2].clone()));
        Self {
            text,
            offered,
            from: Opened::Object(what),
            ..Self::new(purpose, None)
        }
    }

    /// Whether somebody typed the height (an empty one is none).
    fn height_typed(&self) -> bool {
        let t = self.text[2].trim();
        !t.is_empty() && self.offered.as_ref().is_none_or(|o| o.1 != self.text[2])
    }

    /// The E and N the ground's height is to be offered at: those in the
    /// window, where it was not offered there yet and nobody typed one.
    pub fn height_wanted(&self) -> Option<[f64; 2]> {
        let [e, n, _] = &self.text;
        let there = |o: &([String; 2], String)| o.0[0] == *e && o.0[1] == *n;
        if self.structure.is_some()
            || self.height_typed()
            || self.offered.as_ref().is_some_and(there)
        {
            return None;
        }
        Some([number(e)?, number(n)?])
    }

    /// The height offered at the E and N in the window
    /// ([`CoordDialog::height_wanted`]).
    pub fn offer(&mut self, o: Offer) {
        self.text[2] = match o {
            Offer::Ground(z) => written(z),
            _ => String::new(),
        };
        if o == Offer::Making {
            // (Still wanted; what stands there is no height typed.)
            self.offered = None;
        } else {
            let [e, n, h] = self.text.clone();
            self.offered = Some(([e, n], h));
        }
        self.said = o;
    }

    /// What the window says about its height.
    fn height_words(&self) -> Option<(String, bool)> {
        if self.structure.is_some() || self.height_typed() {
            return None;
        }
        // (The E or N changed to no number: nothing stands for it.)
        number(&self.text[0]).and(number(&self.text[1]))?;
        self.said.words()
    }

    /// The point, or why not (each value required, a number).
    pub fn point(&self) -> Result<[f64; 3], String> {
        let mut out = [0.0; 3];
        for (k, name) in ["E", "N", "height"].into_iter().enumerate() {
            let t = self.text[k].trim();
            if t.is_empty() {
                return Err(format!("{name} is required"));
            }
            out[k] = number(t).ok_or_else(|| format!("{name}: \"{t}\" is not a number"))?;
        }
        Ok(out)
    }

    /// The window's title.
    pub fn title(&self) -> &'static str {
        match self.purpose {
            CoordFor::AddAlignment => "New alignment point",
            _ => "Point coordinates",
        }
    }

    /// The window; the point when applied, `Err(())` when cancelled.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        window: egui::Window<'_>,
    ) -> Option<Result<[f64; 3], ()>> {
        let mut out = None;
        let mut open = true;
        let add = self.purpose == CoordFor::AddAlignment;
        window.open(&mut open).show(ctx, |ui| {
            ui.set_max_width(WIDTH);
            let tool = match self.purpose {
                CoordFor::AddAlignment => crate::tools::Tool::AddAlignment,
                CoordFor::Reroute => crate::tools::Tool::EditAlignment,
                _ => crate::tools::Tool::NewAlignment,
            };
            let what = match (&self.from, add) {
                (Opened::Object(what), _) => format!(
                    "The coordinates are those of what you clicked: {what}. Check them, then \
                     Add the point."
                ),
                (Opened::Typed, _) => "Type the point's E and N, then Add the point.".to_owned(),
                (Opened::Click, true) => "Where the new alignment point goes: check its \
                                        coordinates, or type others, then Add the point."
                    .to_owned(),
                (Opened::Click, false) => "E and N are where you clicked on the ground. Check \
                                         them, or type others, then Add the point."
                    .to_owned(),
            };
            crate::tool_ui::intro_of(
                ui,
                &what,
                "All three are needed. The height offered is that of the ground at the E and \
                 N in the window and follows them, until you type one; where there is no \
                 ground none is offered. An alignment point, a structure or a LiDAR point \
                 drawn (a survey point too, with Edit › Snap › Survey points) that you \
                 click gives its own coordinates.",
                tool,
            );
            if let Some(st) = self.structure.clone() {
                let mut tied = true;
                ui.checkbox(&mut tied, format!("tied under {st} (it follows it)"));
                if !tied {
                    self.structure = None;
                }
            }
            let typed = self.structure.is_none();
            let mut fields = [None; 3];
            egui::Grid::new("coord-dialog")
                .num_columns(2)
                .show(ui, |ui| {
                    for (k, name) in ["E (m)", "N (m)", "height (m)"].into_iter().enumerate() {
                        ui.label(name);
                        let field = ui.add_enabled(
                            typed,
                            egui::TextEdit::singleline(&mut self.text[k]).desired_width(140.0),
                        );
                        fields[k] = Some(field.id);
                        ohl_ui::tool_window::select_when_entered(ui, &field);
                        if k == 0 && typed {
                            ohl_ui::tool_window::first_field(ui, &field);
                        }
                        ui.end_row();
                    }
                });
            let words = self.height_words();
            // (The height missing is said once.)
            let height_said = words.is_some() && self.text[2].trim().is_empty();
            if let Some((text, to_do)) = words {
                let text = egui::RichText::new(text).small();
                if to_do {
                    crate::menu::error_label(ui, text);
                } else {
                    ui.label(text.weak());
                }
            }
            if add {
                ui.checkbox(
                    &mut self.connect,
                    "connect it to the nearest alignment (between its two closest points)",
                );
            }
            let point = self.point();
            if let Err(e) = &point
                && !height_said
            {
                crate::menu::error_label(ui, egui::RichText::new(e).small());
            }
            match crate::tool_ui::buttons(
                ui,
                "Add the point",
                point.is_ok(),
                Some("Give all three coordinates"),
                crate::tool_ui::Keys::Both,
            ) {
                Some(crate::tool_ui::Pressed::Action) => {
                    if let Ok(p) = point {
                        out = Some(Ok(p));
                    }
                }
                Some(crate::tool_ui::Pressed::Cancel) => out = Some(Err(())),
                None => {}
            }
            // Enter adds the point, Escape closes the window (nothing
            // added; the alignment laid out stays) — decided 2026-11-14.
            let (enter, escape) = ui.input_mut(|i| {
                use egui::{Key, Modifiers};
                (
                    i.consume_key(Modifiers::NONE, Key::Enter),
                    i.consume_key(Modifiers::NONE, Key::Escape),
                )
            });
            if escape {
                out = Some(Err(()));
            } else if enter {
                match point {
                    Ok(p) => out = Some(Ok(p)),
                    // Refused: the keyboard goes back into the field that is
                    // no number yet (Enter had taken it out of every field).
                    Err(_) => {
                        let wrong = self.text.iter().position(|t| number(t).is_none());
                        if let Some(id) = wrong.and_then(|k| fields[k]) {
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                    }
                }
            }
        });
        if !open {
            out = Some(Err(()));
        }
        out
    }
}

/// Enter after laying out a new alignment: the route it belongs to (one;
/// a new one made first when there is none, or when asked).
#[derive(Debug, Clone, PartialEq)]
pub struct RouteChoice {
    /// Its points: existing ones by id (shared), new ones with an empty id.
    pub points: Vec<ohl_line::AlignmentPoint>,
    /// The route chosen (empty: none yet).
    pub route: String,
    /// A new route's name being typed (empty: none).
    pub new_route: String,
}

/// What the route window asks for.
pub enum RouteChoiceAction {
    /// Make the alignment on this route, made first when `new`.
    Make {
        /// The route.
        route: String,
        /// It is a new route to make.
        new: bool,
    },
    /// Back to laying out the points.
    Back,
}

impl RouteChoice {
    /// For `points`: the route worked on, else the route of the
    /// alignments its existing points are on (one route), else the
    /// line's only route; with no route at all, a new one is proposed.
    pub fn new(line: &Line, points: Vec<ohl_line::AlignmentPoint>, work: Option<&str>) -> Self {
        let mut routes: Vec<String> = points
            .iter()
            .filter(|p| !p.id.is_empty())
            .flat_map(|p| line.point_routes(&p.id))
            .collect();
        routes.sort();
        routes.dedup();
        let route = match (work, &routes[..], &line.routes[..]) {
            (Some(w), _, _) if line.routes.iter().any(|r| r.id == w) => w.to_owned(),
            (_, [one], _) => one.clone(),
            (_, _, [only]) => only.id.clone(),
            _ => String::new(),
        };
        let new_route = if line.routes.is_empty() {
            crate::editors::free_route_id(line)
        } else {
            String::new()
        };
        Self {
            points,
            route,
            new_route,
        }
    }

    /// The window.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        window: egui::Window<'_>,
        line: &Line,
        model: &crate::model::Model,
    ) -> Option<RouteChoiceAction> {
        use crate::object_list::{self, Choose, Kind};
        let mut out = None;
        let mut open = true;
        window.open(&mut open).show(ctx, |ui| {
            ui.set_max_width(WIDTH);
            crate::tool_ui::intro_of(
                ui,
                "Which route the new alignment belongs to: choose one, or name a new \
                     route.",
                "A line is made of routes (the main line, a branch…); each route has \
                     one or more alignments, the polylines its structures stand along. \
                     Back returns to laying out the points.",
                crate::tools::Tool::NewAlignment,
            );
            let shared = self.points.iter().filter(|p| !p.id.is_empty()).count();
            ui.label(format!(
                "{} point(s){}. An alignment belongs to one route.",
                self.points.len(),
                if shared > 0 {
                    format!(", {shared} of them existing (shared)")
                } else {
                    String::new()
                }
            ));
            if line.routes.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "There is no route yet: a line is a route first, then its \
                             alignments. Create one for this alignment:",
                    )
                    .small(),
                );
            } else {
                let new = !self.new_route.trim().is_empty();
                let rows = model.object_rows(Kind::Routes);
                if rows.len() > FEW_ROUTES || rows.has_others() {
                    let text = if new || self.route.is_empty() {
                        "choose its route…".to_owned()
                    } else {
                        line.routes
                            .iter()
                            .find(|r| r.id == self.route)
                            .map_or_else(|| self.route.clone(), object_list::route_label)
                    };
                    let how = Choose {
                        current: (!new).then_some(self.route.as_str()),
                        ..Default::default()
                    };
                    let (picked, _) =
                        object_list::combo(ui, "new-alignment-route", &rows, text, None, how);
                    if let Some(r) = picked {
                        self.route = r;
                        self.new_route.clear();
                    }
                } else {
                    for r in &line.routes {
                        let on = self.route == r.id && !new;
                        if ui.radio(on, object_list::route_label(r)).clicked() {
                            self.route = r.id.clone();
                            self.new_route.clear();
                        }
                    }
                }
            }
            ui.horizontal(|ui| {
                ui.label("+ New route");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_route)
                        .desired_width(160.0)
                        .hint_text("its name"),
                );
            });
            let new = self.new_route.trim();
            let taken = line.routes.iter().any(|r| r.id == new);
            if taken {
                crate::menu::error_label(
                    ui,
                    egui::RichText::new(format!("there is a route {new} already: choose it"))
                        .small(),
                );
            }
            let known = line.routes.iter().any(|r| r.id == self.route);
            let ok = !taken && (!new.is_empty() || known);
            if !ok && !taken {
                ui.label(
                    egui::RichText::new("Choose its route, or name a new one.")
                        .small()
                        .weak(),
                );
            }
            ui.separator();
            ui.horizontal(|ui| {
                let label = if new.is_empty() {
                    "Make the alignment"
                } else {
                    "Create the route and the alignment"
                };
                // Enter makes it (a field focused too), Escape goes
                // back to the points.
                let (enter, escape) = ui.input_mut(|i| {
                    use egui::{Key, Modifiers};
                    (
                        i.consume_key(Modifiers::NONE, Key::Enter),
                        i.consume_key(Modifiers::NONE, Key::Escape),
                    )
                });
                if ui
                    .add_enabled(ok, egui::Button::new(egui::RichText::new(label).strong()))
                    .on_hover_text("Enter")
                    .on_disabled_hover_text("Choose its route, or name a new one")
                    .clicked()
                    || (enter && ok)
                {
                    out = Some(if new.is_empty() {
                        RouteChoiceAction::Make {
                            route: self.route.clone(),
                            new: false,
                        }
                    } else {
                        RouteChoiceAction::Make {
                            route: new.to_owned(),
                            new: true,
                        }
                    });
                }
                if ui
                    .button("Back")
                    .on_hover_text("Escape: go on laying out its points")
                    .clicked()
                    || escape
                {
                    out = Some(RouteChoiceAction::Back);
                }
            });
        });
        if !open {
            out = Some(RouteChoiceAction::Back);
        }
        out
    }
}

/// A line of so many routes shows each as a radio button or a tick box; one
/// of more, or with routes not worked on, a list with a search, those
/// worked on first ([`crate::object_list`]).
const FEW_ROUTES: usize = 12;

/// The routes dropdown: a tick box per route of `line` and "+ New
/// route…" (its name typed in `new_route`; Enter or the button gives it).
/// Whether a tick changed; a new route asked for in `make`.
pub fn route_ticks(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    model: &crate::model::Model,
    line: &Line,
    routes: &mut Vec<String>,
    new_route: &mut String,
    make: &mut Option<String>,
) -> bool {
    use crate::object_list::Kind;
    let mut changed = false;
    let text = if routes.is_empty() {
        "(none)".to_owned()
    } else {
        routes.join(", ")
    };
    // Ticks keep it open.
    let config = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    egui::containers::menu::MenuButton::new(text)
        .config(config)
        .ui(ui, |ui| {
            let rows = model.object_rows(Kind::Routes);
            if rows.len() > FEW_ROUTES || rows.has_others() {
                let mut ticked = Some(std::mem::take(routes));
                let how = crate::tick_list::How {
                    bare: true,
                    ..Default::default()
                };
                let id = ("route-ticks", &id);
                changed |= crate::tick_list::object_ticks(ui, id, &rows, how, &mut ticked, 220.0);
                *routes = ticked.unwrap_or_default();
            } else {
                for r in &line.routes {
                    let mut on = routes.contains(&r.id);
                    if ui.checkbox(&mut on, &r.id).changed() {
                        if on {
                            routes.push(r.id.clone());
                        } else {
                            routes.retain(|x| *x != r.id);
                        }
                        changed = true;
                    }
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(new_route)
                        .id_salt(("new-route", &id))
                        .desired_width(120.0)
                        .hint_text("+ New route…"),
                );
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let name = new_route.trim().to_owned();
                let ok = !name.is_empty() && !line.routes.iter().any(|x| x.id == name);
                if (ui.add_enabled(ok, egui::Button::new("Add")).clicked() || (enter && ok)) && ok {
                    *make = Some(name.clone());
                    if !routes.contains(&name) {
                        routes.push(name);
                    }
                    new_route.clear();
                    changed = true;
                }
            });
        });
    changed
}
