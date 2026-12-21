// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A list to tick many rows of** (decided 2026-12-11: *"a list of joints
//! i can pick from (select all, none, reverse, drag through to mass select
//! or unselect) as in sections"*): OHL-Design's sections list in
//! OHL-Structure, its behaviour copied (the shared crate unchanged, as
//! decided then).
//!
//! A search, the rows' kinds as buttons with their counts (one shown, or
//! all), **All**, **None** and **Reverse** acting on the rows shown, and the
//! rows: a press flips one, dragged across others it gives them the same
//! state, shift-click does a range. What is ticked is kept while the search
//! or the kind hides it, and the count says so.

use std::collections::BTreeSet;

use eframe::egui;

/// A kind of rows: its button, its colour in the rows.
#[derive(Debug, Clone)]
pub struct Kind {
    /// Its name ("not laid out yet"), on the button and in the rows.
    pub name: String,
    /// What it means, on hover of the button.
    pub hover: String,
    /// Its rows' words in the warning colour.
    pub warn: bool,
}

/// A row.
#[derive(Debug, Clone)]
pub struct TickRow {
    /// What is kept when it is ticked, and shown first.
    pub key: String,
    /// What is said of it ("4 members").
    pub note: String,
    /// Its kind: an index into the kinds given.
    pub kind: usize,
    /// More words of its state, after its kind's name (why).
    pub why: String,
    /// What the search also looks in (groups, members), lower case.
    pub search: String,
    /// Ticked only by a click on it alone: All, Reverse, a drag or a
    /// shift-click over it leave it as it is unless they untick it.
    pub own: bool,
}

impl TickRow {
    /// Whether the search `q` (lower case) finds it.
    fn found(&self, q: &str) -> bool {
        q.is_empty() || self.key.to_lowercase().contains(q) || self.search.contains(q)
    }
}

/// What a button of the list does to the rows shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Ticks them.
    All,
    /// Unticks them.
    None,
    /// Ticks those that are not, unticks the others.
    Reverse,
}

/// `action` on the rows `shown` (indices); the others keep their ticks.
pub fn apply(rows: &[TickRow], shown: &[usize], ticked: &mut BTreeSet<String>, action: Action) {
    for &k in shown {
        let key = &rows[k].key;
        let on = match action {
            Action::All => true,
            Action::None => false,
            Action::Reverse => !ticked.contains(key),
        };
        if on && rows[k].own {
            continue;
        }
        set(ticked, key, on);
    }
}

fn set(ticked: &mut BTreeSet<String>, key: &str, on: bool) {
    if on {
        ticked.insert(key.to_owned());
    } else {
        ticked.remove(key);
    }
}

/// The search and the kind shown of a list, kept while its window is open.
#[derive(Debug, Clone, Default)]
pub struct Shown {
    /// The search as typed.
    pub search: String,
    /// The kind shown (none: all).
    pub kind: Option<usize>,
}

impl Shown {
    /// The rows it shows.
    pub fn rows(&self, rows: &[TickRow]) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        (0..rows.len())
            .filter(|&k| self.kind.is_none_or(|x| x == rows[k].kind) && rows[k].found(&q))
            .collect()
    }
}

/// How a row is taken, on its hover.
const TIP: &str = "Click: tick or untick. Press and drag over rows: all of them. Shift-click: all \
     from the row clicked before.";

