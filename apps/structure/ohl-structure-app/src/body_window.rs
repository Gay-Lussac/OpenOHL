// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Body from the attachment points** (2026-12-21): the whole lattice
//! body in one window — widths, panels, how high the arms are at the body,
//! the peak and the feet, proposed from the height and the points
//! ([`ohl_structure_edit::propose()`]), drawn in the 3D view while they are
//! changed, built with one Apply (one undo step). Whether every joint is
//! held is asked of the drawing itself ([`ohl_structure_link::stands`]).

use std::hash::{Hash, Hasher};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use ohl_structure_edit::propose::{
    self, ARM_DEPTH, BodyPlan, CROSSED_ANGLE, MEASURED_MASTS, SINGLE_ANGLE, TAPER_BELOW,
};
use ohl_structure_edit::{Bracing, Plan, Redundants};
use ohl_structures::{LibraryItem, StructureType};

use crate::app::{StructureApp, ok_color};

/// The window's title.
pub const TITLE: &str = "Body from the attachment points";

/// Its section of the manual.
pub const PAGE: (&str, &str) = (
    "user-guide/structure-body",
    "body-from-the-attachment-points",
);

/// What the plan builds, worked out.
struct Built {
    key: u64,
    /// The file with it, or why it cannot be built.
    text: Result<String, String>,
    joints: usize,
    members: usize,
    lines: Vec<[[f64; 3]; 2]>,
}

/// The open window.
pub struct BodyWindow {
    /// The body as changed.
    pub plan: Result<BodyPlan, String>,
    /// The file it was proposed from.
    revision: u64,
    built: Option<Built>,
    stands: Option<(u64, Result<(), String>)>,
    job: Option<(u64, Receiver<Result<(), String>>)>,
}

impl BodyWindow {
    fn new(t: &StructureType, revision: u64) -> Self {
        Self {
            plan: propose::propose(t),
            revision,
            built: None,
            stands: None,
            job: None,
        }
    }

    fn key(&self, revision: u64) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        revision.hash(&mut h);
        format!("{:?}", self.plan).hash(&mut h);
        h.finish()
    }

    /// The drawing is being solved beside the window (its answer not taken
    /// yet).
    #[cfg(test)]
    pub(crate) fn working(&self) -> bool {
        self.job.is_some()
    }

    /// Whether every joint of what was built is held (none: not known yet).
    pub fn stands(&self) -> Option<&Result<(), String>> {
        let key = self.built.as_ref()?.key;
        self.stands.as_ref().filter(|s| s.0 == key).map(|s| &s.1)
    }
}

fn metres(ui: &mut egui::Ui, v: &mut f64, name: &str) -> egui::Response {
    let r = ui.add(
        egui::DragValue::new(v)
            .speed(0.05)
            .range(0.1..=100.0)
            .max_decimals(2)
            .suffix(" m"),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    r
}

/// The pattern in words.
fn bracing_words(b: Bracing) -> &'static str {
    match b {
        Bracing::Single => "single",
        Bracing::X => "crossed",
        Bracing::K => "K",
        Bracing::Diamond => "diamond",
        Bracing::Warren => "warren",
    }
}

fn weak(ui: &mut egui::Ui, text: String) {
    ui.label(egui::RichText::new(text).weak());
}

impl StructureApp {
    /// Opens the window with a body proposed for the structure.
    pub(crate) fn open_body_window(&mut self) {
        if let Some(f) = &self.file {
            self.body_window = Some(BodyWindow::new(f.structure(), f.revision()));
        }
    }

    /// Points that have no point on the other side of the line, given one
    /// each with its strings ([`ohl_structure_edit::mirror_points`]).
    pub(crate) fn other_side_too(&mut self, labels: &[String]) {
        let Some(f) = &mut self.file else {
            return;
        };
        let r = f.edit("Points on the other side too", |doc, t| {
            ohl_structure_edit::mirror_points(doc, t, labels)
        });
        self.message = Some(match r {
            Ok(made) => (
                format!(
                    "{} made on the other side, with their strings and the next free set \
                     numbers: {}",
                    match made.len() {
                        1 => "1 point".to_owned(),
                        n => format!("{n} points"),
                    },
                    made.join(", ")
                ),
                false,
            ),
            Err(e) => (e, true),
        });
    }

