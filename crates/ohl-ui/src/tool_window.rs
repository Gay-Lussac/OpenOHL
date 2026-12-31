// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the windows the tools open share, in both applications (decided
//! 2026-11-14: "user friendlier for humans that don't know the program"):
//! at the top one plain sentence of what the window does, its longer text
//! behind a **(?)** and a **User guide ↗** button opening the tool's
//! section of the manual ([`intro`]); labels whose help was only on hover
//! with a visible (?) ([`label`], [`heading`]); one button row at the
//! bottom, the action first, Cancel last ([`buttons`]). The rules:
//! docs/development/tool-pages.md. Each application opens its manual
//! itself (the closure given to [`intro`]).

use eframe::egui;

/// A heading's anchor as the book makes it: lower case, spaces as `-`,
/// other signs left out.
pub fn anchor(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// A small **(?)** whose hover holds `long`.
pub fn question(ui: &mut egui::Ui, long: &str) -> egui::Response {
    ui.add(
        egui::Label::new(egui::RichText::new("(?)").small().strong()).sense(egui::Sense::hover()),
    )
    .on_hover_text(long)
}

/// Whether `text` (a page of the book, as markdown) has a heading whose
/// anchor is `anchor` — for the tests that every User guide button
/// leads somewhere.
pub fn has_heading(text: &str, anchor_wanted: &str) -> bool {
    text.lines()
        .any(|l| l.starts_with('#') && anchor(l.trim_start_matches('#').trim()) == anchor_wanted)
}

/// The window's top: `what` it does in one sentence, `more` behind a
/// **(?)**, a **User guide ↗** button calling `open` (the application
/// opens its manual at the tool's section; why it did not is shown below
/// the row). `key` tells this window's error apart from another's.
pub fn intro(
    ui: &mut egui::Ui,
    what: &str,
    more: &str,
    key: &str,
    open: impl FnOnce() -> Result<(), String>,
) {
    let id = ui.id().with(("tool-guide-error", key));
    ui.add(egui::Label::new(what).wrap());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if !more.is_empty() {
            question(ui, more);
            ui.label(egui::RichText::new("more").small().weak())
                .on_hover_text(more);
        }
        if guide_clicked(ui) {
            let error = open().err();
            ui.data_mut(|d| d.insert_temp(id, error));
        }
    });
    if let Some(Some(e)) = ui.data(|d| d.get_temp::<Option<String>>(id)) {
        crate::messages::error_label(ui, egui::RichText::new(e).small());
    }
    ui.add_space(4.0);
}

/// The small **User guide ↗** button; true when clicked.
fn guide_clicked(ui: &mut egui::Ui) -> bool {
    ui.small_button("User guide ↗")
        .on_hover_text("This tool's section of the manual: what it does, step by step")
        .clicked()
}

/// A **User guide ↗** button on its own (a tool strip's): `open` called
/// on a click; why it did not open shown beside it. `key` tells this
/// button's error apart from another's.
pub fn guide_button(ui: &mut egui::Ui, key: &str, open: impl FnOnce() -> Result<(), String>) {
    let id = ui.id().with(("tool-guide-error", key));
    if guide_clicked(ui) {
        let error = open().err();
        ui.data_mut(|d| d.insert_temp(id, error));
    }
    if let Some(Some(e)) = ui.data(|d| d.get_temp::<Option<String>>(id)) {
        crate::messages::error_label(ui, egui::RichText::new(e).small());
    }
}

/// A field's name with its help behind a visible **(?)** (the help on
/// hover of the name too).
pub fn label(ui: &mut egui::Ui, text: &str, help: &str) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let r = ui.label(text).on_hover_text(help);
        question(ui, help);
        r
    })
    .inner
}

/// A section's title with its explanation behind a **(?)** (the small
/// grey lines that were under it).
pub fn heading(ui: &mut egui::Ui, title: &str, help: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.strong(title).on_hover_text(help);
        question(ui, help);
    });
}

/// The keyboard goes into `field`, the first text field of a window, when
/// the window opens — also where a view had it from a click before
/// (2026-12-31: G after a click in the 3D view opened its window with the
/// keyboard still in the view) — and what is in the field is selected, so
/// that typing replaces it. Called each frame the window is shown.
pub fn first_field(ui: &egui::Ui, field: &egui::Response) {
    let ctx = ui.ctx();
    let id = field.id.with("window opened");
    let now = ctx.cumulative_frame_nr();
    let before = ctx.data_mut(|d| {
        let before = d.get_temp::<u64>(id);
        d.insert_temp(id, now);
        before
    });
    if before.is_some_and(|b| now <= b + 1) {
        return;
    }
    field.request_focus();
    select_all(ctx, field.id);
}

/// What is in `field`, a text field with a value offered, is selected when
/// the keyboard comes into it, by Tab or by a click: what is typed then
/// replaces the value instead of being put into the middle of it.
pub fn select_when_entered(ui: &egui::Ui, field: &egui::Response) {
    let ctx = ui.ctx();
    let id = field.id.with("entered by a click");
    if field.gained_focus() {
        if ui.input(|i| i.pointer.any_down()) {
            // (The press sets the cursor; the selection follows the click.)
            ctx.data_mut(|d| d.insert_temp(id, true));
        } else {
            select_all(ctx, field.id);
        }
    }
    if ui.input(|i| i.pointer.any_released())
        && ctx.data_mut(|d| d.remove_temp::<bool>(id)).is_some()
        && field.clicked()
    {
        select_all(ctx, field.id);
    }
}

