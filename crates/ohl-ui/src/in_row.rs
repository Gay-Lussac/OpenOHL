// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Controls kept together in a row that wraps (2026-12-26).
//!
//! egui moves a button that does not fit at the end of a wrapped row to the
//! next one. What is put in a child of its own (`push_id`, `scope`,
//! `add_enabled_ui`, a frame) is not moved: the child gets what is left of
//! the row, and a button in it breaks its text there, inside a word when
//! only a few pixels are left ("+ / Spli / ce"). [`whole`] and
//! [`whole_enabled`] are the children to use in a wrapped row: they go to
//! the next row as one, and nothing in them breaks. For a few controls: a
//! group wider than the panel runs on past its edge.

use eframe::egui;

/// `add`'s controls side by side as one piece of the row `ui`: on the next
/// row when the rest of this one is too narrow for them. `salt`: their id
/// within `ui`.
pub fn whole<R>(
    ui: &mut egui::Ui,
    salt: impl egui::AsIdSalt,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let id = ui.id().with(("whole-in-row", &salt));
    // Its width as last drawn; the first time it is drawn once unseen.
    let known = ui.data(|d| d.get_temp::<f32>(id));
    let begun = ui.cursor().left() > ui.max_rect().left() + 0.5;
    if ui.layout().main_wrap()
        && begun
        && known.is_some_and(|w| w > ui.available_size_before_wrap().x + 0.5)
    {
        ui.end_row();
    }
    let out = ui.push_id(&salt, |ui| ui.horizontal(add).inner);
    let width = out.response.rect.width();
    if known.is_none_or(|w| (w - width).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, width));
        ui.ctx().request_discard("the width of a group in a row");
    }
    out
}

/// [`whole`], its controls greyed unless `enabled`.
pub fn whole_enabled<R>(
    ui: &mut egui::Ui,
    salt: impl egui::AsIdSalt,
    enabled: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    whole(ui, salt, |ui| {
        if !enabled {
            ui.disable();
        }
        add(ui)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};

    /// A button after a wide one, in a panel with only a few pixels left
    /// of the row: in a plain child its text breaks over several lines, as
    /// a whole it is one line high, on the next row, at the row's start;
    /// with room it stays in the row.
    #[test]
    fn a_group_goes_to_the_next_row_whole() {
        let draw = |room: f32, whole_one: bool| {
            let mut h = Harness::builder()
                .with_size(egui::vec2(500.0, 300.0))
                .build_ui(move |ui| {
                    ui.set_max_width(200.0 + room);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_sized([190.0, 18.0], egui::Button::new("wide"));
                        if whole_one {
                            whole(ui, "splice", |ui| ui.button("+ Splice"));
                        } else {
                            ui.push_id("splice", |ui| ui.button("+ Splice"));
                        }
                    });
                });
            h.run();
            (
                h.get_by_label("wide").rect(),
                h.get_by_label("+ Splice").rect(),
            )
        };
        let (wide, broken) = draw(20.0, false);
        assert!(broken.height() > 1.8 * wide.height(), "{broken:?}");
        let (wide, kept) = draw(20.0, true);
        assert!(kept.height() < 1.8 * wide.height(), "{kept:?}");
        assert!(kept.top() >= wide.bottom(), "{kept:?} under {wide:?}");
        assert!((kept.left() - wide.left()).abs() < 1.0, "{kept:?}");
        let (wide, beside) = draw(200.0, true);
        assert!(beside.left() >= wide.right() && beside.top() < wide.bottom());
    }

    /// Greyed when asked, its answer handed on.
    #[test]
    fn a_greyed_group_takes_no_click() {
        let mut h = Harness::new_ui_state(
            |ui, clicks: &mut (u32, u32)| {
                ui.horizontal_wrapped(|ui| {
                    if whole_enabled(ui, "off", false, |ui| ui.button("Off").clicked()).inner {
                        clicks.0 += 1;
                    }
                    if whole_enabled(ui, "on", true, |ui| ui.button("On").clicked()).inner {
                        clicks.1 += 1;
                    }
                });
            },
            (0, 0),
        );
        h.get_by_label("Off").click();
        h.get_by_label("On").click();
        h.run();
        assert_eq!(*h.state(), (0, 1));
    }
}
