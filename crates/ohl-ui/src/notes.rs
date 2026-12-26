// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Lists of a height the user drags, and the notes of a result in one
//! (2026-12-26).
//!
//! **A red note never lies hidden below the edge of its box**: [`toned`]
//! puts the red ones first, then those in the warning colour, then the
//! rest, each group in the order the notes came in; when the red ones do not
//! all fit, [`notes`] says in red above the box how many there are. Which
//! notes are red is the caller's to say: no words are decided here.

use eframe::egui;

/// The height a list of a check window starts with, px (before: 220–360);
/// [`list`] lets the user change it.
pub const LIST_HEIGHT: f32 = 320.0;

/// The smallest height a [`list`] is dragged to, px.
const LIST_MIN: f32 = 60.0;

/// The accessible name of the handle under a [`list`] (for screen readers
/// and tests).
pub const LIST_HANDLE: &str = "Drag to make the list taller or shorter";

/// The memory key of a list's height.
fn list_key(id: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::new(("check-list-height", id))
}

/// The height list `id` is shown at: as the user dragged it this session,
/// else `default`.
pub fn list_height(
    ctx: &egui::Context,
    id: impl std::hash::Hash + std::fmt::Debug,
    default: f32,
) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(list_key(id)))
        .unwrap_or(default)
}

/// A list of a window (decided 2026-10-27): `scroll` (its scroll
/// area, as the window builds it) at most `default` px high, or as high
/// as the user dragged the handle under it — remembered per list (`id`)
/// for the session, docked or floating. A list shorter than its height
/// takes only its own.
pub fn list<R>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    default: f32,
    scroll: egui::ScrollArea,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let height = list_height(ui.ctx(), id, default);
    let out = scroll.max_height(height).show(ui, add);
    list_handle(ui, id, height, out.inner_rect.width());
    out.inner
}

/// How a note of [`notes`] is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tone {
    /// Something not checked, not on the safe side, over a limit: red.
    Red,
    /// To be known before the result is used: the warning colour.
    Warning,
    /// A plain line.
    Plain,
    /// A greyed line.
    Weak,
}

/// `notes` with their `tone`, for the box of [`notes`]: the red ones first,
/// then those in the warning colour, then the rest, each group in the order
/// the notes came in.
pub fn toned<S: AsRef<str>>(
    notes: impl IntoIterator<Item = S>,
    tone: impl Fn(&str) -> Tone,
) -> Vec<(Tone, String)> {
    let mut out: Vec<(Tone, String)> = notes
        .into_iter()
        .map(|n| (tone(n.as_ref()), n.as_ref().to_owned()))
        .collect();
    out.sort_by_key(|(tone, _)| *tone);
    out
}

/// `notes` in a [`list`], small, in the order given ([`toned`]: the red ones
/// first). When a red one lies below the edge of the box, a red line above
/// it says how many there are.
pub fn notes(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    default: f32,
    notes: &[(Tone, String)],
) {
    let red = ui.visuals().error_fg_color;
    let hidden = egui::Id::new(("check-notes-red-hidden", id));
    let below = ui.data(|d| d.get_temp::<bool>(hidden)).unwrap_or(false);
    let reds = notes.iter().filter(|(t, _)| *t == Tone::Red).count();
    if below && reds > 0 {
        ui.colored_label(red, egui::RichText::new(red_words(reds)).small());
    }
    let height = list_height(ui.ctx(), id, default);
    let out = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, true])
        .max_height(height)
        .show(ui, |ui| {
            let top = ui.cursor().top();
            // How far down the last red note ends, wherever it is scrolled.
            let mut end = 0.0_f32;
            for (tone, n) in notes {
                let text = egui::RichText::new(n).small();
                let r = match tone {
                    Tone::Red => ui.colored_label(red, text),
                    Tone::Warning => ui.colored_label(ui.visuals().warn_fg_color, text),
                    Tone::Plain => ui.label(text),
                    Tone::Weak => ui.label(text.weak()),
                };
                if *tone == Tone::Red {
                    end = r.rect.bottom() - top;
                }
            }
            end
        });
    list_handle(ui, id, height, out.inner_rect.width());
    let now = out.inner > out.inner_rect.height() + 1.0;
    if now != below {
        ui.data_mut(|d| d.insert_temp(hidden, now));
        ui.ctx()
            .request_discard("red notes below the edge of their box");
    }
}

