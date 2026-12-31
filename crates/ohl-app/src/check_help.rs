// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The explanations shared by the check panels — the vegetation and
//! danger-tree panel, the Vertical and Radial clearances windows and the
//! Safety volumes window — so
//! that they read as one family: a heading per group of settings with a
//! link to its user-guide section, a line or two beside each value (a
//! longer text on hover), the wind choice (none, steps, swing arc or
//! both, the sides, how many solves that means), the LiDAR class ticks
//! with their colours, and small line drawings (about 120 × 80 px, drawn
//! with the painter in the theme's colours) that follow the values typed:
//! the falling tree with its root-ball hinge and allowance, grow-in
//! around a wire, the wind positions (swing arc, steps), a tree base and
//! its nearest ground point, unbalanced ice on one span, the vertical
//! zone under a wire and the radial distance around it; for the
//! safety-volume window, the distance around a conductor, the volumes
//! per wire, circuit or system, and the mesh outside the exact volume
//! where two tubes meet.
//!
//! Every check window ends with the same **Run footer** ([`body`],
//! [`footer`], [`run_button`], [`stop_button`]): Run (Stop and the
//! progress while it runs) at the bottom left, under the scrolled body,
//! always visible however long the window's content is (decided
//! 2026-10-21).
//!
//! And every check and result window has **one design** (decided
//! 2026-10-27, [`window`]): a floating window that docks as a panel with
//! its 📌 (and floats again with ⬈), the same spacing ([`ITEM_SPACING`],
//! [`GRID_SPACING`]) and lists whose height the user drags ([`list`]).

use eframe::egui;
use ohl_clearance::rules::{WindSides, WindSteps};
pub use ohl_ui::notes::{
    LIST_HEIGHT, Tone, list, list_height, list_rows, opening, short_notes as notes, toned,
};

/// How a note is written: red where it says that something is not on the
/// safe side or not checked ([`ohl_document::is_warning`], the words of
/// the checks and their reports), else plain.
pub fn tone(note: &str) -> Tone {
    match ohl_document::is_warning(note) {
        true => Tone::Red,
        false => Tone::Plain,
    }
}

/// The colour of a line that must be seen: red where it says that something
/// is not on the safe side or not checked ([`tone`]), as in every other
/// place (2026-12-27: orange in some windows, red in others), else the
/// warning colour.
pub fn note_colour(ui: &egui::Ui, note: &str) -> egui::Color32 {
    red_or(ui, note, ui.visuals().warn_fg_color)
}

/// `texts` under their headings in the box `id`, at most `height` px high at
/// first ([`notes`]): red as [`tone`] says, the others in the tone `other`.
pub fn told<S: AsRef<str>>(
    ui: &mut egui::Ui,
    id: &str,
    height: f32,
    texts: impl IntoIterator<Item = S>,
    other: Tone,
) {
    let tone = |n: &str| match tone(n) {
        Tone::Red => Tone::Red,
        _ => other,
    };
    notes(ui, id, height, &toned(texts, tone));
}

/// One `note` where it stands, in its short line; a click opens the whole text
/// ([`opening`]). In the colour [`note_colour`].
pub fn told_here(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, note: &str) {
    let colour = note_colour(ui, note);
    let short = ohl_document::notes::short(note);
    opening(ui, id, &short, &[note.to_owned()], colour);
}

/// The same of a text that is else in the colour `other`.
pub fn red_or(ui: &egui::Ui, text: &str, other: egui::Color32) -> egui::Color32 {
    match tone(text) {
        Tone::Red => ui.visuals().error_fg_color,
        _ => other,
    }
}

/// A report in a window, each line of it that warns in red (long ones scroll,
/// as [`crate::menu::message`]).
pub fn said(ui: &mut egui::Ui, text: &str) {
    let plain = ui.visuals().text_color();
    crate::menu::message_by_line(ui, text, |ui, l| red_or(ui, l, plain));
}

/// Solves per windy case above which the wind choice suggests the swing
/// arc.
pub const MANY_SOLVES: usize = 40;

/// A heading of a group of settings, with a link to its section of the
/// user guide: the anchor when the link is clicked.
pub fn heading(ui: &mut egui::Ui, title: &str, anchor: &'static str) -> Option<&'static str> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.strong(title);
        if ui
            .small_button(format!("{title}: user guide ↗"))
            .on_hover_text(format!("Help › User guide: {title} (and its theory)"))
            .clicked()
        {
            out = Some(anchor);
        }
    });
    out
}

/// Space between the items of a check window (decided 2026-10-27: room to
/// breathe; egui's default is 8 × 3 px).
pub const ITEM_SPACING: egui::Vec2 = egui::vec2(10.0, 6.0);

/// Space between the columns and the rows of a check window's tables,
/// px.
pub const GRID_SPACING: [f32; 2] = [14.0, 6.0];

/// A check or result window of the menus (decided 2026-10-27: one design
/// for all of them): floating at first, `size` wide and high, closed with
/// its ×; **📌 Dock as a panel** in its title bar makes it a tab of the
/// main window, **⬈ Float** a window again, remembered for the session
/// ([`crate::dockable`]); the shared spacing ([`ITEM_SPACING`]). `add`
/// draws its content (usually a [`body`] and a [`footer`]); `None` when it
/// is not drawn this frame (closed, or docked behind another tab).
pub fn window<R>(
    ctx: &egui::Context,
    panel: crate::dockable::Panel,
    title: &str,
    size: [f32; 2],
    open: &mut bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    if !*open {
        return None;
    }
    // (No higher than the room where it opens, egui's 16 px under the menus:
    // else it is pushed up and drawn shorter a frame later, and Run with it.)
    let room = crate::menu::under_the_bar(ctx).height() - 32.0;
    let w = crate::menu::window(title)
        .default_width(size[0])
        .default_height(size[1].min(room));
    match crate::dockable::show(ctx, panel, title, w, Some(open), |ui| {
        ui.spacing_mut().item_spacing = ITEM_SPACING;
        add(ui)
    }) {
        crate::dockable::Shown::Drawn(r) => Some(r),
        _ => None,
    }
}

/// The memory key of a check window's footer height.
fn footer_key(id: &str) -> egui::Id {
    egui::Id::new(("check-footer", id))
}

/// The smallest height of a check window's body, px (the footer goes
/// below it when the window is shorter).
const MIN_BODY: f32 = 80.0;

/// The body of a check window, above its Run [`footer`] (same `id`): a
/// scroll area filling the window down to the footer, so that
/// the footer stays at the bottom and never scrolls away.
pub fn body<R>(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.spacing_mut().item_spacing = ITEM_SPACING;
    let key = footer_key(id);
    let height = room(ui, id);
    // Across too: a narrow window or docked tab (the Clearances window) scrolls
    // sideways rather than cutting its rows.
    egui::ScrollArea::both()
        .id_salt((key, "body"))
        .auto_shrink([false, false])
        .max_height(height)
        .show(ui, add)
        .inner
}

/// The height a check window's body (or its Results tab,
/// [`crate::check_ui::results_area`]) has above its [`footer`] (same
/// `id`): the room left down to the footer, at least a few lines.
pub fn room(ui: &egui::Ui, id: &str) -> f32 {
    let footer = ui
        .data(|d| d.get_temp::<f32>(footer_key(id)))
        .unwrap_or(ui.spacing().interact_size.y + 3.0 * ui.spacing().item_spacing.y + 6.0);
    let below = ui.available_rect_before_wrap();
    // The room left: the window's, or what is visible of it (docked in a
    // scrolled page, or taller than the screen).
    let room = below.height().min(ui.clip_rect().bottom() - below.top());
    (room - footer).max(MIN_BODY)
}

/// The Run footer of a check window, under its [`body`] (same `id`): a
/// line, then `add` from the left (Run, Stop, the progress).
pub fn footer<R>(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let top = ui.cursor().top();
    ui.separator();
    let inner = ui.horizontal_wrapped(add).inner;
    let height = ui.cursor().top() - top;
    if height.is_finite() && height > 0.0 {
        let key = footer_key(id);
        let was = ui.data_mut(|d| {
            let was = d.get_temp::<f32>(key);
            d.insert_temp(key, height);
            was
        });
        // (A line more or less than the body left room for: drawn again
        // before it is shown. Else Run jumps for one frame, 2026-12-29.)
        if was.is_some_and(|h| (h - height).abs() > 0.5) {
            ui.ctx().request_discard("the height of a check's footer");
        }
    }
    inner
}

/// The Run button of a footer: greyed with `why_not` on hover when it
/// cannot run (`None` and `enabled` false: a run under way). True when
/// clicked.
///
/// No check runs while its ground is still being made
/// ([`crate::check_ui::ground_waits`]).
pub fn run_button(ui: &mut egui::Ui, enabled: bool, hover: &str, why_not: Option<&str>) -> bool {
    let ground = crate::check_ui::ground_waits(ui.ctx());
    let why_not = why_not.or(ground.as_deref());
    let enabled = enabled && why_not.is_none();
    ui.add_enabled(enabled, egui::Button::new("Run"))
        .on_hover_text(hover)
        .on_disabled_hover_text(why_not.unwrap_or("A run is under way"))
        .clicked()
}

/// The Stop button of a footer, while a run is under way. True when
/// clicked.
pub fn stop_button(ui: &mut egui::Ui, hover: &str) -> bool {
    ui.button("Stop").on_hover_text(hover).clicked()
}

/// A LiDAR class's colour swatch (as drawn in the views), before its tick.
pub fn class_swatch(ui: &mut egui::Ui, scheme: &ohl_lidar::ClassScheme, code: u8) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    if let Some(col) = crate::scene::class_color(scheme, code) {
        ui.painter()
            .rect_filled(rect, 2.0, egui::Color32::from_rgb(col[0], col[1], col[2]));
    }
}

