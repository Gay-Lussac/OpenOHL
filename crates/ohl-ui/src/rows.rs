// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Long tables drawn row by row, only the rows in view (performance
//! review, 2026-10-26: long lists and tables were laid out whole every
//! frame). Display only. The cells keep the tables' look: headers in
//! sentence case with their unit, numbers right-aligned.
//!
//! The rows have one height; the table takes the room of all of them in
//! the scroll area it is in, and only those its view (the clip
//! rectangle) shows are drawn, striped as a grid's. The columns keep
//! their widths from frame to frame (in egui's memory), each the widest
//! of its cells drawn so far, so they do not jump as the rows in view
//! change. A row asked for ([`Table::rows`]' `scroll_to`) is brought into
//! view by its place, as drawing it did before.
//!
//! A table made [`Table::resizable`] has its columns' widths changed by
//! hand as the tables of OHL-Design have (decided 2026-12-11, "change the
//! width of the columns as you would be able to do in excel"): the border
//! at the right of a header dragged (at least [`MIN_COLUMN_WIDTH`]), a
//! double-click back to the column's own width; a column set by hand
//! clips its cells; the widths kept in egui's persisted memory per table.

use std::collections::BTreeMap;

use eframe::egui;
use egui::{Align, Layout, Rect, Ui, UiBuilder, Vec2, vec2};

/// The narrowest a column is dragged to, px.
pub const MIN_COLUMN_WIDTH: f32 = 24.0;

/// The widths set by hand in a [`Table::resizable`] table: column → px.
pub type HandWidths = BTreeMap<usize, f32>;

/// A table's columns: their widths, kept in egui's memory under its id.
pub struct Table {
    id: egui::Id,
    widths: Vec<f32>,
    grew: bool,
    /// The gaps between cells and rows (none: the style's).
    spacing: Option<Vec2>,
    /// [`Table::resizable`]: where the widths set by hand are kept, and
    /// they.
    hand: Option<(egui::Id, HandWidths)>,
}

/// The cells of one row (or of the header), each in its column's width.
pub struct Cells<'a> {
    /// The row's own `Ui` (cells left to right).
    pub ui: &'a mut Ui,
    widths: &'a mut [f32],
    grew: &'a mut bool,
    k: usize,
    /// The widths set by hand ([`Table::resizable`]).
    hand: Option<&'a HandWidths>,
    /// The header's cells: their rectangles (for the borders dragged).
    rects: Option<&'a mut Vec<Rect>>,
}

impl Cells<'_> {
    /// The next cell, drawn by `add`; its column widens to it when it
    /// is wider (from the next frame), unless its width was set by hand:
    /// then the cell is that wide, what does not fit clipped.
    pub fn cell<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let k = self.k.min(self.widths.len().saturating_sub(1));
        self.k += 1;
        let h = self.ui.spacing().interact_size.y;
        if let Some(&w) = self.hand.and_then(|hand| hand.get(&k)) {
            let (rect, _) = self
                .ui
                .allocate_exact_size(vec2(w, h), egui::Sense::hover());
            let mut cell = self.ui.new_child(
                UiBuilder::new()
                    .id_salt(("cell", k))
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            cell.set_clip_rect(rect.intersect(self.ui.clip_rect()));
            if let Some(rects) = self.rects.as_deref_mut() {
                rects.push(rect);
            }
            return add(&mut cell);
        }
        let w = self.widths.get(k).copied().unwrap_or(40.0);
        let r = self.ui.allocate_ui_with_layout(
            vec2(w, h),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(w);
                add(ui)
            },
        );
        if let Some(rects) = self.rects.as_deref_mut() {
            rects.push(r.response.rect);
        }
        let used = r.response.rect.width().ceil();
        if let Some(width) = self.widths.get_mut(k)
            && used > *width
        {
            *width = used;
            *self.grew = true;
        }
        r.inner
    }
}

