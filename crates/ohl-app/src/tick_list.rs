// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A searchable tick list, shared: a search field that filters the rows
//! as you type (by label or key, a substring, upper and lower case
//! alike), **All**, **None** and **Invert** acting on the rows shown only,
//! a count "n of m ticked", and the rows in a scroll box the user drags
//! taller (only the rows in view are laid out, so hundreds stay quick).
//! As the check pages' guidelines ask (2026-10-31): unticked rows greyed,
//! a press on a row dragged across others gives them all its new state,
//! shift-click ticks a range.
//!
//! What is ticked is `None` (every row, also rows added later) or the
//! keys ticked.
//!
//! A list of the line's objects ([`object_ticks`]) has those of the
//! routes worked on first and the rest folded under *Other routes (n, k
//! ticked)* ([`crate::object_list`]; decided 2026-12-17). The buttons, the
//! count and an untouched list are about every row, also those folded
//! away: what is ticked is what is run.

use std::collections::HashSet;

use eframe::egui;

use crate::object_list::{self, Line, Rows};

/// A row of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// What is kept when it is ticked.
    pub key: String,
    /// What the row shows.
    pub label: String,
}

impl Item {
    /// A row.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
        }
    }
}

/// Whether `key` is ticked.
pub fn ticked(chosen: &Option<Vec<String>>, key: &str) -> bool {
    chosen.as_ref().is_none_or(|c| c.iter().any(|x| x == key))
}

/// What a list nothing was ticked in yet (`None`) covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Untouched {
    /// Every row, also rows added later.
    #[default]
    Every,
    /// The rows of the routes worked on (a check's scope; decided
    /// 2026-12-17).
    Worked,
}

/// How a list of objects behaves.
#[derive(Debug, Clone, Copy, Default)]
pub struct How<'a> {
    /// What the window does with a row of the other routes, on hover.
    pub note: &'a str,
    /// Without All, None, Invert and the count (a list where none ticked
    /// means every one).
    pub bare: bool,
    /// What the list covers while nothing was ticked in it.
    pub untouched: Untouched,
}

/// Gives the rows `give` (indices) the state said; the others keep
/// theirs: a list nothing was chosen in yet has those ticked it covers.
fn set(
    rows: &Rows,
    chosen: &mut Option<Vec<String>>,
    untouched: Untouched,
    give: &[(usize, bool)],
) {
    let covered = match untouched {
        Untouched::Every => rows.len(),
        Untouched::Worked => rows.worked(),
    };
    let list =
        chosen.get_or_insert_with(|| rows.iter().take(covered).map(|r| r.key.clone()).collect());
    let off: HashSet<&str> = give
        .iter()
        .filter(|g| !g.1)
        .map(|g| rows.row(g.0).key.as_str())
        .collect();
    if !off.is_empty() {
        list.retain(|x| !off.contains(x.as_str()));
    }
    let add: Vec<String> = {
        let has: HashSet<&str> = list.iter().map(String::as_str).collect();
        give.iter()
            .filter(|g| g.1)
            .map(|g| &rows.row(g.0).key)
            .filter(|k| !has.contains(k.as_str()))
            .cloned()
            .collect()
    };
    list.extend(add);
}

/// What the buttons do to the rows `found` they are about: tick them all,
/// none, or invert them; the rows not found keep their ticks. All with
/// every such row found is `None` where that is every row (also rows added
/// later).
pub fn apply(
    rows: &Rows,
    found: &[usize],
    chosen: &mut Option<Vec<String>>,
    untouched: Untouched,
    action: Action,
) {
    if action == Action::All && found.len() == rows.len() && untouched == Untouched::Every {
        *chosen = None;
        return;
    }
    let on: Option<HashSet<&str>> = chosen
        .as_ref()
        .map(|c| c.iter().map(String::as_str).collect());
    let is_on = |k: usize| match &on {
        Some(s) => s.contains(rows.row(k).key.as_str()),
        None => untouched == Untouched::Every || k < rows.worked(),
    };
    let give: Vec<(usize, bool)> = found
        .iter()
        .map(|&k| {
            let v = match action {
                Action::All => true,
                Action::None => false,
                Action::Invert => !is_on(k),
            };
            (k, v)
        })
        .collect();
    drop(on);
    set(rows, chosen, untouched, &give);
}

/// A button of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Tick the rows shown.
    All,
    /// Untick them.
    None,
    /// Tick those unticked and untick the others.
    Invert,
}