/// The solves a windy case of `full` Pa needs with `wind` (`sides_all`:
/// the sides apply to the full pressure too, as in the clearance windows;
/// else the full pressure is solved from both sides, as in the
/// danger-tree check): still air, every pressure of the steps from each
/// side, the full blowouts.
pub fn solves_per_case(wind: &WindSteps, full: f64, sides_all: bool) -> usize {
    if full <= 0.0 {
        return 1;
    }
    let sides = wind.sides.sides().len();
    let full_sides = if sides_all { sides } else { 2 };
    let mut n = full_sides;
    if wind.stepped {
        let steps = wind.pressures(full, ohl_clearance::zone::MAX_STEPS);
        // 0 Pa once, every pressure between from each side.
        n += 1 + steps.iter().filter(|p| **p > 0.0 && **p < full).count() * sides;
    }
    if wind.arc && !wind.stepped {
        n += 1;
    }
    if wind.arc {
        // The band's levels the steps do not solve (2026-11-16).
        let steps = if wind.stepped {
            wind.pressures(full, ohl_clearance::zone::MAX_STEPS)
        } else {
            Vec::new()
        };
        n += wind
            .band_levels
            .at(full)
            .iter()
            .filter(|p| !steps.contains(p))
            .count()
            * full_sides;
    }
    n
}

/// The wind choice of a check: the swing arc and the wind steps (both,
/// either or none — none: each case's own pressure), the step and the
/// sides; how many solves a windy case of the largest pressure `full`
/// needs, and the arc suggested when the steps need many. `sides_all`:
/// the sides apply to every position (the clearance windows), else to
/// the steps only (the danger-tree check). `jumpers`: the check includes
/// jumpers (their band margin then editable; else shown greyed, as the
/// check leaves them out). `arc`: the swing arc offered. True when
/// something changed. (Only the tests use it since every window takes
/// [`wind_choice_with`].)
#[cfg(test)]
pub fn wind_choice(
    ui: &mut egui::Ui,
    id: &str,
    wind: &mut WindSteps,
    sides_all: bool,
    full: f64,
    jumpers: bool,
    arc: bool,
) -> bool {
    wind_choice_with(ui, id, wind, sides_all, full, jumpers, arc, true)
}

/// The wind choice; `lines` false: the explanations in the **(?)** of
/// their row instead of a grey line under it (decided 2026-11-12, the
/// vertical and radial clearance windows: "move the grey lines into the
/// help"). Warnings and the solves stay visible either way.
#[allow(clippy::too_many_arguments)]
pub fn wind_choice_with(
    ui: &mut egui::Ui,
    id: &str,
    wind: &mut WindSteps,
    sides_all: bool,
    full: f64,
    jumpers: bool,
    arc: bool,
    lines: bool,
) -> bool {
    let mut changed = false;
    if !arc {
        wind.arc = false;
    }
    ui.horizontal(|ui| {
        if arc {
            changed |= ui
                .checkbox(&mut wind.arc, "swing arc")
                .on_hover_text(
                    "Each span also anywhere on its swing arc between still air and the full \
                     blowouts: three solves per windy case, one closed-form distance per point",
                )
                .changed();
        }
        changed |= ui
            .checkbox(&mut wind.stepped, "wind stepped")
            .on_hover_text(
                "Still air and every pressure from 0 up to the case's, by the step: one solve per \
                 pressure and side",
            )
            .changed();
        ui.add_enabled_ui(wind.stepped, |ui| {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut wind.step)
                        .speed(10.0)
                        .range(1.0..=10_000.0)
                        .suffix(" Pa"),
                )
                .on_hover_text("The step of the wind pressure")
                .changed();
        });
        ui.add_enabled_ui(sides_all || wind.stepped, |ui| {
            ui.label("from");
            let name = |s: WindSides| match s {
                WindSides::Both => "both sides",
                WindSides::Left => "the left",
                WindSides::Right => "the right",
            };
            egui::ComboBox::from_id_salt((id, "wind-sides"))
                .selected_text(name(wind.sides))
                .width(90.0)
                .show_ui(ui, |ui| {
                    for w in WindSides::ALL {
                        changed |= ui.selectable_value(&mut wind.sides, w, name(w)).changed();
                    }
                })
                .response
                .on_hover_text("Left and right looking ahead along the line");
        });
        if !lines {
            let (what, long) = wind_texts(wind, sides_all);
            question_both(ui, what, long);
        }
    });
    if wind.arc {
        changed |= band_levels_ui(ui, id, &mut wind.band_levels, lines);
        changed |= band_margin_ui(ui, id, &mut wind.band_margin, lines);
        changed |= jumper_band_margin_ui(ui, id, &mut wind.jumper_band_margin, jumpers, lines);
    }
    if lines {
        let (what, long) = wind_texts(wind, sides_all);
        explain(ui, what, long);
    }
    if full > 0.0 {
        let n = solves_per_case(wind, full, sides_all);
        let text = format!(
            "{n} solve{} for a windy case of {full:.0} Pa.",
            if n == 1 { "" } else { "s" }
        );
        if wind.stepped && n > MANY_SOLVES {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                egui::RichText::new(format!(
                    "{text} The swing arc needs 3 and covers every angle between the blowouts \
                     (a rigid swing over the band of radii: conservative, not exact between)."
                ))
                .small(),
            )
            .on_hover_text(
                "Each step is a solve of every section in the case; on a long line a fine step \
                 takes minutes. The arc swings each span as one: steps are exact at the \
                 pressures they solve, the arc covers every angle in between.",
            );
        } else {
            ui.label(egui::RichText::new(text).small().weak());
        }
    }
    changed
}

/// The wind choice's short line and its longer text.
fn wind_texts(wind: &WindSteps, sides_all: bool) -> (&'static str, &'static str) {
    let what = match (wind.arc, wind.stepped) {
        (false, false) => "None ticked: each case's own pressure, blown to each side.",
        (true, false) => "Swing arc: anywhere between the blowouts (closed form).",
        (false, true) => {
            "Wind stepped: still air and every pressure up to the case's, by the step."
        }
        (true, true) => "Both: every step solved, and the swing arc between the blowouts.",
    };
    let long = if sides_all {
        "Alongside each other or alone. The swing arc swings each span as one about the line \
             through its attachment points, between still air and the full blowouts of the sides \
             chosen, at every radius from the smallest to the largest of theirs, widened by \
             the band margin (conservative): every angle and radius between is covered. The \
             steps solve the wires at 0, step, 2 × step … up to the case's pressure: the exact \
             positions at those pressures, nothing between them. Left and right looking ahead \
             along the line."
    } else {
        "Alongside each other or alone. The swing arc covers every position between the two \
             blowouts (closed form); the steps solve the wires at 0, step, 2 × step … up to the \
             case's pressure, from the sides chosen, as the vertical and radial clearance windows \
             do. The full pressure is checked from both sides in any case."
    };
    (what, long)
}

/// A **(?)** holding a grey line moved into the help (decided 2026-11-12):
/// `short`, then `long`, on hover.
pub fn question_both(ui: &mut egui::Ui, short: &str, long: &str) -> egui::Response {
    question(ui, &format!("{short}\n\n{long}"))
}

/// The swing band's margin (2026-10-21, decision: editable
/// wherever the band is used): a field in metres, with the shared
/// explanation — what it covers, that it is conservative, and that a
/// smaller value is less safe. `lines` false: its line in the row's
/// **(?)** (2026-11-12; the warning below the default stays visible).
/// True when changed.
fn band_margin_ui(ui: &mut egui::Ui, id: &str, margin: &mut f64, lines: bool) -> bool {
    let default = ohl_clearance::positions::BAND_MARGIN;
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("band margin");
        changed |= ui
            .push_id((id, "band-margin"), |ui| {
                crate::style::field(
                    ui,
                    egui::DragValue::new(margin)
                        .speed(0.01)
                        .range(0.0..=5.0)
                        .suffix(" m"),
                )
            })
            .inner
            .on_hover_text(BAND_MARGIN_HELP)
            .changed();
        if *margin != default
            && ui
                .small_button(format!("{default} m"))
                .on_hover_text("Back to the default margin")
                .clicked()
        {
            *margin = default;
            changed = true;
        }
        if !lines && *margin >= default {
            question_both(ui, BAND_MARGIN_SHORT, BAND_MARGIN_HELP);
        }
    });
    if *margin < default {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            egui::RichText::new(format!(
                "Smaller than the default {default} m: less safe, on your responsibility."
            ))
            .small(),
        )
        .on_hover_text(BAND_MARGIN_HELP);
    } else if lines {
        explain(ui, BAND_MARGIN_SHORT, BAND_MARGIN_HELP);
    }
    changed
}

/// The swing band's levels (2026-11-16, first a count, then a spacing:
/// the decision "go with spacing"): a level at least every so many pascals
/// between still air and the full pressure, from each side, with what
/// that does and costs (measured). 0: no levels, a warning (not on the
/// safe side); coarser than 200 Pa: a warning (beyond what was measured
/// within the margin). An older file's count (`band_levels`) is said
/// until the spacing is changed. True when changed.
fn band_levels_ui(
    ui: &mut egui::Ui,
    id: &str,
    levels: &mut ohl_clearance::positions::BandLevels,
    lines: bool,
) -> bool {
    use ohl_clearance::positions::{BAND_SPACING, BandLevels, MAX_BAND_SPACING};
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("band level every");
        let mut spacing = levels.spacing;
        let edited = ui
            .push_id((id, "band-spacing"), |ui| {
                crate::style::field(
                    ui,
                    egui::DragValue::new(&mut spacing)
                        .speed(5.0)
                        .range(0.0..=MAX_BAND_SPACING)
                        .max_decimals(0)
                        .suffix(" Pa"),
                )
            })
            .inner
            .on_hover_text(BAND_LEVELS_HELP)
            .changed();
        if edited {
            // Below the 10 Pa the levels are rounded to: 10 Pa (0 stays
            // none).
            let spacing = if spacing > 0.0 {
                spacing.max(ohl_clearance::positions::MIN_BAND_SPACING)
            } else {
                0.0
            };
            *levels = BandLevels::every(spacing);
            changed = true;
        }
        if *levels != BandLevels::DEFAULT
            && ui
                .small_button(format!("{BAND_SPACING:.0} Pa"))
                .on_hover_text("Back to the default: a level every 200 Pa")
                .clicked()
        {
            *levels = BandLevels::DEFAULT;
            changed = true;
        }
        if !lines && !levels.is_none() {
            question_both(ui, BAND_LEVELS_SHORT, BAND_LEVELS_HELP);
        }
    });
    if let Some(n) = levels.count {
        ui.label(
            egui::RichText::new(format!(
                "From an older file: {n} levels a side, at least one every 200 Pa — kept until \
                 you change the spacing."
            ))
            .small(),
        );
    }
    if levels.is_none() {
        ui.colored_label(
            ui.visuals().error_fg_color,
            egui::RichText::new(
                "No levels: the band of still air and the blowouts alone misses the wire between \
                 them by more than its margin on long and steep spans. NOT ON THE SAFE SIDE: a \
                 clearance can be smaller than shown; set a level every 200 Pa.",
            )
            .small(),
        )
        .on_hover_text(BAND_LEVELS_HELP);
    } else if levels.spacing > BAND_SPACING {
        ui.colored_label(
            ui.visuals().error_fg_color,
            egui::RichText::new(format!(
                "Levels {:.0} Pa apart: more than the 200 Pa measured within the band margin \
                 (about 0.3 mm outside the band per pascal between levels). NOT ON THE SAFE SIDE: \
                 a clearance can be smaller than shown; set levels 200 Pa apart or less.",
                levels.spacing
            ))
            .small(),
        )
        .on_hover_text(BAND_LEVELS_HELP);
    } else if lines {
        explain(ui, BAND_LEVELS_SHORT, BAND_LEVELS_HELP);
    }
    changed
}