/// The list `id` of `rows`, `height` high; `also` drawn after its buttons.
/// True when a tick changed.
#[allow(clippy::too_many_arguments)]
pub fn tick_rows(
    ui: &mut egui::Ui,
    id: egui::Id,
    kinds: &[Kind],
    rows: &[TickRow],
    shown: &mut Shown,
    ticked: &mut BTreeSet<String>,
    height: f32,
    hint: &str,
    also: impl FnOnce(&mut egui::Ui, &mut BTreeSet<String>),
) -> bool {
    let before = ticked.len();
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Search");
        ui.add(
            egui::TextEdit::singleline(&mut shown.search)
                .hint_text(hint)
                .desired_width(150.0),
        )
        .labelled_by(label.id);
        if !shown.search.is_empty() && ui.small_button("×").on_hover_text("Clear").clicked() {
            shown.search.clear();
        }
        ui.separator();
        ui.selectable_value(&mut shown.kind, None, format!("all {}", rows.len()))
            .on_hover_text("Shows every row");
        for (k, kind) in kinds.iter().enumerate() {
            let n = rows.iter().filter(|r| r.kind == k).count();
            if n > 0 || shown.kind == Some(k) {
                ui.selectable_value(&mut shown.kind, Some(k), format!("{} {n}", kind.name))
                    .on_hover_text(format!("Shows only these: {}", kind.hover));
            }
        }
    });
    let list = shown.rows(rows);
    ui.horizontal_wrapped(|ui| {
        for (action, name, tip) in [
            (Action::All, "All", "Tick the rows shown"),
            (Action::None, "None", "Untick the rows shown"),
            (
                Action::Reverse,
                "Reverse",
                "Tick the rows shown that are not, untick the others",
            ),
        ] {
            if ui.button(name).on_hover_text(tip).clicked() {
                apply(rows, &list, ticked, action);
                changed = true;
            }
        }
        also(ui, ticked);
        let hidden = rows.len() - list.len();
        let mut words = format!("{} of {} ticked", ticked.len(), rows.len());
        if hidden > 0 {
            let under = {
                let here = list
                    .iter()
                    .filter(|&&k| ticked.contains(&rows[k].key))
                    .count();
                ticked.len() - here
            };
            words.push_str(&format!(" ({under} of them not shown)"));
        }
        ui.label(egui::RichText::new(words).weak());
    });
    let sweep = Sweep::new(ui, id);
    let mut given: Option<(std::ops::RangeInclusive<usize>, bool, bool)> = None;
    egui::Frame::group(ui.style())
        .inner_margin(4.0)
        .show(ui, |ui| {
            let row = ui.spacing().interact_size.y;
            egui::ScrollArea::vertical()
                .id_salt(id.with("rows"))
                .auto_shrink([false, true])
                .max_height(height)
                .show_rows(ui, row, list.len().max(1), |ui, range| {
                    if list.is_empty() {
                        ui.label(egui::RichText::new("Nothing found").weak());
                    }
                    for n in range.start..range.end.min(list.len()) {
                        let r = &rows[list[n]];
                        let on = ticked.contains(&r.key);
                        if let Some(g) = draw_row(ui, &sweep, n, r, &kinds[r.kind], on, row) {
                            given = Some(g);
                        }
                    }
                });
        });
    if let Some((lines, on, alone)) = given {
        for n in lines {
            if let Some(&k) = list.get(n) {
                if on && rows[k].own && !alone {
                    continue;
                }
                set(ticked, &rows[k].key, on);
            }
        }
        changed = true;
    }
    if changed {
        ui.ctx().request_repaint();
    }
    changed || ticked.len() != before
}

/// Row `r` as line `n`: its box, name, note and state; what a press on it
/// gives which lines.
fn draw_row(
    ui: &mut egui::Ui,
    sweep: &Sweep,
    n: usize,
    r: &TickRow,
    kind: &Kind,
    on: bool,
    height: f32,
) -> Option<(std::ops::RangeInclusive<usize>, bool, bool)> {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(240.0), height),
        egui::Sense::click(),
    );
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, r.key.as_str())
    });
    let out = sweep.row(ui, n, rect, &resp, on);
    let on = out.as_ref().map_or(on, |o| o.1);
    let visuals = ui.visuals();
    let (text, weak) = (visuals.text_color(), visuals.weak_text_color());
    let colour = if on { text } else { weak };
    let state = if kind.warn {
        visuals.warn_fg_color
    } else {
        weak
    };
    let hover = visuals.faint_bg_color;
    let painter = ui.painter_at(rect);
    if resp.hovered() {
        painter.rect_filled(rect, 2.0, hover);
    }
    let y = rect.center().y;
    paint_box(&painter, egui::pos2(rect.left() + 3.0, y), on, colour);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let put = |x: f32, words: String, colour: egui::Color32| {
        painter
            .text(
                egui::pos2(x, y),
                egui::Align2::LEFT_CENTER,
                words,
                font.clone(),
                colour,
            )
            .right()
    };
    let name = put(rect.left() + 24.0, r.key.clone(), colour);
    let note = put((rect.left() + 120.0).max(name + 12.0), r.note.clone(), weak);
    let words = if r.why.is_empty() {
        kind.name.clone()
    } else {
        format!("{}: {}", kind.name, r.why)
    };
    put((rect.left() + 210.0).max(note + 12.0), words.clone(), state);
    resp.on_hover_text(format!("{}, {}, {words}\n\n{TIP}", r.key, r.note));
    out
}

/// A press on a row dragged across others, shift-click and the keyboard.
/// Made once per frame, before the rows.
struct Sweep {
    id: egui::Id,
    pressed: bool,
    shift: bool,
}

impl Sweep {
    fn new(ui: &egui::Ui, id: egui::Id) -> Self {
        // A drag ends with the button.
        if !ui.input(|i| i.pointer.primary_down()) {
            ui.data_mut(|d| d.remove::<bool>(id.with("drag")));
        }
        Self {
            id,
            pressed: ui.is_enabled() && ui.input(|i| i.pointer.primary_pressed()),
            shift: ui.input(|i| i.modifiers.shift),
        }
    }

