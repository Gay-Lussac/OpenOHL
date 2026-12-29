// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The texts a window paints with the colours they have there, for the tests
//! of the applications (2026-12-27): a note NOT ON THE SAFE SIDE in another
//! colour than red is found whatever draws it. [`Watch`] reads every frame
//! that a test draws. Which texts are notes is the caller's to say: no words
//! are decided here.

use eframe::egui::{self, Color32, Order, Shape};

/// The texts of `shape`, each piece of one colour by itself.
fn of(shape: &Shape, to: &mut Vec<(String, Color32)>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| of(s, to)),
        Shape::Text(t) => {
            let job = &t.galley.job;
            for s in &job.sections {
                let own = match t.override_text_color.unwrap_or(s.format.color) {
                    Color32::PLACEHOLDER => t.fallback_color,
                    c => c,
                };
                let text = &job.text[s.byte_range.start.0..s.byte_range.end.0];
                to.push((text.to_owned(), own));
            }
        }
        _ => {}
    }
}

/// The texts among `shapes` with the colours they are painted in.
pub fn texts<'a>(shapes: impl IntoIterator<Item = &'a Shape>) -> Vec<(String, Color32)> {
    let mut out = Vec::new();
    shapes.into_iter().for_each(|s| of(s, &mut out));
    out
}

/// Whether `c` is `red`, also where the whole window is faded (disabled, or
/// just opening).
fn is(c: Color32, red: Color32) -> bool {
    let near = |a: u8, b: u8| a.abs_diff(b) <= 8;
    let ([r, g, b, a], [x, y, z, _]) = (c.to_srgba_unmultiplied(), red.to_srgba_unmultiplied());
    // (Too faint to have a colour.)
    a < 32 || (near(r, x) && near(g, y) && near(b, z))
}

/// The texts of `all` that `is_note` takes for a note and that are painted in
/// another colour than `red`, each with its colour.
pub fn not_red(
    all: Vec<(String, Color32)>,
    red: Color32,
    is_note: impl Fn(&str) -> bool,
) -> Vec<String> {
    all.into_iter()
        .filter(|(t, c)| !is(*c, red) && is_note(t))
        .map(|(t, c)| format!("{c:?}: {t}"))
        .collect()
}

/// Reads every frame of the context it is added to and fails the test
/// (panics) at the first note not in the theme's red. What a hover shows is
/// left out: it explains in plain text.
pub struct Watch {
    /// Which texts are notes.
    pub is_note: fn(&str) -> bool,
}

impl egui::Plugin for Watch {
    fn debug_name(&self) -> &'static str {
        "ohl_ui::painted::Watch"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        // (The background is no area, and in no list of them.)
        let ground = egui::LayerId::background();
        let mut layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
        layers.retain(|l| l.order != Order::Tooltip && *l != ground);
        layers.push(ground);
        let all = ctx.graphics(|g| {
            let lists = layers.iter().filter_map(|l| g.get(*l));
            texts(lists.flat_map(|l| l.all_entries().map(|s| &s.shape)))
        });
        // The short lines of [`crate::notes::short_notes`] do not hold the
        // words of the notes: the box says which it painted.
        let kept: crate::notes::RedLines =
            (ctx.data(|d| d.get_temp(crate::notes::red_lines()))).unwrap_or_default();
        let now = kept.pass == ctx.cumulative_pass_nr();
        let is_note = |t: &str| (self.is_note)(t) || (now && kept.lines.contains(t));
        let other = not_red(all, ui.visuals().error_fg_color, is_note);
        assert!(
            other.is_empty(),
            "in another colour than red:\n{}",
            other.join("\n")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    /// One frame with `text` as `show` draws it.
    fn frame(show: impl FnMut(&mut egui::Ui) + 'static) {
        let mut h = Harness::builder().build_ui(show);
        h.ctx.add_plugin(Watch {
            is_note: |t| t.contains("NOTE"),
        });
        h.run();
    }

    #[test]
    fn a_red_note_and_what_is_none_pass() {
        frame(|ui| {
            ui.label("nothing said");
            ui.colored_label(ui.visuals().error_fg_color, "a NOTE");
            ui.disable();
            ui.colored_label(ui.visuals().error_fg_color, "a faded NOTE");
        });
    }

    #[test]
    #[should_panic(expected = "a NOTE")]
    fn a_note_in_the_warning_colour_is_found() {
        frame(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, "a NOTE");
        });
    }

    #[test]
    #[should_panic(expected = "a NOTE")]
    fn a_plain_note_in_a_window_is_found() {
        frame(|ui| {
            egui::Window::new("W").show(ui.ctx(), |ui| ui.label("a NOTE"));
        });
    }
}