/// The band levels' line.
const BAND_LEVELS_SHORT: &str = "Band level every … Pa: the band also holds the wire solved at \
    pressures between still air and the full one at most this far apart, from each side (each \
    level one more solve; 200 Pa: at most 0.063 m outside the band, measured).";

/// The band levels' longer explanation (hover): what they do and cost,
/// measured.
pub const BAND_LEVELS_HELP: &str = ohl_clearance::positions::BAND_LEVELS_HELP;

/// The band margin's line.
const BAND_MARGIN_SHORT: &str =
    "Band margin: every distance to the swing band taken this much smaller (conservative).";

/// The band margin's longer explanation (hover).
pub const BAND_MARGIN_HELP: &str = "The swing band (from the smallest to the largest radius of the \
    still and blown positions and of its levels) does not quite hold the wire between them: \
    measured with steps of 10 Pa and a band level every 200 Pa (the default), a span's wire lies up to 0.063 m \
    outside it on a real line of 930 spans (the strings swing and the sag changes). The margin \
    covers that worst excess plus an allowance for other lines: 0.15 m by default, conservative \
    with the default levels — every distance to the band is taken this much smaller, as if the \
    conductor were that much thicker (without levels the excess reached 0.69 m at 1300 Pa). The \
    jumpers' bands have a margin of their own (below). A smaller value is less safe and on your \
    responsibility; to be sure on your line, compare with the wind steps.";

/// The jumpers' swing band margin (2026-10-21, decision: a
/// value of its own, default 0, entered by the user): a field in metres
/// beside the spans' margin, with the shared explanation — at 0 the
/// jumper's band is not conservative between its blowouts (a
/// Simplification on the user's responsibility; exact: the wind steps),
/// the excess measured on the example line's jumper. `enabled` false:
/// shown greyed (a check without jumpers). `lines` false: its line in
/// the row's **(?)** (2026-11-12; the clearance windows say a margin of
/// 0 m in orange beside the wind where it matters). True when changed.
fn jumper_band_margin_ui(
    ui: &mut egui::Ui,
    id: &str,
    margin: &mut f64,
    enabled: bool,
    lines: bool,
) -> bool {
    let default = ohl_clearance::positions::JUMPER_BAND_MARGIN;
    let mut changed = false;
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal(|ui| {
            ui.label("jumper band margin");
            changed |= ui
                .push_id((id, "jumper-band-margin"), |ui| {
                    crate::style::field(
                        ui,
                        egui::DragValue::new(margin)
                            .speed(0.01)
                            .range(0.0..=5.0)
                            .suffix(" m"),
                    )
                })
                .inner
                .on_hover_text(JUMPER_BAND_MARGIN_HELP)
                .on_disabled_hover_text(
                    "This check leaves the jumpers out: their band margin does not apply here.",
                )
                .changed();
            if *margin != default
                && ui
                    .small_button(format!("{default} m"))
                    .on_hover_text("Back to the default (no widening)")
                    .clicked()
            {
                *margin = default;
                changed = true;
            }
            if enabled && !lines {
                question_both(ui, jumper_short(*margin), JUMPER_BAND_MARGIN_HELP);
            }
        });
        if enabled && lines {
            explain(ui, jumper_short(*margin), JUMPER_BAND_MARGIN_HELP);
        }
    });
    changed
}

/// The jumper band margin's line.
fn jumper_short(margin: f64) -> &'static str {
    if margin > 0.0 {
        "Jumper band margin: every distance to a jumper's band taken this much smaller (your \
         value, on your responsibility)."
    } else {
        "Jumper band margin 0: a jumper's band is not widened and does not hold the jumper \
         between its blowouts (on your responsibility)."
    }
}

/// The jumpers' band margin's longer explanation (hover).
pub const JUMPER_BAND_MARGIN_HELP: &str = "A jumper's swing band (about the line through its end \
    clamps, from the smallest to the largest radius of its still and blown positions and levels) \
    does not hold the jumper at intermediate wind pressures: it swings with its clamps and changes \
    its shape. Measured with steps of 10 Pa, the example line's jumper lies up to 0.36 m outside \
    its band without levels and 0.07 m with the default levels; on a real line up to 2.1 m \
    without levels and up to 0.13 m with them (the jumpers solved as the wind rises and falls). The default is 0 m, no widening: not \
    on the safe side, said in the results, on your responsibility. Enter a value for your jumpers \
    — compare with the wind steps to find it (exact: the wind steps). Separate from the spans' \
    band margin.";

/// Size of a drawing, px.
pub const SIZE: egui::Vec2 = egui::vec2(120.0, 80.0);

/// The explanation of a setting: one short weak line and a **(?)**
/// after it, the longer text on hover of either (OHL-Design UI
/// review, 2026-10-26 — the help paragraphs behind a (?), one short line
/// kept).
pub fn explain(ui: &mut egui::Ui, short: &str, long: &str) {
    // One wrapped label and the (?) beside it (decided 2026-10-30: the
    // text overlapped the next row): a label measures its own height,
    // where a wrapped row in a grid cell was centred on a row too low.
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let width = (ui.available_width() - 24.0).max(80.0);
        ui.scope(|ui| {
            ui.set_max_width(width);
            ui.add(egui::Label::new(egui::RichText::new(short).small().weak()).wrap())
                .on_hover_text(long);
        });
        question(ui, long);
    });
}

/// A small **(?)**: `long` on hover.
pub fn question(ui: &mut egui::Ui, long: &str) -> egui::Response {
    ohl_ui::tool_window::question(ui, long)
}

/// The colours of a drawing in the theme: lines, faint lines, the thing
/// explained, the wire.
pub(crate) struct Ink {
    pub line: egui::Color32,
    pub faint: egui::Color32,
    pub key: egui::Color32,
    pub wire: egui::Color32,
}

/// A drawing's canvas, named `name` for screen readers (and tests).
fn canvas(ui: &mut egui::Ui, name: &str, tip: &str) -> (egui::Painter, egui::Rect, Ink) {
    canvas_of(ui, SIZE, name, tip)
}

/// A drawing's canvas of `size` ([`canvas`]).
pub(crate) fn canvas_of(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    name: &str,
    tip: &str,
) -> (egui::Painter, egui::Rect, Ink) {
    let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
    let name = name.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, &name));
    response.on_hover_text(tip);
    let v = ui.visuals();
    let rect = painter.clip_rect();
    painter.rect_filled(rect, 3.0, v.extreme_bg_color);
    let ink = Ink {
        line: v.text_color(),
        faint: v.weak_text_color(),
        key: v.warn_fg_color,
        wire: v.hyperlink_color,
    };
    (painter, rect, ink)
}

pub(crate) fn dashed(painter: &egui::Painter, a: egui::Pos2, b: egui::Pos2, color: egui::Color32) {
    painter.extend(egui::Shape::dashed_line(
        &[a, b],
        egui::Stroke::new(1.0, color),
        3.0,
        2.0,
    ));
}

pub(crate) fn text(painter: &egui::Painter, at: egui::Pos2, s: &str, color: egui::Color32) {
    painter.text(
        at,
        egui::Align2::LEFT_CENTER,
        s,
        egui::FontId::proportional(9.0),
        color,
    );
}

/// The falling tree: its trunk of height h, the root-ball hinge k·h from
/// it, the sector it sweeps (radius L = √(h² + (k·h)²)) down to the
/// ground, and the allowance A it must keep from the wire.
pub fn falling_tree(ui: &mut egui::Ui, k: f64, allowance: f64) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: falling tree",
        "A tree of height h turns about the edge of its root ball, k·h from its trunk; it sweeps \
         the sector of radius L = √(h² + (k·h)²) down to the ground. Where the sector comes \
         within A of a wire, the tree is a danger tree.",
    );
    let ground = r.bottom() - 10.0;
    let base = egui::pos2(r.left() + 22.0, ground);
    let h = 52.0_f32;
    let kh = (k.clamp(0.0, 0.5) as f32) * h;
    let hinge = egui::pos2(base.x + kh, ground);
    let len = h.hypot(kh);
    p.line_segment(
        [
            egui::pos2(r.left() + 4.0, ground),
            egui::pos2(r.right() - 4.0, ground),
        ],
        egui::Stroke::new(1.0, ink.faint),
    );
    // The trunk, the hinge.
    p.line_segment(
        [base, egui::pos2(base.x, ground - h)],
        egui::Stroke::new(2.0, ink.line),
    );
    p.circle_filled(hinge, 2.5, ink.key);
    if kh > 0.5 {
        p.line_segment([base, hinge], egui::Stroke::new(1.5, ink.key));
    }
    text(&p, egui::pos2(base.x + 2.0, ground + 5.0), "k·h", ink.key);
    // The sector swept from upright to the ground.
    let top = egui::pos2(base.x, ground - h);
    let a0 = (top.y - hinge.y).atan2(top.x - hinge.x);
    let pts: Vec<egui::Pos2> = (0..=24)
        .map(|i| {
            let a = a0 + (0.0 - a0) * i as f32 / 24.0;
            hinge + egui::vec2(a.cos(), a.sin()) * len
        })
        .collect();
    p.add(egui::Shape::line(pts, egui::Stroke::new(1.0, ink.line)));
    // The wire, A beyond the sector.
    let a = (allowance.clamp(0.0, 20.0) as f32) * 2.5;
    let dir = egui::vec2(0.7, -0.7);
    let edge = hinge + dir * len;
    let wire = edge + dir * a.max(3.0);
    p.circle_filled(wire, 3.0, ink.wire);
    dashed(&p, edge, wire, ink.key);
    text(&p, wire + egui::vec2(5.0, 0.0), "A", ink.key);
    text(
        &p,
        egui::pos2(base.x - 12.0, ground - h * 0.5),
        "h",
        ink.line,
    );
}