/// A press on a row dragged across others, shift-click and the keyboard,
/// as every tick list takes them (2026-12-17: shared with the routes of
/// Versions › Working on…). Made once per frame, before the rows.
pub struct Sweep {
    id: egui::Id,
    pressed: bool,
    shift: bool,
}

impl Sweep {
    /// Of the list `id`.
    pub fn new(ui: &egui::Ui, id: egui::Id) -> Self {
        // A drag ends with the button.
        if !ui.input(|i| i.pointer.primary_down()) {
            ui.data_mut(|d| d.remove::<bool>(id.with("drag")));
        }
        Self {
            id,
            pressed: ui.input(|i| i.pointer.primary_pressed()),
            shift: ui.input(|i| i.modifiers.shift),
        }
    }

    /// Row `n` drawn at `rect` (its response `resp`, ticked: `on`): the
    /// rows to give a state, and which; `None`: nothing happens here.
    pub fn row(
        &self,
        ui: &egui::Ui,
        n: usize,
        rect: egui::Rect,
        resp: &egui::Response,
        on: bool,
    ) -> Option<(std::ops::RangeInclusive<usize>, bool)> {
        let drag_key = self.id.with("drag");
        let anchor_key = self.id.with("anchor");
        let pressed_key = self.id.with("pressed");
        // Over it by the pointer's place: a drag started on another row
        // keeps egui's hover on that one.
        let over = ui
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| rect.contains(p) && ui.is_rect_visible(rect))
            && ui.clip_rect().intersects(rect);
        let drag = ui.data(|d| d.get_temp::<bool>(drag_key));
        let mut out = None;
        if over && self.pressed {
            let v = !on;
            let anchor = ui.data(|d| d.get_temp::<usize>(anchor_key));
            out = Some(match anchor {
                Some(a) if self.shift => (a.min(n)..=a.max(n), v),
                _ => (n..=n, v),
            });
            ui.data_mut(|d| {
                d.insert_temp(drag_key, v);
                d.insert_temp(anchor_key, n);
                d.insert_temp(pressed_key, n);
            });
        } else if over
            && let Some(v) = drag
            && v != on
        {
            out = Some((n..=n, v));
        }
        // A click without a press on it (the keyboard, a screen reader)
        // flips it; a press flipped it already.
        if resp.clicked() {
            let by_press = ui.data_mut(|d| d.remove_temp::<usize>(pressed_key));
            if by_press != Some(n) {
                out = Some((n..=n, !on));
                ui.data_mut(|d| d.insert_temp(anchor_key, n));
            }
        }
        out
    }
}

/// The box of a row, its left edge at `left`, ticked or not.
pub fn paint_box(painter: &egui::Painter, left: egui::Pos2, on: bool, colour: egui::Color32) {
    let b = egui::Rect::from_center_size(left + egui::vec2(6.0, 0.0), egui::vec2(12.0, 12.0));
    painter.rect_stroke(
        b,
        2.0,
        egui::Stroke::new(1.0, colour),
        egui::StrokeKind::Inside,
    );
    if on {
        painter.line(
            vec![
                egui::pos2(b.left() + 2.5, b.center().y),
                egui::pos2(b.center().x - 1.0, b.bottom() - 3.0),
                egui::pos2(b.right() - 2.5, b.top() + 3.0),
            ],
            egui::Stroke::new(1.6, colour),
        );
    }
}

/// The list: search field, buttons, count, rows in a box `height` high.
/// True when the ticks changed. (A plain list; the line's objects:
/// [`object_ticks`].)
pub fn tick_list(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    items: &[Item],
    chosen: &mut Option<Vec<String>>,
    height: f32,
) -> bool {
    let rows = Rows::plain(items.iter().map(|x| (x.key.clone(), x.label.clone())));
    object_ticks(ui, id, &rows, How::default(), chosen, height)
}

fn list_id(id: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::new(("tick-list", id))
}

/// The list `id` is in a menu of the window `ui` is in: how its *Other
/// routes* are open lasts with the window, not with the menu.
pub fn keep(ui: &egui::Ui, id: impl std::hash::Hash + std::fmt::Debug) {
    object_list::keep(ui, list_id(id));
}

/// How many rows of list `id` are ticked: of the routes worked on, of the
/// others.
pub fn counts(
    ctx: &egui::Context,
    id: impl std::hash::Hash + std::fmt::Debug,
    rows: &Rows,
    chosen: &Option<Vec<String>>,
    untouched: Untouched,
) -> (usize, usize) {
    let t = object_list::ticked_kept(ctx, list_id(id), rows, chosen, untouched);
    (t.worked, t.others)
}