impl Table {
    /// The table of `columns` columns with this id.
    pub fn new(ui: &Ui, id: &str, columns: usize) -> Self {
        let id = ui.id().with(("rows-table", id));
        let mut widths: Vec<f32> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        widths.resize(columns, 0.0);
        Self {
            id,
            widths,
            grew: false,
            spacing: None,
            hand: None,
        }
    }

    /// Its columns' widths changed by hand, kept under `key` in egui's
    /// persisted memory (the app's settings keep them): the border at the
    /// right of a header dragged, double-clicked back to the column's own.
    pub fn resizable(mut self, ui: &Ui, key: &str) -> Self {
        let id = hand_id(key);
        let hand = ui
            .data_mut(|d| d.get_persisted::<HandWidths>(id))
            .unwrap_or_default();
        self.hand = Some((id, hand));
        self
    }

    /// The width of column `k` as drawn: set by hand, or its own.
    fn width_of(&self, k: usize) -> f32 {
        self.hand
            .as_ref()
            .and_then(|(_, h)| h.get(&k).copied())
            .unwrap_or_else(|| self.widths.get(k).copied().unwrap_or(0.0))
    }

    /// The gaps between cells (`x`) and rows (`y`), as a grid's spacing.
    pub fn spacing(mut self, x: f32, y: f32) -> Self {
        self.spacing = Some(vec2(x, y));
        self
    }

    /// The gaps in use.
    fn gaps(&self, ui: &Ui) -> Vec2 {
        self.spacing.unwrap_or(ui.spacing().item_spacing)
    }

    /// The header: each column's title ([`crate::style::header`]: sentence
    /// case, bold) with its tip.
    pub fn header(&mut self, ui: &mut Ui, columns: &[(&str, &str)]) {
        self.header_cells(ui, |cells| {
            for (title, tip) in columns {
                cells.cell(|ui| crate::style::header(ui, title, tip));
            }
        });
    }