/// Grow-in: the wire, the required clearance c around it, then the
/// growth g until the next cut and the buffer b; a vegetation point
/// inside the outer ring grows in.
pub fn grow_in(ui: &mut egui::Ui, clearance: f64, growth: f64, buffer: f64) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: grow-in",
        "Around each wire position: the required clearance c, the growth g until the next cut, \
         the buffer b. A vegetation point closer than c + g + b grows in.",
    );
    let c = r.center() + egui::vec2(-18.0, -4.0);
    let total = (clearance + growth + buffer).max(1e-6);
    let scale = 34.0 / total as f32;
    let r1 = clearance.max(0.0) as f32 * scale;
    let r2 = r1 + growth.max(0.0) as f32 * scale;
    let r3 = r2 + buffer.max(0.0) as f32 * scale;
    p.circle_stroke(c, r1, egui::Stroke::new(1.5, ink.key));
    if r2 > r1 + 0.5 {
        p.circle_stroke(c, r2, egui::Stroke::new(1.0, ink.line));
    }
    if r3 > r2 + 0.5 {
        p.circle_stroke(c, r3, egui::Stroke::new(1.0, ink.faint));
    }
    p.circle_filled(c, 3.0, ink.wire);
    // A tree point inside the outer ring.
    let q = c + egui::vec2(r3 * 0.55, r3 * 0.6);
    p.circle_filled(q, 2.5, ink.line);
    let x = r.right() - 34.0;
    text(&p, egui::pos2(x, r.top() + 12.0), "c", ink.key);
    text(&p, egui::pos2(x, r.top() + 26.0), "+ g", ink.line);
    text(&p, egui::pos2(x, r.top() + 40.0), "+ b", ink.faint);
}

/// Grow-in by a rectangle (3 Rules): the horizontal and the vertical
/// distance round a wire, with the growth and the buffer.
pub fn grow_in_rectangle(ui: &mut egui::Ui, half: [f64; 2], (growth, buffer): (f64, f64)) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: grow-in by a rectangle",
        "Around each wire position: the horizontal distance to each side and the vertical one \
         up and down, then the growth g until the next cut and the buffer b, both ways. A \
         vegetation point nearer than both grows in.",
    );
    let c = r.center() + egui::vec2(-18.0, -4.0);
    let more = growth.max(0.0) + buffer.max(0.0);
    let total = (half[0].max(half[1]) + more).max(1e-6);
    let scale = 34.0 / total as f32;
    let round = |extra: f64| {
        let side = |d: f64| 2.0 * (d.max(0.0) + extra) as f32 * scale;
        egui::Rect::from_center_size(c, egui::vec2(side(half[0]), side(half[1])))
    };
    let draw = |extra: f64, width: f32, color: egui::Color32| {
        p.rect_stroke(
            round(extra),
            0.0,
            egui::Stroke::new(width, color),
            egui::StrokeKind::Middle,
        );
    };
    draw(0.0, 1.5, ink.key);
    if growth > 0.0 {
        draw(growth, 1.0, ink.line);
    }
    if buffer > 0.0 {
        draw(more, 1.0, ink.faint);
    }
    p.circle_filled(c, 3.0, ink.wire);
    // A tree point in a corner: outside the circle, inside the rectangle.
    let outer = round(more);
    p.circle_filled(outer.max - egui::vec2(5.0, 5.0), 2.5, ink.line);
    let x = r.right() - 34.0;
    text(&p, egui::pos2(x, r.top() + 12.0), "h × v", ink.key);
    text(&p, egui::pos2(x, r.top() + 26.0), "+ g", ink.line);
    text(&p, egui::pos2(x, r.top() + 40.0), "+ b", ink.faint);
}

/// The wind positions of a span seen along it: still, blown left and
/// right; the swing arc between them; the steps of a stepped wind.
pub fn wind_positions(ui: &mut egui::Ui, arc: bool, steps: usize) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: wind positions",
        "Seen along the span: the wire still, and blown to the left and to the right by the \
         case's wind; the swing arc is every position between; wind steps add the positions at \
         every pressure from 0 to the case's, from each side.",
    );
    let top = egui::pos2(r.center().x, r.top() + 10.0);
    let len = 54.0;
    let phi = 0.75_f32;
    let at = |a: f32| top + egui::vec2(a.sin(), a.cos()) * len;
    if arc {
        let pts: Vec<egui::Pos2> = (0..=24)
            .map(|i| at(-phi + 2.0 * phi * i as f32 / 24.0))
            .collect();
        p.add(egui::Shape::line(pts, egui::Stroke::new(2.0, ink.key)));
    }
    for a in [-phi, 0.0, phi] {
        p.line_segment([top, at(a)], egui::Stroke::new(1.0, ink.faint));
        p.circle_filled(at(a), 3.0, ink.wire);
    }
    let n = steps.min(12);
    for i in 1..n {
        let t = i as f32 / n as f32;
        for s in [-1.0, 1.0] {
            p.circle_stroke(at(s * phi * t), 2.5, egui::Stroke::new(1.0, ink.key));
        }
    }
    text(
        &p,
        egui::pos2(r.left() + 4.0, r.top() + 8.0),
        "left",
        ink.line,
    );
    text(
        &p,
        egui::pos2(r.right() - 26.0, r.top() + 8.0),
        "right",
        ink.line,
    );
}

/// A tree base: the ground under a vegetation point is taken from the
/// ground surface only with a ground point within the distance in plan.
pub fn tree_base(ui: &mut egui::Ui, limit: Option<f64>) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: tree base",
        "The tree's base is the ground below its top, taken only when a ground point (a TIN \
         vertex: LiDAR ground or survey) lies within this distance in plan; else the point gets \
         no fall-in check.",
    );
    let ground = r.bottom() - 16.0;
    let tree = egui::pos2(r.center().x, r.top() + 12.0);
    p.line_segment(
        [
            egui::pos2(r.left() + 4.0, ground),
            egui::pos2(r.right() - 4.0, ground),
        ],
        egui::Stroke::new(1.0, ink.faint),
    );
    let base = egui::pos2(tree.x, ground);
    dashed(&p, tree, base, ink.line);
    p.circle_filled(tree, 3.0, ink.line);
    let rad = limit.map_or(48.0, |d| (d.clamp(0.0, 20.0) as f32) * 5.0 + 4.0);
    p.line_segment(
        [base - egui::vec2(rad, 0.0), base + egui::vec2(rad, 0.0)],
        egui::Stroke::new(2.0, ink.key),
    );
    for x in [-50.0_f32, -14.0, 30.0] {
        let g = egui::pos2(base.x + x, ground);
        let near = x.abs() <= rad;
        p.circle_filled(g, 2.5, if near { ink.key } else { ink.faint });
    }
    text(
        &p,
        egui::pos2(r.left() + 4.0, r.bottom() - 6.0),
        if limit.is_some() {
            "nearest ground point"
        } else {
            "no limit"
        },
        ink.key,
    );
}

/// Unbalanced ice: one span iced more than its neighbours sags further.
pub fn unbalanced_ice(ui: &mut egui::Ui, on: bool) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: unbalanced ice",
        "Unbalanced ice: the span checked carries more ice than its neighbours (the case's \
         ice on it alone, more radial ice, more ice load per wire, or a load at mid-span); it \
         sags further, its strings swing towards it.",
    );
    let y = r.top() + 16.0;
    let xs = [
        r.left() + 8.0,
        r.left() + 42.0,
        r.right() - 42.0,
        r.right() - 8.0,
    ];
    for x in xs {
        p.line_segment(
            [egui::pos2(x, y - 6.0), egui::pos2(x, r.bottom() - 6.0)],
            egui::Stroke::new(1.5, ink.faint),
        );
    }
    for (k, w) in xs.windows(2).enumerate() {
        let iced = on && k == 1;
        let sag = if iced { 34.0 } else { 16.0 };
        let pts: Vec<egui::Pos2> = (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                egui::pos2(w[0] + (w[1] - w[0]) * t, y + 4.0 * sag * t * (1.0 - t))
            })
            .collect();
        p.add(egui::Shape::line(
            pts,
            egui::Stroke::new(
                if iced { 3.0 } else { 1.5 },
                if iced { ink.key } else { ink.wire },
            ),
        ));
    }
}

/// The vertical zone, seen along the line: the wire, the zone `width`
/// on each side straight below it, a point in it and its vertical
/// distance; `depth` written under it (the slice along the line).
pub fn vertical_zone(ui: &mut egui::Ui, width: f64, depth: f64) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: vertical zone",
        "Seen along the line: points within the width on each side of the wire (in plan) count; \
         the clearance is the height of the wire's lowest point over them (its highest for a \
         point above). Along the line the wire is taken at its lowest over the depth around each \
         point.",
    );
    let wire = egui::pos2(r.center().x, r.top() + 16.0);
    let ground = r.bottom() - 12.0;
    let w = (width.clamp(0.0, 10.0) as f32) * 5.0 + 3.0;
    p.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(wire.x - w, wire.y + 4.0),
            egui::pos2(wire.x + w, ground),
        ),
        0.0,
        ink.faint.gamma_multiply(0.25),
    );
    dashed(
        &p,
        egui::pos2(wire.x - w, wire.y),
        egui::pos2(wire.x - w, ground),
        ink.key,
    );
    dashed(
        &p,
        egui::pos2(wire.x + w, wire.y),
        egui::pos2(wire.x + w, ground),
        ink.key,
    );
    p.line_segment(
        [
            egui::pos2(r.left() + 4.0, ground),
            egui::pos2(r.right() - 4.0, ground),
        ],
        egui::Stroke::new(1.0, ink.faint),
    );
    p.circle_filled(wire, 3.0, ink.wire);
    let q = egui::pos2(wire.x + w * 0.5, ground - 14.0);
    p.circle_filled(q, 2.5, ink.line);
    p.line_segment(
        [egui::pos2(q.x, wire.y), q],
        egui::Stroke::new(1.0, ink.key),
    );
    text(
        &p,
        egui::pos2(wire.x + w + 3.0, wire.y + 10.0),
        "width",
        ink.key,
    );
    text(
        &p,
        egui::pos2(r.left() + 4.0, r.bottom() - 5.0),
        &format!("depth {depth:.2} m"),
        ink.line,
    );
}