    /// The window.
    pub(crate) fn body_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.body_window.take() else {
            return;
        };
        let Some(f) = &self.file else {
            return;
        };
        let (revision, t) = (f.revision(), f.structure_arc());
        if w.revision != revision {
            // Edited beside the window (points added, moved): proposed anew.
            w = BodyWindow::new(&t, revision);
        }
        // What the plan builds, and whether it stands.
        let key = w.key(revision);
        if w.built.as_ref().is_none_or(|b| b.key != key) {
            w.built = w.plan.as_ref().ok().map(|p| build(key, &f.text(), &t, p));
        }
        if let Some((k, rx)) = &w.job
            && let Some(r) = crate::runs::answer(rx)
        {
            w.stands = Some((*k, r));
            w.job = None;
        }
        if w.job.is_none()
            && w.stands.as_ref().is_none_or(|s| s.0 != key)
            && let Some(text) = w.built.as_ref().and_then(|b| b.text.as_ref().ok())
        {
            let (tx, rx) = channel();
            let (text, ctx) = (text.clone(), ctx.clone());
            std::thread::spawn(move || {
                let budget =
                    ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(20));
                let _ = tx.send(ohl_structure_link::stands::stands(&text, &budget));
                ctx.request_repaint();
            });
            w.job = Some((key, rx));
        }
        let lines = w
            .built
            .as_ref()
            .map(|b| b.lines.clone())
            .unwrap_or_default();
        if self.body.preview != lines {
            self.body.preview = lines;
            ctx.request_repaint();
        }
        let alone = ohl_structure_edit::without_other_side(&t, None);
        let mut open = true;
        let mut pressed = None;
        let mut mirror = false;
        egui::Window::new(TITLE)
            .open(&mut open)
            .collapsible(false)
            .default_size([480.0, 580.0])
            .vscroll(true)
            .default_pos([20.0, 90.0])
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(
                    ui,
                    "Legs, panels, arms and peak proposed from the height and the attachment \
                     points, drawn in the 3D view while you change them.",
                    "The proportions are those of lattice masts measured in open laser scanning \
                     data of overhead lines: where masts usually are, not a rule and not a check. \
                     Built with the generators of the Body menu, where every panel can be changed \
                     later. Nothing is written before Apply (one undo step).",
                    "body",
                    || crate::help::open_section(PAGE.0, PAGE.1),
                );
                if !alone.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("On one side of the line only: {}.", alone.join(", ")),
                        );
                        mirror = ui
                            .button("The other side too")
                            .on_hover_text(
                                "Each gets a point across the line with the same strings and the \
                                 next free set numbers (a second circuit). One undo step",
                            )
                            .clicked();
                    });
                    ui.add_space(4.0);
                }
                match &mut w.plan {
                    Err(e) => {
                        ui.add(egui::Label::new(e.as_str()).wrap());
                    }
                    Ok(p) => plan_ui(ui, &t, p),
                }
                ui.add_space(6.0);
                let ready = match (&w.plan, &w.built) {
                    (Err(_), _) | (_, None) => false,
                    (Ok(_), Some(b)) => match &b.text {
                        Err(e) => {
                            crate::app::error_label(ui, e.clone());
                            false
                        }
                        Ok(_) => {
                            ui.label(format!(
                                "{} joints, {} members, drawn in the 3D view.",
                                b.joints, b.members
                            ));
                            true
                        }
                    },
                };
                if ready {
                    match w.stands() {
                        None => weak(ui, "Does it stand? Being looked at…".into()),
                        Some(Ok(())) => {
                            ui.colored_label(
                                ok_color(ui),
                                "✔ It stands: every joint is held in all directions.",
                            )
                            .on_hover_text(
                                "Asked of the drawing alone, with one probe section and 1 kN at \
                                 each attachment point. How strong it must be, the calculation \
                                 says, with the real cross-sections and load cases.",
                            );
                        }
                        Some(Err(e)) if *e == crate::runs::STOPPED => {
                            crate::app::error_label(
                                ui,
                                format!("Whether it stands is not known: {e}"),
                            );
                        }
                        Some(Err(e)) => {
                            crate::app::error_label(ui, format!("It does not stand: {e}"));
                        }
                    }
                    let gone = w.plan.as_ref().map(|p| p.replaced(&t)).unwrap_or_default();
                    if !gone.is_empty() {
                        weak(
                            ui,
                            format!(
                                "Takes the place of what the generators {} made; the \
                                 cross-sections of members that stay are kept.",
                                gone.join(", ")
                            ),
                        );
                    }
                }
                use ohl_ui::tool_window::{Keys, buttons_with};
                let (p, back) = buttons_with(
                    ui,
                    "Apply",
                    ready,
                    Some("What is written above in red first"),
                    Keys::Escape,
                    |ui| {
                        ui.button("Back to the proposal")
                            .on_hover_text("Every value as proposed")
                            .clicked()
                    },
                );
                pressed = p;
                if back {
                    w = BodyWindow::new(&t, revision);
                }
            });
        if mirror {
            self.other_side_too(&alone);
        }
        use ohl_ui::tool_window::Pressed;
        match pressed {
            Some(Pressed::Action) => {
                if let Ok(p) = &w.plan
                    && let Some(f) = &mut self.file
                {
                    let sections = self.loads.sections.clone();
                    let r = f.edit("Body from the attachment points", |doc, t| {
                        let r = propose::build(doc, t, p)?;
                        crate::generators_ui::turn_made(doc, &sections, &p.replaced(&after(doc)?));
                        Ok::<_, String>(r)
                    });
                    self.body.preview.clear();
                    self.message = Some(match r {
                        Ok(r) => (
                            format!("body built: {} (one undo step)", r.summary()),
                            false,
                        ),
                        Err(e) => (e, true),
                    });
                }
                return;
            }
            Some(Pressed::Cancel) => open = false,
            None => {}
        }
        if open {
            self.body_window = Some(w);
        } else {
            self.body.preview.clear();
        }
    }
}