    /// The header drawn by `draw`, a cell per column; in a
    /// [`Table::resizable`] table the border at the right of each header
    /// dragged.
    pub fn header_cells(&mut self, ui: &mut Ui, draw: impl FnOnce(&mut Cells<'_>)) {
        let gaps = self.gaps(ui);
        let mut rects = Vec::new();
        let resizable = self.hand.is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gaps.x;
            let mut cells = Cells {
                ui,
                widths: &mut self.widths,
                grew: &mut self.grew,
                k: 0,
                hand: self.hand.as_ref().map(|(_, h)| h),
                rects: resizable.then_some(&mut rects),
            };
            draw(&mut cells);
        });
        // The borders after the headers: over the next header's edge.
        for (k, rect) in rects.into_iter().enumerate() {
            self.border(ui, k, rect, gaps.x);
        }
        ui.add_space((gaps.y - ui.spacing().item_spacing.y).max(0.0));
    }

    /// The border at the right of column `k`'s header (`rect`; `gap`
    /// between cells): a resize cursor on it; dragged, the column as wide
    /// as dragged (at least [`MIN_COLUMN_WIDTH`]); double-clicked, its own
    /// width again.
    fn border(&mut self, ui: &Ui, k: usize, rect: Rect, gap: f32) {
        let x = rect.right() + gap / 2.0;
        let hit = Rect::from_min_max(
            egui::pos2(x - 3.0, rect.top()),
            egui::pos2(x + 4.0, rect.bottom()),
        );
        let r = ui.interact(
            hit,
            self.id.with(("column-border", k)),
            egui::Sense::click_and_drag(),
        );
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
        }
        let now = self.width_of(k);
        let Some((id, hand)) = self.hand.as_mut() else {
            return;
        };
        let changed = if r.double_clicked() {
            hand.remove(&k).is_some()
        } else if r.dragged() && r.drag_delta().x != 0.0 {
            hand.insert(k, (now + r.drag_delta().x).max(MIN_COLUMN_WIDTH));
            true
        } else {
            false
        };
        if changed {
            let (id, kept) = (*id, hand.clone());
            ui.data_mut(|d| d.insert_persisted(id, kept));
            ui.ctx().request_repaint();
        }
    }

    /// The width of a row, all columns.
    fn width(&self, ui: &Ui) -> f32 {
        let gap = self.gaps(ui).x;
        (0..self.widths.len())
            .map(|k| self.width_of(k) + gap)
            .sum::<f32>()
    }

    /// `n` rows, `draw` drawing row `i`'s cells; striped. With
    /// `scroll_to`, that row is brought into view (centred), as the
    /// table's row of a pick made elsewhere is.
    pub fn rows(
        &mut self,
        ui: &mut Ui,
        n: usize,
        scroll_to: Option<usize>,
        mut draw: impl FnMut(&mut Cells<'_>, usize),
    ) {
        let gaps = self.gaps(ui);
        let height = ui.spacing().interact_size.y;
        let step = height + gaps.y;
        let width = self.width(ui).max(1.0);
        let top = ui.cursor().min;
        let total = vec2(width, (n as f32 * step - gaps.y).max(0.0));
        let (all, _) = ui.allocate_exact_size(total, egui::Sense::hover());
        let row_rect = |i: usize| {
            Rect::from_min_size(
                egui::pos2(top.x, top.y + i as f32 * step),
                vec2(width, height),
            )
        };
        if let Some(i) = scroll_to.filter(|i| *i < n) {
            ui.scroll_to_rect(row_rect(i), Some(Align::Center));
        }
        let clip = ui.clip_rect().intersect(all);
        if clip.height() <= 0.0 && n > 0 {
            return self.keep(ui);
        }
        let (first, last) = in_view(clip.min.y - top.y, clip.max.y - top.y, step, n);
        for i in first..last {
            let rect = row_rect(i);
            if i % 2 == 1 {
                ui.painter().rect_filled(
                    rect.expand2(vec2(0.0, gaps.y / 2.0)),
                    0.0,
                    ui.visuals().faint_bg_color,
                );
            }
            let mut row = ui.new_child(
                UiBuilder::new()
                    .id_salt(("row", i))
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            row.spacing_mut().item_spacing.x = gaps.x;
            row.set_clip_rect(rect.intersect(ui.clip_rect()));
            let mut cells = Cells {
                ui: &mut row,
                widths: &mut self.widths,
                grew: &mut self.grew,
                k: 0,
                hand: self.hand.as_ref().map(|(_, h)| h),
                rects: None,
            };
            draw(&mut cells, i);
        }
        self.keep(ui);
    }

    /// Keeps the widths for the next frame (another frame when a column
    /// grew).
    fn keep(&mut self, ui: &Ui) {
        ui.data_mut(|d| d.insert_temp(self.id, self.widths.clone()));
        if self.grew {
            ui.ctx().request_repaint();
            self.grew = false;
        }
    }
}

/// Where a [`Table::resizable`] table's widths set by hand are kept.
fn hand_id(key: &str) -> egui::Id {
    egui::Id::new(("rows-table-hand-widths", key))
}

/// The widths set by hand in the [`Table::resizable`] table kept under
/// `key` (none: each column's own).
pub fn hand_widths(ctx: &egui::Context, key: &str) -> HandWidths {
    ctx.data_mut(|d| d.get_persisted::<HandWidths>(hand_id(key)))
        .unwrap_or_default()
}

/// The rows (first, one past the last) of `n` rows `step` apart that a
/// view from `from` to `to` (down from the first row's top) shows.
fn in_view(from: f32, to: f32, step: f32, n: usize) -> (usize, usize) {
    let first = ((from / step).floor().max(0.0) as usize).min(n);
    let last = ((to / step).ceil().max(0.0) as usize + 1).min(n);
    (first, last.max(first))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_rows_in_view() {
        assert_eq!(in_view(0.0, 100.0, 25.0, 1000), (0, 5));
        assert_eq!(in_view(250.0, 350.0, 25.0, 1000), (10, 15));
        assert_eq!(in_view(250.0, 350.0, 25.0, 12), (10, 12));
        assert_eq!(in_view(-50.0, 10.0, 25.0, 3), (0, 2));
        assert_eq!(in_view(0.0, 100.0, 25.0, 0), (0, 0));
    }
}