/// The radial distance: the wire seen along the line, a point and the
/// circle of its distance.
pub fn radial_zone(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: radial distance",
        "Seen along the line: the shortest 3D distance from the wire's surface (each subconductor \
         of a bundle) to a point or the ground, in any direction.",
    );
    let wire = egui::pos2(r.center().x - 10.0, r.center().y - 6.0);
    let q = wire + egui::vec2(26.0, 20.0);
    let d = (q - wire).length();
    p.circle_stroke(wire, d, egui::Stroke::new(1.0, ink.faint));
    p.circle_filled(wire, 3.0, ink.wire);
    p.circle_filled(q, 2.5, ink.line);
    p.line_segment([wire, q], egui::Stroke::new(1.5, ink.key));
    text(&p, wire + egui::vec2(8.0, 2.0), "d", ink.key);
}

/// The safety distance, seen along the wire: the conductor, the distance
/// d around its surface and the margin beyond it (dashed).
pub fn safety_distance(ui: &mut egui::Ui, distance: f64, margin: f64) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: safety distance",
        "Seen along the wire: the volume reaches the distance d from the conductor's surface (each \
         subconductor of a bundle, iced in a case with ice), then the margin, in every direction \
         and in every wire position.",
    );
    let c = r.center() + egui::vec2(-18.0, 0.0);
    let total = (distance + margin).max(1e-6);
    let scale = 32.0 / total as f32;
    let conductor = 3.0;
    let r1 = conductor + distance.max(0.0) as f32 * scale;
    let r2 = r1 + margin.max(0.0) as f32 * scale;
    p.circle_filled(c, r1, ink.key.gamma_multiply(0.12));
    p.circle_stroke(c, r1, egui::Stroke::new(1.5, ink.key));
    if r2 > r1 + 0.5 {
        p.extend(egui::Shape::dashed_line(
            &(0..=40)
                .map(|i| {
                    let a = i as f32 / 40.0 * std::f32::consts::TAU;
                    c + egui::vec2(a.cos(), a.sin()) * r2
                })
                .collect::<Vec<_>>(),
            egui::Stroke::new(1.0, ink.line),
            3.0,
            2.0,
        ));
    }
    p.circle_filled(c, conductor, ink.wire);
    p.line_segment(
        [c + egui::vec2(conductor, 0.0), c + egui::vec2(r1, 0.0)],
        egui::Stroke::new(1.0, ink.key),
    );
    let x = r.right() - 40.0;
    text(&p, egui::pos2(x, r.top() + 14.0), "d", ink.key);
    text(&p, egui::pos2(x, r.top() + 28.0), "+ margin", ink.line);
}

/// One volume per wire, per circuit or per system: two circuits of
/// three wires (the first two of one system), and the outlines a volume
/// takes.
pub fn volume_grouping(ui: &mut egui::Ui, grouping: ohl_clearance::safety_volume::Grouping) {
    use ohl_clearance::safety_volume::Grouping;
    let (p, r, ink) = canvas(
        ui,
        "drawing: grouping",
        "Seen along the line, two systems: per wire each conductor has a volume of its own; per \
         circuit the phases of a circuit are one volume; per system every circuit of one \
         electrical system is one volume.",
    );
    let y0 = r.top() + 22.0;
    let dx = 14.0;
    let left = [
        egui::pos2(r.left() + 18.0, y0),
        egui::pos2(r.left() + 18.0, y0 + dx * 1.6),
        egui::pos2(r.left() + 18.0, y0 + dx * 3.2),
    ];
    let mid = left.map(|q| q + egui::vec2(28.0, 0.0));
    let right = left.map(|q| q + egui::vec2(78.0, 0.0));
    let blob = |pts: &[egui::Pos2]| {
        let min = pts
            .iter()
            .fold(egui::pos2(f32::MAX, f32::MAX), |a, b| a.min(*b));
        let max = pts
            .iter()
            .fold(egui::pos2(f32::MIN, f32::MIN), |a, b| a.max(*b));
        p.rect_stroke(
            egui::Rect::from_min_max(min, max).expand(6.0),
            6.0,
            egui::Stroke::new(1.2, ink.key),
            egui::StrokeKind::Middle,
        );
    };
    match grouping {
        Grouping::Wire => {
            for q in left.iter().chain(&mid).chain(&right) {
                blob(&[*q]);
            }
        }
        Grouping::Circuit => {
            blob(&left);
            blob(&mid);
            blob(&right);
        }
        Grouping::System => {
            let both: Vec<egui::Pos2> = left.iter().chain(&mid).copied().collect();
            blob(&both);
            blob(&right);
        }
    }
    for q in left.iter().chain(&mid).chain(&right) {
        p.circle_filled(*q, 3.0, ink.wire);
    }
    text(
        &p,
        egui::pos2(r.left() + 6.0, r.top() + 8.0),
        "system A",
        ink.line,
    );
    text(
        &p,
        egui::pos2(r.left() + 84.0, r.top() + 8.0),
        "B",
        ink.line,
    );
}

/// The mesh and the exact volume: a smooth part of the surface (an arc),
/// the triangles' sides outside it by at most the tolerance; where two
/// tubes meet, the sides bridge the groove.
pub fn mesh_outside(ui: &mut egui::Ui, tolerance: f64) {
    let (p, r, ink) = canvas(
        ui,
        "drawing: mesh outside",
        "The exact volume (solid) and the mesh (its triangles' sides, dashed): the mesh holds the \
         exact volume whole, never inside it, and lies outside it by at most the tolerance where \
         the volume is smooth. Where two tubes meet, the triangles bridge the groove between them \
         (up to one grid cell farther out).",
    );
    let ground = r.bottom() - 18.0;
    // Two tubes meeting: two circles' upper halves, joined at a groove.
    let ra = 24.0_f32;
    let ca = egui::pos2(r.left() + 34.0, ground);
    let cb = egui::pos2(r.left() + 70.0, ground);
    let arc = |c: egui::Pos2, from: f32, to: f32| -> Vec<egui::Pos2> {
        (0..=20)
            .map(|i| {
                let a = from + (to - from) * i as f32 / 20.0;
                c + egui::vec2(a.cos(), -a.sin()) * ra
            })
            .collect()
    };
    // Where the circles cross: x half-way, y from the radius.
    let half = (cb.x - ca.x) / 2.0;
    let meet = (ra * ra - half * half).max(0.0).sqrt();
    let a_meet = meet.atan2(half);
    let mut exact = arc(ca, std::f32::consts::PI, a_meet);
    exact.extend(arc(cb, std::f32::consts::PI - a_meet, 0.0));
    p.add(egui::Shape::line(exact, egui::Stroke::new(1.5, ink.wire)));
    // The mesh: chords pushed out by the tolerance, a side across the
    // groove.
    let out = 2.0 + (tolerance.clamp(0.0, 1.0) as f32) * 6.0;
    let mesh: Vec<egui::Pos2> = [
        (ca, std::f32::consts::PI),
        (ca, 2.4),
        (ca, 1.7),
        (cb, 1.4),
        (cb, 0.7),
        (cb, 0.0),
    ]
    .iter()
    .map(|(c, a)| *c + egui::vec2(a.cos(), -a.sin()) * (ra + out))
    .collect();
    p.extend(egui::Shape::dashed_line(
        &mesh,
        egui::Stroke::new(1.0, ink.key),
        3.0,
        2.0,
    ));
    text(
        &p,
        egui::pos2(r.left() + 4.0, r.bottom() - 8.0),
        &format!("outside by ≤ {tolerance:.2} m"),
        ink.key,
    );
    text(
        &p,
        egui::pos2((ca.x + cb.x) / 2.0 - 8.0, ground - meet - 14.0),
        "groove",
        ink.line,
    );
}

/// The heat balance of a conductor (Thermal rating): the current's Joule
/// heat and the sun heat it; the wind (convection) and its radiation cool
/// it. The ampacity is the current at which they balance at the maximum
/// temperature.
pub fn heat_balance(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: heat balance",
        "Seen along the wire: Joule heat I²R and the sun's heat in; convection (the wind) and \
         radiation out. The ampacity is the current I for which heat in = heat out at the \
         maximum conductor temperature.",
    );
    let c = egui::pos2(r.center().x + 6.0, r.center().y + 4.0);
    p.circle_filled(c, 11.0, ink.wire);
    // Dark on the wire's colour, in either theme.
    text(&p, c + egui::vec2(-7.0, 0.0), "I²R", egui::Color32::BLACK);
    let s = egui::Stroke::new(1.3, ink.key);
    // The sun, top left, heating it.
    let sun = egui::pos2(r.left() + 16.0, r.top() + 14.0);
    p.circle_stroke(sun, 5.0, egui::Stroke::new(1.0, ink.key));
    p.arrow(sun + egui::vec2(6.0, 4.0), (c - sun) * 0.55, s);
    text(&p, sun + egui::vec2(9.0, -6.0), "solar", ink.key);
    // The wind, from the left, carrying heat away to the right.
    let cool = egui::Stroke::new(1.3, ink.line);
    for dy in [-5.0, 5.0] {
        p.line_segment(
            [
                egui::pos2(r.left() + 6.0, c.y + dy),
                egui::pos2(c.x - 16.0, c.y + dy),
            ],
            egui::Stroke::new(1.0, ink.faint),
        );
    }
    p.arrow(c + egui::vec2(14.0, 0.0), egui::vec2(26.0, 0.0), cool);
    text(&p, c + egui::vec2(16.0, -8.0), "convection", ink.line);
    p.arrow(c + egui::vec2(9.0, 9.0), egui::vec2(16.0, 14.0), cool);
    text(&p, c + egui::vec2(12.0, 26.0), "radiation", ink.line);
    text(
        &p,
        egui::pos2(r.left() + 4.0, r.bottom() - 8.0),
        "wind",
        ink.faint,
    );
}