/// The structure of `doc`.
fn after(doc: &toml_edit::DocumentMut) -> Result<StructureType, String> {
    StructureType::parse(std::path::Path::new("structure.ohls"), &doc.to_string())
        .map_err(|e| e.message)
}

fn build(key: u64, text: &str, t: &StructureType, p: &BodyPlan) -> Built {
    let made = || -> Result<(String, StructureType), String> {
        let mut doc = text.parse().map_err(|e| format!("not TOML: {e}"))?;
        propose::build(&mut doc, t, p)?;
        let new = after(&doc)?;
        Ok((doc.to_string(), new))
    };
    match made() {
        Ok((text, new)) => {
            let at: std::collections::HashMap<&str, [f64; 3]> = new
                .nodes
                .iter()
                .map(|n| (n.id.as_str(), n.point.map(|v| v.si())))
                .collect();
            Built {
                key,
                joints: new.nodes.len(),
                members: new.members.len(),
                lines: new
                    .members
                    .iter()
                    .filter_map(|m| {
                        Some([*at.get(m.nodes[0].as_str())?, *at.get(m.nodes[1].as_str())?])
                    })
                    .collect(),
                text: Ok(text),
            }
        }
        Err(e) => Built {
            key,
            text: Err(e),
            joints: 0,
            members: 0,
            lines: Vec::new(),
        },
    }
}