/// The line above a [`notes`] box whose red notes do not all fit.
fn red_words(n: usize) -> String {
    format!("{n} note{} in red, scroll", if n == 1 { "" } else { "s" })
}

/// A [`list`] of `rows` rows `row` px high, only those in view laid out
/// (hundreds stay quick): `add` gets the range in view.
pub fn list_rows(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    default: f32,
    scroll: egui::ScrollArea,
    row: f32,
    rows: usize,
    add: impl FnOnce(&mut egui::Ui, std::ops::Range<usize>),
) {
    let height = list_height(ui.ctx(), id, default);
    let out = scroll
        .max_height(height)
        .min_scrolled_height(height)
        .show_rows(ui, row, rows, add);
    list_handle(ui, id, height, out.inner_rect.width());
}

/// The grip under a [`list`] dragging its height.
fn list_handle(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    height: f32,
    inner_width: f32,
) {
    // The handle: a short grip across, the cursor saying it resizes; as
    // wide as the list (not the space left: a window sized to its content
    // would widen itself every frame and move its buttons).
    let width = inner_width.max(40.0);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, 8.0), egui::Sense::drag());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, LIST_HANDLE));
    let r = r
        .on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text(LIST_HANDLE);
    let colour = if r.hovered() || r.dragged() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    for dy in [-1.5, 1.5] {
        let y = rect.center().y + dy;
        ui.painter().line_segment(
            [
                egui::pos2(rect.center().x - 16.0, y),
                egui::pos2(rect.center().x + 16.0, y),
            ],
            egui::Stroke::new(1.0, colour),
        );
    }
    if r.dragged() {
        let dy = r.drag_delta().y;
        if dy != 0.0 {
            let new = (height + dy).max(LIST_MIN);
            ui.data_mut(|d| d.insert_temp(list_key(id), new));
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};

    /// Red first, then the warnings, then the rest, each as it came.
    #[test]
    fn the_red_notes_come_first_each_group_in_its_order() {
        let tone = |n: &str| match n.as_bytes()[0] {
            b'r' => Tone::Red,
            b'w' => Tone::Warning,
            _ => Tone::Plain,
        };
        let list = toned(["b", "w2", "r2", "a", "r1", "w1"], tone);
        let words: Vec<&str> = list.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(words, ["r2", "r1", "w2", "w1", "b", "a"]);
    }

    /// The line above a box of notes counts the red ones when one of them
    /// lies below its edge, also once scrolled, and goes when all fit.
    #[test]
    fn red_notes_below_the_edge_are_counted() {
        let shown = |reds: usize| {
            let list: Vec<(Tone, String)> = (0..reds)
                .map(|k| (Tone::Red, format!("red {k}")))
                .chain((0..30).map(|k| (Tone::Plain, format!("plain {k}"))))
                .collect();
            let mut h = Harness::new_ui(move |ui| notes(ui, "red-notes", 80.0, &list));
            h.run();
            let before = h.query_by_label_contains("in red, scroll").is_some();
            h.get_by_label("plain 29").scroll_to_me();
            h.run();
            let after = h.query_by_label_contains("in red, scroll").is_some();
            assert_eq!(before, after, "{reds}");
            before
        };
        assert!(!shown(0) && !shown(2));
        assert!(shown(12));
        assert_eq!(red_words(12), "12 notes in red, scroll");
        assert_eq!(red_words(1), "1 note in red, scroll");
    }
}