/// A step of current (Thermal rating › Step change): the current steps up
/// at t = 0; the conductor temperature rises from the steady temperature
/// before the step towards the steady temperature after it, slowed by the
/// conductor's heat capacity.
pub fn step_change(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: step change",
        "The current steps from I₀ to I₁ at t = 0; the temperature rises from the steady T₀ \
         towards the steady T₁, about two thirds of the way in one time constant (some \
         minutes for line conductors), heat capacity slowing it.",
    );
    let (left, right) = (r.left() + 16.0, r.right() - 8.0);
    let (top, bottom) = (r.top() + 12.0, r.bottom() - 12.0);
    p.line_segment(
        [egui::pos2(left, bottom), egui::pos2(right, bottom)],
        egui::Stroke::new(1.0, ink.line),
    );
    p.line_segment(
        [egui::pos2(left, bottom), egui::pos2(left, top)],
        egui::Stroke::new(1.0, ink.line),
    );
    // The current: a step (faint).
    let step_x = left + 18.0;
    p.add(egui::Shape::line(
        vec![
            egui::pos2(left, bottom - 10.0),
            egui::pos2(step_x, bottom - 10.0),
            egui::pos2(step_x, bottom - 26.0),
            egui::pos2(right, bottom - 26.0),
        ],
        egui::Stroke::new(1.0, ink.faint),
    ));
    text(&p, egui::pos2(right - 12.0, bottom - 32.0), "I", ink.faint);
    // The temperature: from T₀ towards T₁.
    let (t0, t1) = (bottom - 34.0, top + 6.0);
    dashed(&p, egui::pos2(step_x, t1), egui::pos2(right, t1), ink.key);
    text(&p, egui::pos2(right - 16.0, t1 + 7.0), "T₁", ink.key);
    let curve: Vec<egui::Pos2> = (0..=40)
        .map(|k| {
            let x = step_x + (right - step_x) * k as f32 / 40.0;
            let tau = (right - step_x) / 4.0;
            let y = t1 + (t0 - t1) * (-(x - step_x) / tau).exp();
            egui::pos2(x, y)
        })
        .collect();
    p.line_segment(
        [egui::pos2(left, t0), egui::pos2(step_x, t0)],
        egui::Stroke::new(1.5, ink.wire),
    );
    p.add(egui::Shape::line(curve, egui::Stroke::new(1.5, ink.wire)));
    text(&p, egui::pos2(left + 2.0, t0 - 7.0), "T₀", ink.wire);
    text(
        &p,
        egui::pos2(step_x - 4.0, bottom + 6.0),
        "t = 0",
        ink.faint,
    );
}

/// The clearance-limited temperature (Thermal rating): the span sags as
/// the wire heats; the limit is the temperature at which its lowest point
/// reaches the clearance the rules ask above the ground.
pub fn clearance_limit(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: clearance-limited temperature",
        "The section is solved again at higher temperatures in the weather case heated; the \
         limit is the highest temperature at which the ground and point rules are still met \
         (found by a scan, then halving, to the tolerance).",
    );
    let (a, b) = (
        egui::pos2(r.left() + 10.0, r.top() + 10.0),
        egui::pos2(r.right() - 10.0, r.top() + 10.0),
    );
    p.line_segment(
        [a, a + egui::vec2(0.0, 52.0)],
        egui::Stroke::new(1.5, ink.line),
    );
    p.line_segment(
        [b, b + egui::vec2(0.0, 52.0)],
        egui::Stroke::new(1.5, ink.line),
    );
    let ground = r.bottom() - 10.0;
    p.line_segment(
        [
            egui::pos2(r.left() + 4.0, ground),
            egui::pos2(r.right() - 4.0, ground),
        ],
        egui::Stroke::new(1.0, ink.line),
    );
    let rule = ground - 14.0;
    dashed(
        &p,
        egui::pos2(r.left() + 4.0, rule),
        egui::pos2(r.right() - 4.0, rule),
        ink.key,
    );
    text(
        &p,
        egui::pos2(r.right() - 34.0, rule + 7.0),
        "rule",
        ink.key,
    );
    let sag = |depth: f32| -> Vec<egui::Pos2> {
        (0..=24)
            .map(|k| {
                let t = k as f32 / 24.0;
                egui::pos2(a.x + (b.x - a.x) * t, a.y + 4.0 * depth * t * (1.0 - t))
            })
            .collect()
    };
    p.add(egui::Shape::line(
        sag(22.0),
        egui::Stroke::new(1.0, ink.faint),
    ));
    p.add(egui::Shape::line(
        sag(rule - a.y),
        egui::Stroke::new(1.5, ink.wire),
    ));
    text(
        &p,
        egui::pos2(r.center().x - 30.0, a.y + 16.0),
        "cold",
        ink.faint,
    );
    text(
        &p,
        egui::pos2(r.left() + 16.0, rule - 8.0),
        "at the limit",
        ink.wire,
    );
}

/// The loads on a structure (Structure loads): a tower, a string hanging
/// from a structure point, the wire's pull on both sides; at the point,
/// the load split into T (across the line), L (along it) and V (down).
pub fn structure_loads(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 100.0),
        "drawing: structure loads",
        "At each structure point: the forces of the strings hanging from it, from the wires \
         solved in the load case's weather case, split into T across the line (the bisector at \
         an angle), L along it and V down, then times the load case's factors.",
    );
    let base = egui::pos2(r.left() + 46.0, r.bottom() - 6.0);
    let top = egui::pos2(base.x, r.top() + 10.0);
    let s = egui::Stroke::new(1.5, ink.line);
    // The tower: two legs and a cross-arm.
    p.line_segment([base + egui::vec2(-12.0, 0.0), top], s);
    p.line_segment([base + egui::vec2(12.0, 0.0), top], s);
    let arm = egui::pos2(top.x, top.y + 14.0);
    let point = egui::pos2(arm.x + 30.0, arm.y);
    p.line_segment([arm + egui::vec2(-20.0, 0.0), point], s);
    p.circle_filled(point, 2.5, ink.key);
    // The string and the wire through its clamp.
    let clamp = point + egui::vec2(0.0, 16.0);
    p.line_segment([point, clamp], egui::Stroke::new(1.2, ink.faint));
    p.line_segment(
        [clamp + egui::vec2(-38.0, 8.0), clamp],
        egui::Stroke::new(1.3, ink.wire),
    );
    p.line_segment(
        [clamp, clamp + egui::vec2(38.0, 10.0)],
        egui::Stroke::new(1.3, ink.wire),
    );
    // The load at the point: V down, T across (drawn to the right), L
    // along (drawn into the page, slanted).
    let k = egui::Stroke::new(1.4, ink.key);
    let at = egui::pos2(r.right() - 46.0, r.top() + 30.0);
    p.circle_filled(at, 2.5, ink.key);
    p.arrow(at, egui::vec2(0.0, 26.0), k);
    text(&p, at + egui::vec2(4.0, 30.0), "V", ink.key);
    p.arrow(at, egui::vec2(28.0, 0.0), k);
    text(&p, at + egui::vec2(30.0, 0.0), "T", ink.key);
    p.arrow(at, egui::vec2(-16.0, -14.0), k);
    text(&p, at + egui::vec2(-24.0, -18.0), "L", ink.key);
    dashed(&p, point, at, ink.faint);
}

/// Points of a hanging wire from `a` to `b` sagging `depth` px at its
/// middle (a parabola, as the drawings show a span).
fn sag_line(a: egui::Pos2, b: egui::Pos2, depth: f32) -> Vec<egui::Pos2> {
    (0..=24)
        .map(|k| {
            let t = k as f32 / 24.0;
            egui::pos2(
                a.x + (b.x - a.x) * t,
                a.y + (b.y - a.y) * t + 4.0 * depth * t * (1.0 - t),
            )
        })
        .collect()
}

/// The tension check (Wire tensions): a span between two supports of
/// different heights, its tension largest at the higher support; the
/// horizontal tension the same all along; the rule's factor × RTS.
pub fn tension_check(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: wire tension",
        "The tension along a span is largest at its higher support (T); its horizontal part H \
         is the same all along. The rule checks T (or H, as it says) against its factor × the \
         wire type's rated tensile strength.",
    );
    let a = egui::pos2(r.left() + 18.0, r.top() + 34.0);
    let b = egui::pos2(r.right() - 22.0, r.top() + 14.0);
    let s = egui::Stroke::new(1.5, ink.line);
    p.line_segment([a, egui::pos2(a.x, r.bottom() - 6.0)], s);
    p.line_segment([b, egui::pos2(b.x, r.bottom() - 6.0)], s);
    p.add(egui::Shape::line(
        sag_line(a, b, 30.0),
        egui::Stroke::new(1.5, ink.wire),
    ));
    let k = egui::Stroke::new(1.4, ink.key);
    // At the higher support: the tension along the wire, and H.
    p.arrow(b, egui::vec2(-28.0, 18.0), k);
    text(&p, b + egui::vec2(-36.0, 24.0), "T", ink.key);
    p.arrow(b, egui::vec2(-28.0, 0.0), egui::Stroke::new(1.0, ink.faint));
    text(&p, b + egui::vec2(-38.0, -6.0), "H", ink.faint);
    text(
        &p,
        egui::pos2(r.left() + 28.0, r.bottom() - 10.0),
        "T ≤ factor × RTS",
        ink.key,
    );
}

/// The string check (String checks): a suspension string swung by the
/// wind, its axial force F against its maximum load and its swing angle
/// against its limit; a string pulled up by the wire goes slack (uplift).
pub fn string_check(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: string load, swing and uplift",
        "Each string as solved: its axial force F against its maximum load; its swing φ from \
         straight down against its limits; a suspension string whose wire pulls it up goes \
         slack (uplift) and fails.",
    );
    let s = egui::Stroke::new(1.5, ink.line);
    // A cross-arm with the swung string.
    let top = egui::pos2(r.left() + 46.0, r.top() + 12.0);
    p.line_segment(
        [top + egui::vec2(-34.0, 0.0), top + egui::vec2(24.0, 0.0)],
        s,
    );
    let down = top + egui::vec2(0.0, 52.0);
    dashed(&p, top, down, ink.faint);
    let clamp = top + egui::vec2(24.0, 46.0);
    p.line_segment([top, clamp], egui::Stroke::new(2.0, ink.wire));
    p.circle_filled(clamp, 2.5, ink.wire);
    text(&p, top + egui::vec2(4.0, 30.0), "φ", ink.key);
    p.arrow(clamp, (top - clamp) * 0.45, egui::Stroke::new(1.4, ink.key));
    text(&p, clamp + egui::vec2(4.0, -14.0), "F", ink.key);
    text(
        &p,
        egui::pos2(r.left() + 6.0, r.bottom() - 8.0),
        "wind",
        ink.faint,
    );
    // Uplift: the wire lower on both sides pulls the clamp up, the string
    // slack.
    let top2 = egui::pos2(r.right() - 36.0, r.top() + 34.0);
    p.line_segment(
        [top2 + egui::vec2(-14.0, 0.0), top2 + egui::vec2(14.0, 0.0)],
        s,
    );
    let clamp2 = top2 + egui::vec2(0.0, -10.0);
    p.add(egui::Shape::line(
        vec![
            top2,
            top2 + egui::vec2(3.0, -4.0),
            top2 + egui::vec2(-2.0, -7.0),
            clamp2,
        ],
        egui::Stroke::new(1.2, ink.key),
    ));
    p.line_segment(
        [clamp2 + egui::vec2(-30.0, 26.0), clamp2],
        egui::Stroke::new(1.3, ink.wire),
    );
    p.line_segment(
        [clamp2, clamp2 + egui::vec2(30.0, 26.0)],
        egui::Stroke::new(1.3, ink.wire),
    );
    text(&p, top2 + egui::vec2(-16.0, 24.0), "uplift", ink.key);
}