/// The list `id` of the line's objects `rows`, those of the routes worked
/// on first ([`crate::object_list`]): as [`tick_list`], with a closed
/// *Other routes* saying how many are ticked inside.
pub fn object_ticks(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rows: &Rows,
    how: How<'_>,
    chosen: &mut Option<Vec<String>>,
    height: f32,
) -> bool {
    let id = list_id(id);
    object_list::keep(ui, id);
    let key = id.with("search");
    let mut q: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let mut changed = false;
    ui.horizontal(|ui| {
        let label = ui.label("search");
        ui.add(
            egui::TextEdit::singleline(&mut q)
                .hint_text("name or id")
                .desired_width(140.0),
        )
        .labelled_by(label.id)
        .on_hover_text(if rows.has_others() {
            "Shows the rows whose name, id or route contains this (upper and lower case alike): \
             those of the routes worked on first, then the other routes'"
        } else {
            "Shows the rows whose name or id contains this (upper and lower case alike)"
        });
        if !q.is_empty()
            && ui
                .small_button("×")
                .on_hover_text("Clear the search")
                .clicked()
        {
            q.clear();
        }
    });
    ui.data_mut(|d| d.insert_temp(key, q.clone()));
    let shown = object_list::shown_kept(ui.ctx(), id, rows, &q);
    let ticks = object_list::ticked_kept(ui.ctx(), id, rows, chosen, how.untouched);
    let (n, total) = (ticks.worked + ticks.others, rows.len());
    if !how.bare {
        ui.horizontal(|ui| {
            let others = if rows.has_others() {
                "; those under Other routes too"
            } else {
                ""
            };
            for (action, name, tip) in [
                (
                    Action::All,
                    "All",
                    "Tick the rows shown (every row: also rows added later)",
                ),
                (Action::None, "None", "Untick the rows shown"),
                (
                    Action::Invert,
                    "Invert",
                    "Tick the rows shown that are not, untick the others",
                ),
            ] {
                if ui
                    .small_button(name)
                    .on_hover_text(format!("{tip}{others}"))
                    .clicked()
                {
                    apply(rows, &shown.found, chosen, how.untouched, action);
                    changed = true;
                }
            }
            if how.untouched == Untouched::Worked
                && rows.has_others()
                && ui
                    .small_button("Worked on")
                    .on_hover_text(
                        "Tick the rows of the routes worked on, as before anything was ticked \
                         here (they change with Versions › Working on…)",
                    )
                    .clicked()
            {
                *chosen = None;
                changed = true;
            }
            let mut count = format!("{n} of {total} ticked");
            if shown.searching && shown.found.len() < total {
                count.push_str(&format!(" ({} shown)", shown.found.len()));
            }
            ui.label(egui::RichText::new(count).small().weak());
        });
    }
    let sweep = Sweep::new(ui, id);
    let mut given: Option<(std::ops::RangeInclusive<usize>, bool)> = None;
    egui::Frame::group(ui.style())
        .inner_margin(4.0)
        .show(ui, |ui| {
            let row = ui.spacing().interact_size.y;
            crate::check_help::list_rows(
                ui,
                id.with("height"),
                height,
                egui::ScrollArea::vertical()
                    .id_salt(id.with("rows"))
                    .auto_shrink([true, false]),
                row,
                shown.lines.len(),
                |ui, range| {
                    ui.set_min_width(240.0);
                    if shown.lines.is_empty() {
                        ui.label(egui::RichText::new("nothing found").small().weak());
                    }
                    let end = range.end.min(shown.lines.len());
                    for n in range.start..end {
                        let width = ui.available_width().max(240.0);
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(width, row), egui::Sense::click());
                        let k = match shown.lines[n] {
                            Line::Row(k) => k,
                            line => {
                                object_list::other_line(
                                    ui,
                                    id,
                                    rows,
                                    &shown,
                                    line,
                                    rect,
                                    Some(&ticks),
                                    how.note,
                                );
                                continue;
                            }
                        };
                        let mut on = ticks.on[k];
                        resp.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::Checkbox,
                                true,
                                on,
                                object_list::row_words(rows, k, shown.searching),
                            )
                        });
                        if let Some((lines, v)) = sweep.row(ui, n, rect, &resp, on) {
                            on = v;
                            given = Some((lines, v));
                        }
                        // A box and the label; unticked greyed.
                        let visuals = ui.visuals();
                        let colour = if on {
                            visuals.text_color()
                        } else {
                            visuals.weak_text_color()
                        };
                        if resp.hovered() {
                            ui.painter().rect_filled(rect, 2.0, visuals.faint_bg_color);
                        }
                        let left = rect.left() + object_list::indent(rows, k, shown.searching);
                        paint_box(
                            ui.painter(),
                            egui::pos2(left + 3.0, rect.center().y),
                            on,
                            colour,
                        );
                        object_list::paint_row(
                            ui,
                            rows,
                            k,
                            shown.searching,
                            (rect, left + 22.0),
                            colour,
                        );
                        let tip = "Click to flip; press and drag across rows to give them all \
                                   this state; shift-click: the range from the row clicked before";
                        if k >= rows.worked() && !how.note.is_empty() {
                            resp.on_hover_text(format!("{}\n\n{tip}", how.note));
                        } else {
                            resp.on_hover_text(tip);
                        }
                    }
                },
            );
        });
    if let Some((lines, v)) = given {
        let give: Vec<(usize, bool)> = shown
            .lines
            .iter()
            .take(lines.end() + 1)
            .skip(*lines.start())
            .filter_map(|l| match l {
                Line::Row(k) => Some((*k, v)),
                _ => None,
            })
            .collect();
        set(rows, chosen, how.untouched, &give);
        changed = true;
    }
    if changed {
        ui.ctx().request_repaint();
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn items() -> Vec<Item> {
        vec![
            Item::new("a1", "Alpha 1"),
            Item::new("a2", "alpha 2"),
            Item::new("b1", "Beta 1"),
        ]
    }

    /// Typed "ALPHA": two rows shown; All ticks those two only, Invert
    /// flips them, the third row keeps its tick; All with nothing typed is
    /// every row.
    #[test]
    fn search_then_all_ticks_the_rows_found_only() {
        let mut h = Harness::new_ui_state(
            |ui, chosen: &mut Option<Vec<String>>| {
                tick_list(ui, "test", &items(), chosen, 120.0);
            },
            Some(Vec::new()),
        );
        h.run();
        h.get_by_label("0 of 3 ticked");
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "search")
            .focus();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "search")
            .type_text("ALPHA");
        h.run();
        h.get_by_label("0 of 3 ticked (2 shown)");
        assert!(h.query_by_label("Beta 1").is_none());
        h.get_by_label("All").click();
        h.run();
        assert_eq!(
            h.state().as_deref(),
            Some(&["a1".to_owned(), "a2".to_owned()][..])
        );
        h.get_by_label("Invert").click();
        h.run();
        assert_eq!(h.state().as_deref(), Some(&[][..]));
        // The search cleared: All is every row.
        h.get_by_label("×").click();
        h.run();
        h.get_by_label("Beta 1").click();
        h.run();
        assert_eq!(h.state().as_deref(), Some(&["b1".to_owned()][..]));
        h.get_by_label("All").click();
        h.run();
        assert_eq!(*h.state(), None);
        h.get_by_label("3 of 3 ticked");
        h.get_by_label("None").click();
        h.run();
        assert_eq!(h.state().as_deref(), Some(&[][..]));
    }

    /// Hundreds of rows: the box keeps its height (only the rows in view
    /// are laid out).
    #[test]
    fn many_rows_scroll_in_a_fixed_box() {
        let many: Vec<Item> = (0..500)
            .map(|k| Item::new(format!("S1:{k}"), format!("S1 span {k}")))
            .collect();
        let mut h = Harness::new_ui_state(
            move |ui, chosen: &mut Option<Vec<String>>| {
                tick_list(ui, "many", &many, chosen, 120.0);
            },
            None,
        );
        h.run();
        h.get_by_label("500 of 500 ticked");
        assert!(h.query_by_label("S1 span 0").is_some());
        assert!(h.query_by_label("S1 span 499").is_none());
        assert!(h.get_by_label("S1 span 0").rect().height() < 40.0);
    }

    /// Five rows, the first two on the route worked on.
    fn two_routes() -> Rows {
        use crate::object_list::{Division, Entry};
        let entries = [
            ("a1", "south"),
            ("b1", "north"),
            ("b2", "north"),
            ("a2", "south"),
            ("a3", "south"),
        ]
        .into_iter()
        .map(|(k, r)| Entry::new(k, k.to_uppercase(), Some(&vec![r.to_owned()])))
        .collect();
        let line = ["north".to_owned(), "south".to_owned()];
        let worked = std::iter::once("north".to_owned()).collect();
        Rows::of(entries, Some(&worked), &line, Division::Routes)
    }

    fn keys(v: &[&str]) -> Option<Vec<String>> {
        Some(v.iter().map(|s| (*s).to_owned()).collect())
    }

    /// All, None and Invert are about every row, also those folded, and
    /// the count says so; the first untick of an untouched list leaves
    /// every other row ticked, those of the other routes too (decided
    /// 2026-12-17; before, in a check's scope, only the routes worked on
    /// stayed ticked).
    #[test]
    fn the_buttons_are_about_every_row() {
        let rows = two_routes();
        let all: Vec<usize> = (0..rows.len()).collect();
        let mut c = None;
        apply(&rows, &all, &mut c, Untouched::Every, Action::None);
        assert_eq!(c, keys(&[]));
        apply(&rows, &all, &mut c, Untouched::Every, Action::Invert);
        assert_eq!(c.as_ref().map(Vec::len), Some(5));
        apply(&rows, &all, &mut c, Untouched::Every, Action::All);
        assert_eq!(c, None, "every row, also rows added later");
        // Some found by the search: the others keep their ticks.
        let mut c = keys(&["b1", "a3"]);
        apply(&rows, &all[..2], &mut c, Untouched::Every, Action::Invert);
        assert_eq!(c, keys(&["a3", "b2"]));
        let mut c = None;
        set(&rows, &mut c, Untouched::Every, &[(0, false)]);
        assert_eq!(c.as_ref().map(Vec::len), Some(4));
    }

    /// A check's scope (decided 2026-12-17): nothing ticked in it yet is
    /// the routes worked on; the first tick of another route's row is
    /// added to them, All is every row by name, Worked on goes back.
    #[test]
    fn an_untouched_scope_is_the_routes_worked_on() {
        let rows = two_routes();
        let all: Vec<usize> = (0..rows.len()).collect();
        let on = Untouched::Worked;
        let mut c = None;
        set(&rows, &mut c, on, &[(2, true)]);
        assert_eq!(c, keys(&["b1", "b2", "a1"]));
        let mut c = None;
        set(&rows, &mut c, on, &[(0, false)]);
        assert_eq!(c, keys(&["b2"]));
        let mut c = None;
        apply(&rows, &all, &mut c, on, Action::Invert);
        assert_eq!(c, keys(&["a1", "a2", "a3"]));
        let mut c = None;
        apply(&rows, &all, &mut c, on, Action::All);
        assert_eq!(c.as_ref().map(Vec::len), Some(5));
        let how = How {
            untouched: on,
            ..How::default()
        };
        let mut h = Harness::new_ui_state(
            move |ui, chosen: &mut Option<Vec<String>>| {
                object_ticks(ui, "worked", &rows, how, chosen, 200.0);
            },
            None,
        );
        h.run();
        h.get_by_label("2 of 5 ticked");
        h.get_by_label("Other routes (3)");
        h.get_by_label("B1").click();
        h.run();
        assert_eq!(*h.state(), keys(&["b2"]));
        h.get_by_label("Worked on").click();
        h.run();
        assert_eq!(*h.state(), None);
    }

    /// The fold of a tick list: closed, its row counts the ticks inside;
    /// open, a row ticked there changes the count; a search shows it open.
    #[test]
    fn ticks_under_other_routes_are_counted() {
        let rows = two_routes();
        let mut h = Harness::new_ui_state(
            move |ui, chosen: &mut Option<Vec<String>>| {
                object_ticks(ui, "fold", &rows, How::default(), chosen, 200.0);
            },
            keys(&["b1", "a2"]),
        );
        h.run();
        h.get_by_label("2 of 5 ticked");
        assert!(h.query_by_label("A1").is_none(), "closed at first");
        h.get_by_label("Other routes (3, 1 ticked)").click();
        h.run();
        h.get_by_label("Route south (3, 1 ticked)").click();
        h.run();
        h.get_by_label("A1").click();
        h.run();
        assert_eq!(*h.state(), keys(&["b1", "a2", "a1"]));
        h.get_by_label("Other routes (3, 2 ticked)").click();
        h.run();
        assert!(h.query_by_label("A1").is_none());
        h.get_by_label("None").click();
        h.run();
        assert_eq!(*h.state(), keys(&[]), "None is about the folded rows too");
        let field = |h: &Harness<'_, Option<Vec<String>>>| {
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, "search")
                .focus();
        };
        field(&h);
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "search")
            .type_text("2");
        h.run();
        h.get_by_label("Other routes (1 of 3 found)");
        h.get_by_label("A2  · route south");
        h.get_by_label("B2");
    }
}