    /// Line `n` drawn at `rect` (its response `resp`, ticked: `on`): the
    /// lines to give a state, which, and whether by a press or click on it
    /// alone (not a drag or a shift-click); none: nothing happens here.
    fn row(
        &self,
        ui: &egui::Ui,
        n: usize,
        rect: egui::Rect,
        resp: &egui::Response,
        on: bool,
    ) -> Option<(std::ops::RangeInclusive<usize>, bool, bool)> {
        let drag_key = self.id.with("drag");
        let anchor_key = self.id.with("anchor");
        let pressed_key = self.id.with("pressed");
        // By the pointer's place: a drag started on another row keeps the
        // hover on that one. Not through a window lying over this one.
        let at = ui.input(|i| i.pointer.latest_pos());
        let over = at.is_some_and(|p| {
            rect.contains(p)
                && ui.clip_rect().contains(p)
                && ui.ctx().layer_id_at(p) == Some(ui.layer_id())
        });
        let drag = ui.data(|d| d.get_temp::<bool>(drag_key));
        let mut out = None;
        if over && self.pressed {
            let v = !on;
            let anchor = ui.data(|d| d.get_temp::<usize>(anchor_key));
            out = Some(match anchor {
                Some(a) if self.shift => (a.min(n)..=a.max(n), v, false),
                _ => (n..=n, v, true),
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
            out = Some((n..=n, v, false));
        }
        // A click without a press on it (the keyboard, a screen reader)
        // flips it; a press flipped it already.
        if resp.clicked() {
            let by_press = ui.data_mut(|d| d.remove_temp::<usize>(pressed_key));
            if by_press != Some(n) {
                out = Some((n..=n, !on, true));
                ui.data_mut(|d| d.insert_temp(anchor_key, n));
            }
        }
        out
    }
}

/// The box of a row, its left edge at `left`, ticked or not.
fn paint_box(painter: &egui::Painter, left: egui::Pos2, on: bool, colour: egui::Color32) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn kinds() -> Vec<Kind> {
        ["to do", "done"]
            .into_iter()
            .map(|n| Kind {
                name: n.into(),
                hover: String::new(),
                warn: false,
            })
            .collect()
    }

    fn rows() -> Vec<TickRow> {
        [
            ("N1", 0, "legs"),
            ("N2", 1, "legs"),
            ("P1", 0, "arm"),
            ("P2", 0, "arm"),
        ]
        .into_iter()
        .map(|(key, kind, group)| TickRow {
            key: key.into(),
            note: "2 members".into(),
            kind,
            why: String::new(),
            search: group.into(),
            own: false,
        })
        .collect()
    }

    type State = (Shown, BTreeSet<String>);

    fn list(state: State) -> Harness<'static, State> {
        let mut h = Harness::new_ui_state(
            |ui, (shown, ticked): &mut State| {
                let id = egui::Id::new("test-list");
                tick_rows(
                    ui,
                    id,
                    &kinds(),
                    &rows(),
                    shown,
                    ticked,
                    200.0,
                    "",
                    |_, _| {},
                );
            },
            state,
        );
        h.run();
        h
    }

    fn keys(h: &Harness<'static, State>) -> Vec<String> {
        h.state().1.iter().cloned().collect()
    }

    /// The buttons act on the rows shown: the search looks in the names and
    /// the groups, a kind's button shows its rows; what is hidden keeps its
    /// tick and is counted.
    #[test]
    fn the_buttons_act_on_the_rows_shown() {
        let mut h = list((Shown::default(), BTreeSet::from(["N2".to_owned()])));
        h.state_mut().0.search = "ARM".into();
        h.run();
        h.get_by_label("1 of 4 ticked (1 of them not shown)");
        h.get_by_label("All").click();
        h.run();
        assert_eq!(keys(&h), ["N2", "P1", "P2"]);
        h.state_mut().0.search.clear();
        h.get_by_label("to do 3").click();
        h.run();
        h.get_by_label("Reverse").click();
        h.run();
        assert_eq!(keys(&h), ["N1", "N2"]);
        h.get_by_label("all 4").click();
        h.run();
        h.get_by_label("None").click();
        h.run();
        assert!(keys(&h).is_empty());
    }

    /// A press on a row dragged over others gives them its new state; a
    /// shift-click the range from the row clicked before.
    #[test]
    fn a_drag_ticks_every_row_it_crosses() {
        let mut h = list((Shown::default(), BTreeSet::new()));
        let at = |h: &Harness<'static, State>, k: &str| h.get_by_label(k).rect().center();
        let (a, b, c) = (at(&h, "N1"), at(&h, "N2"), at(&h, "P1"));
        let button = |pos, pressed, modifiers| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        h.event(egui::Event::PointerMoved(a));
        h.event(button(a, true, egui::Modifiers::NONE));
        h.step();
        for p in [b, c] {
            h.event(egui::Event::PointerMoved(p));
            h.step();
        }
        h.event(button(c, false, egui::Modifiers::NONE));
        h.run();
        assert_eq!(keys(&h), ["N1", "N2", "P1"]);
        // Shift-click from N1 to P1: the press on P1 unticks the range.
        h.event(egui::Event::PointerMoved(a));
        h.event(button(a, true, egui::Modifiers::NONE));
        h.event(button(a, false, egui::Modifiers::NONE));
        h.run();
        assert_eq!(keys(&h), ["N2", "P1"]);
        h.event_modifiers(
            button(c, true, egui::Modifiers::SHIFT),
            egui::Modifiers::SHIFT,
        );
        h.event_modifiers(
            button(c, false, egui::Modifiers::SHIFT),
            egui::Modifiers::SHIFT,
        );
        h.run();
        assert!(keys(&h).is_empty(), "{:?}", keys(&h));
    }
}