/// The internal clearance (Internal clearances): a live part near a
/// member of the structure's body, the distance to the member's surface
/// against the rule's distance at the part's voltage.
pub fn internal_clearance(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: internal clearance",
        "At a structure with a body: from each live part (conductor, jumper, a string's live \
         end) to the surface of every member, against the rule's distance at the part's voltage \
         (the dashed circle). Where a member's section is unknown, to its centre line.",
    );
    let s = egui::Stroke::new(1.5, ink.line);
    // A lattice: two legs and bracing.
    let (l, rr) = (r.left() + 30.0, r.left() + 70.0);
    let (t, b) = (r.top() + 8.0, r.bottom() - 6.0);
    p.line_segment([egui::pos2(l, b), egui::pos2(l + 8.0, t)], s);
    p.line_segment([egui::pos2(rr, b), egui::pos2(rr - 8.0, t)], s);
    for k in 0..3 {
        let y0 = b - k as f32 * 24.0;
        let y1 = y0 - 24.0;
        p.line_segment(
            [
                egui::pos2(l + 2.0 + k as f32 * 2.6, y0),
                egui::pos2(rr - 4.6 - k as f32 * 2.6, y1),
            ],
            egui::Stroke::new(1.0, ink.line),
        );
    }
    // A cross-arm member, drawn with its width.
    let arm_y = r.top() + 22.0;
    p.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(rr - 8.0, arm_y - 2.5),
            egui::pos2(r.right() - 20.0, arm_y + 2.5),
        ),
        1.0,
        ink.line,
    );
    // The live part (a jumper's point) below it.
    let live = egui::pos2(r.right() - 58.0, arm_y + 34.0);
    p.circle_filled(live, 3.0, ink.wire);
    p.circle_stroke(live, 24.0, egui::Stroke::new(1.0, ink.faint));
    p.arrow(
        live,
        egui::vec2(0.0, arm_y + 2.5 - live.y),
        egui::Stroke::new(1.4, ink.key),
    );
    text(&p, live + egui::vec2(4.0, -14.0), "d", ink.key);
    text(&p, live + egui::vec2(14.0, 18.0), "rule", ink.faint);
}

/// The galloping ellipses (Galloping): around each wire an ellipse sized
/// from its sag; the distance between two wires' ellipses against the
/// file's requirement.
pub fn galloping_ellipses(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: galloping ellipses",
        "Seen along the line at mid-span: around each wire an ellipse whose axes A and B come \
         from its sag by the method's coefficients (often tilted, its centre above the wire); \
         the clearance is the shortest distance between two wires' ellipses, less the wires' \
         outer radii.",
    );
    let w1 = egui::pos2(r.left() + 52.0, r.top() + 30.0);
    let w2 = egui::pos2(r.left() + 120.0, r.top() + 58.0);
    let ellipse = |c: egui::Pos2, a: f32, b: f32| -> Vec<egui::Pos2> {
        (0..=40)
            .map(|k| {
                let t = k as f32 / 40.0 * std::f32::consts::TAU;
                egui::pos2(c.x + a * t.cos(), c.y - 6.0 + b * t.sin())
            })
            .collect()
    };
    for c in [w1, w2] {
        p.add(egui::Shape::closed_line(
            ellipse(c, 14.0, 22.0),
            egui::Stroke::new(1.2, ink.faint),
        ));
        p.circle_filled(c, 3.0, ink.wire);
    }
    // The gap between them.
    let a = egui::pos2(w1.x + 12.0, w1.y + 4.0);
    let b = egui::pos2(w2.x - 12.0, w2.y - 16.0);
    p.line_segment([a, b], egui::Stroke::new(1.4, ink.key));
    // The theory's names (2026-11-15): A and B the axes, the clearance
    // between the ellipses (c is the centre's offset there).
    text(
        &p,
        egui::pos2((a.x + b.x) / 2.0 + 4.0, (a.y + b.y) / 2.0 - 4.0),
        "clearance",
        ink.key,
    );
    text(
        &p,
        w1 + egui::vec2(-50.0, -26.0),
        "A, B from sag",
        ink.faint,
    );
}

/// The ice shedding jump (Ice shedding): seen from the side, the wire
/// above iced, the lower wire iced, bare at rest (dashed) and jumped by
/// k × the rise; the clearance c from the jumped wire to the wire above.
pub fn ice_jump(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: ice shedding jump",
        "From the side: the wire above keeps its ice; the lower wire iced (solid), bare at rest \
         (dashed, Δ above it at mid-span) and jumped (k Δ above it); the clearance c is the \
         shortest distance from the jumped wire to the wire above.",
    );
    let (a, b) = (
        egui::pos2(r.left() + 10.0, r.top() + 22.0),
        egui::pos2(r.right() - 10.0, r.top() + 22.0),
    );
    let above = sag_line(
        egui::pos2(a.x, a.y - 14.0),
        egui::pos2(b.x, b.y - 14.0),
        34.0,
    );
    p.add(egui::Shape::line(above, egui::Stroke::new(1.4, ink.faint)));
    p.add(egui::Shape::line(
        sag_line(a, b, 60.0),
        egui::Stroke::new(1.6, ink.wire),
    ));
    let bare = sag_line(a, b, 44.0);
    for w in bare.windows(2).step_by(2) {
        p.line_segment([w[0], w[1]], egui::Stroke::new(1.0, ink.line));
    }
    p.add(egui::Shape::line(
        sag_line(a, b, 30.0),
        egui::Stroke::new(1.6, ink.key),
    ));
    let m = (a.x + b.x) / 2.0;
    p.line_segment(
        [egui::pos2(m, a.y + 30.0), egui::pos2(m, a.y + 20.0)],
        egui::Stroke::new(1.2, ink.key),
    );
    text(&p, egui::pos2(m + 4.0, a.y + 16.0), "c", ink.key);
    text(&p, egui::pos2(m + 4.0, a.y + 46.0), "k Δ", ink.key);
}

/// The ice shedding jump followed over time (Ice shedding): the section as
/// point masses, one span of it shed, its shape at the moment it comes
/// nearest, the greatest heights.
pub fn ice_jump_over_time(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(260.0, 100.0),
        "drawing: ice shedding over time",
        "From the side: a section as point masses joined by elastic bars. The span in the middle \
         sheds its ice and jumps; the strings swing, so its neighbours move too. Solid: the wire \
         at the moment it comes nearest to the wire above, at the distance d. Dashed: the \
         greatest height of each place, reached at different moments.",
    );
    let y = r.top() + 40.0;
    let x = |k: f32| r.left() + 10.0 + k * (r.width() - 20.0) / 3.0;
    let at = |k: f32, up: f32| egui::pos2(x(k), y - up);
    p.add(egui::Shape::line(
        sag_line(at(1.0, 26.0), at(2.0, 26.0), 22.0),
        egui::Stroke::new(1.4, ink.faint),
    ));
    for k in 0..4 {
        let k = k as f32;
        p.line_segment([at(k, 26.0), at(k, 0.0)], egui::Stroke::new(1.0, ink.line));
    }
    for (k, sag) in [(0.0, 46.0), (1.0, 14.0), (2.0, 46.0)] {
        let wire = sag_line(at(k, 0.0), at(k + 1.0, 0.0), sag);
        for q in wire.iter().step_by(3) {
            p.circle_filled(*q, 1.8, if k == 1.0 { ink.key } else { ink.wire });
        }
        let colour = if k == 1.0 { ink.key } else { ink.wire };
        p.add(egui::Shape::line(wire, egui::Stroke::new(1.4, colour)));
    }
    p.extend(egui::Shape::dashed_line(
        &sag_line(at(1.0, 0.0), at(2.0, 0.0), 8.0),
        egui::Stroke::new(1.0, ink.line),
        3.0,
        2.0,
    ));
    let mid = x(1.5);
    p.line_segment(
        [egui::pos2(mid, y - 4.0), egui::pos2(mid, y + 14.0)],
        egui::Stroke::new(1.2, ink.key),
    );
    text(&p, egui::pos2(mid + 4.0, y - 8.0), "d", ink.key);
    text(&p, egui::pos2(x(0.5) - 9.0, y + 24.0), "iced", ink.wire);
    text(&p, egui::pos2(mid - 10.0, y + 26.0), "shed", ink.key);
}

/// The as-built fit (As-built wires): the LiDAR points of a wire, the
/// catenary fitted to them, and the model's wire; the sag difference at
/// mid-span.
pub fn wire_fit(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 90.0),
        "drawing: wire fitted to the points",
        "The points of the wire classes near a span, a catenary fitted to them (solid) and the \
         model's wire in still air (dashed); Δ is the difference of the sags; the conductor \
         temperature at the survey is the one at which the model hangs as the fitted wire.",
    );
    let a = egui::pos2(r.left() + 12.0, r.top() + 14.0);
    let b = egui::pos2(r.right() - 12.0, r.top() + 18.0);
    let fit = sag_line(a, b, 46.0);
    // Points scattered along the fitted wire.
    for (k, q) in fit.iter().enumerate().skip(1).step_by(2) {
        let j = ((k * 37) % 7) as f32 - 3.0;
        p.circle_filled(*q + egui::vec2(0.0, j * 0.7), 1.4, ink.faint);
    }
    p.add(egui::Shape::line(
        fit.clone(),
        egui::Stroke::new(1.4, ink.wire),
    ));
    let model = sag_line(a, b, 36.0);
    p.extend(egui::Shape::dashed_line(
        &model,
        egui::Stroke::new(1.0, ink.line),
        3.0,
        2.0,
    ));
    let mid = fit[12];
    let mm = model[12];
    p.line_segment([mm, mid], egui::Stroke::new(1.4, ink.key));
    text(&p, mid + egui::vec2(4.0, -4.0), "Δ", ink.key);
    text(&p, mm + egui::vec2(10.0, -10.0), "model", ink.line);
}