fn select_all(ctx: &egui::Context, field: egui::Id) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::text_edit::TextEditState::load(ctx, field).unwrap_or_default();
    // (Past the end: taken back to it where the text is drawn.)
    let all = CCursorRange::two(CCursor::new(0), CCursor::new(usize::MAX));
    state.cursor.set_char_range(Some(all));
    state.store(ctx, field);
}

/// What is in the window `key` above its [`foot`], scrolled where both
/// together are taller than `most`: the window's buttons always stay in
/// sight.
pub fn body<R>(
    ui: &mut egui::Ui,
    key: &str,
    most: f32,
    rows: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let foot = ui.data(|d| d.get_temp::<f32>(foot_key(key)));
    let max_height = (most - foot.unwrap_or(40.0)).max(80.0);
    egui::ScrollArea::vertical()
        .id_salt((key, "window body"))
        .max_height(max_height)
        // Taller content: as tall as allowed, not the default minimum.
        .min_scrolled_height(max_height)
        .show(ui, rows)
        .inner
}

/// The bottom of the window `key`, under its [`body`]: its buttons and what
/// is said beside them, never scrolled away.
pub fn foot<R>(ui: &mut egui::Ui, key: &str, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let top = ui.cursor().top();
    let inner = content(ui);
    let height = ui.cursor().top() - top;
    let key = foot_key(key);
    let was = ui.data_mut(|d| {
        let was = d.get_temp::<f32>(key);
        d.insert_temp(key, height);
        was
    });
    // (Drawn again before it is shown: the body makes room for it.)
    if was.is_some_and(|h| (h - height).abs() > 0.5) {
        ui.ctx().request_discard("the height of a window's bottom");
    }
    inner
}

/// Where the height of a window's [`foot`] is remembered.
fn foot_key(key: &str) -> egui::Id {
    egui::Id::new(("window foot", key))
}

/// How tall the contents of a window may be on the screen of `ctx`, its
/// title and margins taken off.
pub fn room(ctx: &egui::Context) -> f32 {
    ctx.content_rect().height() - 60.0
}

/// What the button row asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// The window's action (Apply, Add, Keep…).
    Action,
    /// Cancel.
    Cancel,
}

/// The keys a window takes for its buttons (said on their hover).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keys {
    /// Enter for the action, Escape for Cancel.
    Both,
    /// Escape for Cancel only (a deletion's confirmation: never Enter).
    Escape,
}

/// The window's bottom: a line, then `action` (enabled when `enabled`;
/// `why_not` on hover when it is not) and **Cancel**, the `keys` the
/// window takes said on their hover.
pub fn buttons(
    ui: &mut egui::Ui,
    action: &str,
    enabled: bool,
    why_not: Option<&str>,
    keys: Keys,
) -> Option<Pressed> {
    buttons_with(ui, action, enabled, why_not, keys, |_| ()).0
}

/// As [`buttons`], with `also` drawn between the action and Cancel (a
/// second action of the window, e.g. *Withhold all (delete)*): what it
/// gives is returned beside what the row asked for.
pub fn buttons_with<R>(
    ui: &mut egui::Ui,
    action: &str,
    enabled: bool,
    why_not: Option<&str>,
    keys: Keys,
    also: impl FnOnce(&mut egui::Ui) -> R,
) -> (Option<Pressed>, R) {
    let mut out = None;
    let mut extra = None;
    ui.separator();
    // Their ids from the window's own, not from the count of widgets drawn
    // above them: a list above that changes in the frame of a press (a
    // user leaving while Stop hosting is pressed) gave them new ids, and
    // the press went to the old ones — lost, the window staying open.
    let id = ui.id().with("tool-window-buttons");
    ui.scope_builder(egui::UiBuilder::new().id(id), |ui| {
        ui.horizontal(|ui| {
            let b = ui
                .add_enabled(
                    enabled,
                    egui::Button::new(egui::RichText::new(action).strong()),
                )
                .on_hover_text(if keys == Keys::Both {
                    "Enter"
                } else {
                    "Click to confirm"
                });
            let b = match why_not {
                Some(w) => b.on_disabled_hover_text(w),
                None => b,
            };
            if b.clicked() {
                out = Some(Pressed::Action);
            }
            extra = Some(also(ui));
            if ui
                .button("Cancel")
                .on_hover_text("Escape: nothing changes")
                .clicked()
            {
                out = Some(Pressed::Cancel);
            }
        });
    });
    (out, extra.expect("drawn above"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_are_the_books() {
        assert_eq!(anchor("Move structure"), "move-structure");
        assert_eq!(anchor("Follow and snap"), "follow-and-snap");
        assert_eq!(
            anchor("Edit on a kept measurement, or a note"),
            "edit-on-a-kept-measurement-or-a-note"
        );
        assert!(has_heading("text\n## Add a joint\n", "add-a-joint"));
        assert!(!has_heading("Add a joint\n", "add-a-joint"));
    }
}
