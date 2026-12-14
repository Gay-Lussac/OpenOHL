// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A colour button whose choice applies only when confirmed: the picker
//! edits a draft, **OK** (or Enter) applies it, **Cancel**, Escape or a
//! click outside drops it. For colours whose change is costly to draw
//! (a terrain surface, a point cloud): egui's own colour button reports
//! every step of a drag, and each one would redraw the whole layer.

use eframe::egui;
use egui::ecolor::Hsva;
use egui::widgets::color_picker::{Alpha, color_picker_hsva_2d};

/// The width of the picker's sliders (as egui's own colour button).
const SLIDER_WIDTH: f32 = 275.0;

/// A button showing `srgb`; a click opens a picker with **OK** and
/// **Cancel**. Returns the colour chosen once, on **OK** or Enter, when
/// it differs from `srgb`; `None` while the picker is open and when it is
/// cancelled (Escape, **Cancel** or a click outside).
pub fn confirmed_color_button(ui: &mut egui::Ui, srgb: [u8; 3]) -> Option<[u8; 3]> {
    let popup_id = ui.auto_id_with("confirmed_color");
    let draft_id = popup_id.with("draft");
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let current = egui::Color32::from_rgb(srgb[0], srgb[1], srgb[2]);
    let draft = open
        .then(|| ui.data(|d| d.get_temp::<Hsva>(draft_id)))
        .flatten()
        .unwrap_or_else(|| Hsva::from(current));

    let (rect, button) = ui.allocate_exact_size(ui.spacing().interact_size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact_selectable(&button, open);
        let rect = rect.expand(visuals.expansion);
        let radius = visuals.corner_radius.at_most(2);
        // The colour that applies now; the draft beside it while picking.
        let painter = ui.painter();
        if open {
            let (left, right) = rect.split_left_right_at_fraction(0.5);
            painter.rect_filled(left, radius, current);
            painter.rect_filled(right, radius, egui::Color32::from(draft));
        } else {
            painter.rect_filled(rect, radius, current);
        }
        painter.rect_stroke(rect, radius, visuals.fg_stroke, egui::StrokeKind::Inside);
    }
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::ColorButton, ui.is_enabled(), "Colour")
    });
    let button = button.on_hover_text("Click to choose the colour (applied on OK)");

    let mut chosen = None;
    let mut draft = draft;
    let shown = egui::Popup::menu(&button)
        .id(popup_id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = SLIDER_WIDTH;
            color_picker_hsva_2d(ui, &mut draft, Alpha::Opaque);
            ui.separator();
            ui.horizontal(|ui| {
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("OK").clicked() || enter {
                    let [r, g, b, _] = draft.to_srgba_unmultiplied();
                    chosen = Some([r, g, b]);
                    ui.close();
                }
                if ui.button("Cancel").clicked() {
                    ui.close();
                }
            });
        });
    if shown.is_some() && chosen.is_none() && egui::Popup::is_id_open(ui.ctx(), popup_id) {
        ui.data_mut(|d| d.insert_temp(draft_id, draft));
    } else {
        ui.data_mut(|d| d.remove::<Hsva>(draft_id));
    }
    chosen.filter(|c| *c != srgb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// The colour kept and every colour the button returned.
    struct State {
        color: [u8; 3],
        returned: Vec<[u8; 3]>,
    }

    fn harness() -> Harness<'static, State> {
        Harness::new_ui_state(
            |ui, s: &mut State| {
                if let Some(c) = confirmed_color_button(ui, s.color) {
                    s.color = c;
                    s.returned.push(c);
                }
            },
            State {
                color: [10, 20, 30],
                returned: Vec::new(),
            },
        )
    }

    /// Changes the colour in the picker: a click in the middle of its
    /// first slider, past the R G B fields (the hue: half way round).
    fn change_in_picker(h: &mut Harness<'_, State>) {
        let before = h
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .and_then(|n| n.value());
        h.get_all_by_role(egui::accesskit::Role::Unknown)
            .next()
            .expect("a slider")
            .click();
        h.run();
        let after = h
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .and_then(|n| n.value());
        assert_ne!(before, after, "the colour changed in the picker");
    }

    #[test]
    fn a_colour_changed_applies_only_on_ok() {
        let mut h = harness();
        h.get_by_label("Colour").click();
        h.run();
        change_in_picker(&mut h);
        // Still picking: nothing applied.
        assert!(h.state().returned.is_empty(), "applied before OK");
        assert_eq!(h.state().color, [10, 20, 30]);
        h.get_by_label("OK").click();
        h.run();
        assert_eq!(h.state().returned.len(), 1, "one change, on OK");
        assert_ne!(h.state().color, [10, 20, 30]);
        assert!(!egui::Popup::is_any_open(&h.ctx), "the picker closes on OK");
    }

    #[test]
    fn cancel_or_ok_without_a_change_applies_nothing() {
        let mut h = harness();
        h.get_by_label("Colour").click();
        h.run();
        change_in_picker(&mut h);
        h.get_by_label("Cancel").click();
        h.run();
        assert!(h.state().returned.is_empty());
        assert!(!egui::Popup::is_any_open(&h.ctx));
        // Opened again: the draft dropped, OK keeps the colour as it was.
        h.get_by_label("Colour").click();
        h.run();
        h.get_by_label("OK").click();
        h.run();
        assert!(
            h.state().returned.is_empty(),
            "nothing changed, nothing applied"
        );
        assert_eq!(h.state().color, [10, 20, 30]);
    }
}