/// The shielding angle (Lightning shielding): two shielding wires, the
/// outer angle away from the other wire, the inner one towards it; a phase
/// inside the lines covered, one outside exposed.
pub fn shielding_angle(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 100.0),
        "drawing: shielding angle",
        "From each shielding wire, lines leaning from the vertical by the rule's angle: the \
         outer angle away from the other wire, the inner one towards it. A phase within them \
         is covered; one outside is exposed.",
    );
    let (a, b) = (
        egui::pos2(r.center().x - 22.0, r.top() + 14.0),
        egui::pos2(r.center().x + 22.0, r.top() + 14.0),
    );
    let k = egui::Stroke::new(1.2, ink.key);
    // Outer lines (30°) and inner (45°) meeting under the middle.
    let down = 70.0;
    let t_out = 30f32.to_radians().tan();
    p.line_segment([a, a + egui::vec2(-t_out * down, down)], k);
    p.line_segment([b, b + egui::vec2(t_out * down, down)], k);
    let mid = egui::pos2(r.center().x, a.y + 22.0);
    p.line_segment([a, mid], k);
    p.line_segment([b, mid], k);
    for w in [a, b] {
        dashed(&p, w, w + egui::vec2(0.0, 40.0), ink.faint);
        p.circle_filled(w, 3.0, ink.line);
    }
    text(&p, b + egui::vec2(6.0, 22.0), "α", ink.key);
    // A phase covered, one exposed.
    let covered = egui::pos2(b.x + 8.0, b.y + 36.0);
    let exposed = egui::pos2(b.x + 36.0, b.y + 30.0);
    p.circle_filled(covered, 3.0, egui::Color32::from_rgb(110, 200, 120));
    p.circle_filled(exposed, 3.0, egui::Color32::from_rgb(235, 70, 60));
    text(
        &p,
        egui::pos2(r.left() + 4.0, r.bottom() - 8.0),
        "outer α, inner between the wires",
        ink.faint,
    );
}

/// The rolling sphere (Lightning shielding): a sphere of the striking
/// distance resting on a shielding wire and on the ground (β times the
/// distance above it); the phase it reaches is exposed.
pub fn rolling_sphere(ui: &mut egui::Ui) {
    let (p, r, ink) = canvas_of(
        ui,
        egui::vec2(180.0, 100.0),
        "drawing: rolling sphere",
        "A sphere of the striking distance r rolls over the shielding wires and the ground (its \
         centre β·r above the ground). Where it can touch a phase before a shielding wire or the \
         ground, the phase is exposed; above r_max the sphere no longer reaches it.",
    );
    let ground = r.bottom() - 8.0;
    p.line_segment(
        [
            egui::pos2(r.left() + 4.0, ground),
            egui::pos2(r.right() - 4.0, ground),
        ],
        egui::Stroke::new(1.0, ink.line),
    );
    let s = egui::pos2(r.left() + 58.0, r.top() + 16.0);
    let rad = 44.0_f32;
    // The centre resting on the ground (β = 1) and touching the wire.
    let cy = ground - rad;
    let dx = (rad * rad - (cy - s.y) * (cy - s.y)).max(0.0).sqrt();
    let c = egui::pos2(s.x + dx, cy);
    p.circle_stroke(c, rad, egui::Stroke::new(1.0, ink.faint));
    p.circle_filled(c, 2.0, ink.faint);
    p.line_segment([c, s], egui::Stroke::new(1.0, ink.key));
    text(
        &p,
        egui::pos2((c.x + s.x) / 2.0 + 3.0, (c.y + s.y) / 2.0),
        "r",
        ink.key,
    );
    p.circle_filled(s, 3.0, ink.line);
    // A phase the sphere reaches (exposed), one under the wire (covered).
    let exposed = egui::pos2(c.x - rad * 0.55, c.y - rad * 0.55);
    let covered = egui::pos2(s.x - 6.0, s.y + 22.0);
    p.circle_filled(exposed, 3.0, egui::Color32::from_rgb(235, 70, 60));
    p.circle_filled(covered, 3.0, egui::Color32::from_rgb(110, 200, 120));
    text(&p, egui::pos2(c.x + 4.0, ground - 6.0), "β·r", ink.faint);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// Every drawing renders, in the dark and the light theme, at the
    /// values' ends (k = 0 and 0.5, no allowance, no limit, steps off).
    #[test]
    fn the_drawings_render_in_both_themes() {
        for dark in [true, false] {
            for (k, a, steps, limit) in [(0.0, 0.0, 0, None), (0.5, 20.0, 40, Some(5.0))] {
                let mut h = Harness::new_ui(move |ui| {
                    ui.ctx().set_visuals(if dark {
                        egui::Visuals::dark()
                    } else {
                        egui::Visuals::light()
                    });
                    falling_tree(ui, k, a);
                    grow_in(ui, 5.0, 1.0, 0.5);
                    wind_positions(ui, steps > 0, steps);
                    tree_base(ui, limit);
                    unbalanced_ice(ui, steps > 0);
                    vertical_zone(ui, a / 2.0, k);
                    radial_zone(ui);
                    safety_distance(ui, a / 4.0, k);
                    for g in ohl_clearance::safety_volume::Grouping::ALL {
                        volume_grouping(ui, g);
                    }
                    mesh_outside(ui, k);
                });
                h.run();
                for name in [
                    "drawing: falling tree",
                    "drawing: grow-in",
                    "drawing: wind positions",
                    "drawing: tree base",
                    "drawing: unbalanced ice",
                    "drawing: vertical zone",
                    "drawing: radial distance",
                    "drawing: safety distance",
                    "drawing: mesh outside",
                ] {
                    h.get_by_label(name);
                }
                assert_eq!(h.query_all_by_label("drawing: grouping").count(), 3);
            }
        }
    }

    /// The solves a choice needs: steps of 10 Pa to 650 Pa from both
    /// sides are 1 + 64 × 2 + 2 = 131 (the arc suggested; its levels are
    /// steps); the arc alone 3 and its levels (2026-11-16: 4 a side by
    /// default, 11); the case's pressure alone 2 (one side: 1).
    #[test]
    fn solves_per_windy_case() {
        let mut w = WindSteps {
            stepped: true,
            step: 10.0,
            ..WindSteps::default()
        };
        assert_eq!(solves_per_case(&w, 650.0, true), 131);
        assert!(solves_per_case(&w, 650.0, true) > MANY_SOLVES);
        w.arc = true;
        assert_eq!(solves_per_case(&w, 650.0, true), 131);
        w.stepped = false;
        w.arc = false;
        assert_eq!(solves_per_case(&w, 650.0, true), 2);
        w.arc = true;
        // A level every 200 Pa: 160, 330, 490 Pa a side.
        assert_eq!(solves_per_case(&w, 650.0, true), 9);
        w.band_levels = ohl_clearance::positions::BandLevels::NONE;
        assert_eq!(solves_per_case(&w, 650.0, true), 3);
        w.sides = WindSides::Left;
        assert_eq!(solves_per_case(&w, 650.0, true), 2);
        // An older file's 4 levels a side (2026-11-16).
        w.band_levels = ohl_clearance::positions::BandLevels::from_count(4);
        assert_eq!(solves_per_case(&w, 650.0, true), 6);
        w.band_levels = ohl_clearance::positions::BandLevels::every(100.0);
        assert_eq!(solves_per_case(&w, 650.0, true), 8);
        w.arc = false;
        assert_eq!(solves_per_case(&w, 650.0, true), 1);
        assert_eq!(solves_per_case(&w, 0.0, true), 1);
    }

    /// The band's margin in the shared wind choice (2026-10-21): shown
    /// with the swing arc only, with its explanation (conservative); a
    /// smaller value than the default is warned about, and the default
    /// is a click away.
    #[test]
    fn the_band_margin_with_the_swing_arc() {
        for (arc, margin) in [(false, 0.15), (true, 0.15), (true, 0.05)] {
            let mut h = Harness::new_ui(move |ui| {
                let mut w = WindSteps {
                    arc,
                    band_margin: margin,
                    ..WindSteps::default()
                };
                wind_choice(ui, "test", &mut w, true, 600.0, true, true);
            });
            h.run();
            assert_eq!(h.query_by_label("band margin").is_some(), arc);
            assert_eq!(
                h.query_all_by_label_contains("conservative")
                    .next()
                    .is_some(),
                arc && margin == 0.15
            );
            assert_eq!(
                h.query_all_by_label_contains("less safe, on your responsibility")
                    .next()
                    .is_some(),
                margin < 0.15
            );
            assert_eq!(h.query_by_label("0.15 m").is_some(), margin < 0.15);
            // The jumpers' own margin beside it (2026-10-21), default 0:
            // said not to hold the jumper between its blowouts.
            assert_eq!(h.query_by_label("jumper band margin").is_some(), arc);
            assert_eq!(
                h.query_all_by_label_contains("does not hold the jumper between its blowouts")
                    .next()
                    .is_some(),
                arc
            );
        }
    }

    /// The jumpers' band margin (2026-10-21, decision): a
    /// value entered is said to be the user's, and the default (0 m) is a
    /// click away; in a check without jumpers it is greyed.
    #[test]
    fn the_jumper_band_margin_is_the_users() {
        for (margin, jumpers) in [(0.35, true), (0.35, false)] {
            let mut h = Harness::new_ui(move |ui| {
                let mut w = WindSteps {
                    arc: true,
                    jumper_band_margin: margin,
                    ..WindSteps::default()
                };
                wind_choice(ui, "test", &mut w, false, 600.0, jumpers, true);
            });
            h.run();
            assert!(h.query_by_label("jumper band margin").is_some());
            assert_eq!(
                h.query_all_by_label_contains("your value, on your responsibility")
                    .next()
                    .is_some(),
                jumpers
            );
            assert!(h.query_by_label("0 m").is_some());
        }
    }
}