/// The body's numbers.
fn plan_ui(ui: &mut egui::Ui, t: &StructureType, p: &mut BodyPlan) {
    let high = t
        .points
        .iter()
        .map(|x| x.position()[2].si())
        .fold(p.end(), f64::max)
        - p.foot;
    egui::Grid::new("body-plan")
        .num_columns(3)
        .spacing([10.0, 6.0])
        .show(ui, |ui| {
            let tip = format!(
                "The proposal: the width at the lowest arm and {TAPER_BELOW:.2} m more per metre \
                 below it (median of {MEASURED_MASTS} masts measured; eight of ten 0.06 to 0.19)"
            );
            ui.label("Width at the feet").on_hover_text(&tip);
            metres(ui, &mut p.base, "Width at the feet").on_hover_text(&tip);
            weak(ui, format!("{:.0} % of the height", p.base / high * 100.0));
            ui.end_row();
            let tip = "The proposal: from the longest arm and the height between the lowest and \
                       the highest arm (half of the masts measured are within 0.3 m of it, nine \
                       of ten within 0.8 m)";
            ui.label("Width at the lowest arm").on_hover_text(tip);
            metres(ui, &mut p.waist, "Width at the lowest arm").on_hover_text(tip);
            let longest = p.arms.iter().map(|a| a.reach).fold(0.1, f64::max);
            weak(
                ui,
                format!("{:.0} % of the longest arm", p.waist / longest * 100.0),
            );
            ui.end_row();
            let tip = "Where the highest arm's upper chords start. The proposal: 0.072 m \
                       narrower per metre above the lowest arm (median; eight of ten 0.059 to \
                       0.089)";
            ui.label("Width at the top").on_hover_text(tip);
            metres(ui, &mut p.top, "Width at the top").on_hover_text(tip);
            weak(ui, format!("at {:.2} m", p.end()));
            ui.end_row();
            let tip = "The pattern of the four faces. Each panel is as high as the slope makes \
                       it for the body's width there";
            ui.label("Bracing").on_hover_text(tip);
            let mut b = p.bracing;
            egui::ComboBox::from_id_salt("body-bracing")
                .selected_text(bracing_words(b))
                .width(90.0)
                .show_ui(ui, |ui| {
                    for x in Bracing::ALL {
                        ui.selectable_value(&mut b, x, bracing_words(x));
                    }
                })
                .response
                .on_hover_text(tip);
            if b != p.bracing {
                p.bracing = b;
                p.angle = propose::usual_angle(b);
            }
            ui.horizontal(|ui| {
                ui.label("slope");
                ui.add(
                    egui::DragValue::new(&mut p.angle)
                        .speed(0.2)
                        .range(10.0..=70.0)
                        .max_decimals(0)
                        .suffix("°"),
                )
                .on_hover_text(format!(
                    "The diagonals' slope from the horizontal: steeper makes fewer, higher \
                     panels. Measured: crossed {CROSSED_ANGLE:.0}° (28 to 47), single \
                     {SINGLE_ANGLE:.0}° (22 to 36); the other patterns take the crossed one's"
                ));
            });
            ui.end_row();
            let tip = "Short secondary members in the panels below the arms that halve (one) or \
                       quarter (two) the free length of legs and diagonals";
            ui.label("Redundants").on_hover_text(tip);
            egui::ComboBox::from_id_salt("body-redundants")
                .selected_text(p.redundants.key())
                .width(90.0)
                .show_ui(ui, |ui| {
                    for x in Redundants::ALL {
                        ui.selectable_value(&mut p.redundants, x, x.key());
                    }
                })
                .response
                .on_hover_text(tip);
            weak(ui, "below the arms".into());
            ui.end_row();
            let tip = "Bracing lying flat in the body where the legs change slope and at the \
                       arms: it keeps the body square";
            ui.label("Plan bracing").on_hover_text(tip);
            egui::ComboBox::from_id_salt("body-plan-bracing")
                .selected_text(p.plan.key())
                .width(90.0)
                .show_ui(ui, |ui| {
                    for x in Plan::ALL {
                        ui.selectable_value(&mut p.plan, x, x.key());
                    }
                })
                .response
                .on_hover_text(tip);
            weak(ui, "at the arms".into());
            ui.end_row();
        });
    ui.add_space(4.0);
    let tip = format!(
        "How much higher the upper chords start at the body than the lower ones. The proposal: \
         {:.2} m and {:.2} m per metre of the arm (eight of ten arms measured are 0.2 m less to \
         0.3 m more)",
        ARM_DEPTH[0], ARM_DEPTH[1]
    );
    ohl_ui::tool_window::heading(ui, "Arms", &tip);
    egui::Grid::new("body-arms")
        .num_columns(4)
        .striped(true)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            for h in ["at", "to the points", "reach", "height at the body"] {
                weak(ui, h.into());
            }
            ui.end_row();
            for a in p.arms.iter_mut().rev() {
                ui.label(format!("{:.2} m", a.level));
                ui.label(a.points.join(", "));
                ui.label(format!("{:.2} m", a.reach));
                let name = format!("Height at the body, arms at {:.2} m", a.level);
                metres(ui, &mut a.depth, &name).on_hover_text(&tip);
                ui.end_row();
            }
        });
    ui.add_space(4.0);
    let axis: Vec<String> = t
        .points
        .iter()
        .filter(|x| {
            let [a, b, z] = x.position().map(|v| v.si());
            a.hypot(b) <= 0.1 && z > p.end()
        })
        .map(|x| x.label.clone())
        .collect();
    if !axis.is_empty() {
        let mut on = !p.peak.is_empty();
        if ui
            .checkbox(&mut on, format!("Peak to {}", axis.join(", ")))
            .on_hover_text("Four members from the top of the body to each point above it")
            .changed()
        {
            p.peak = if on { axis } else { Vec::new() };
        }
    }
    if !p.inside.is_empty() {
        ui.label(format!(
            "{}: in the middle of the body, hung from its four corners at the next level up.",
            p.inside.join(", ")
        ));
    }
    ui.checkbox(&mut p.pin_feet, "Support the feet (pinned)")
        .on_hover_text("Every joint at the lowest level held in place, free to turn");
}
