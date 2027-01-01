// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Keys and small windows: Cross-section, Go to, the edit keys, First
//! steps, the tool windows, the Project › Terrain menu, Help › Controls.

use super::*;

/// C opens the Cross-section window (not while typing; ⌘C / Ctrl+C is
/// not taken).
pub(super) fn cut_key(ctx: &egui::Context, r: &mut Ready) {
    if !ctx.text_edit_focused()
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::C))
    {
        r.open_cut_dialog();
    }
}

/// G opens "Go to structure" (not while typing).
pub(super) fn goto_key(ctx: &egui::Context, r: &mut Ready) {
    let open_key = !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::G));
    if open_key && r.goto.is_none() {
        let current = match &r.selection {
            Selection::Structure(id) => Some(id.clone()),
            _ => None,
        };
        r.goto = current.or_else(|| first_listed(r));
        r.goto_search.clear();
    }
}

/// The structure Go to opens on with none selected: the first it lists
/// (of the routes worked on).
pub(super) fn first_listed(r: &Ready) -> Option<String> {
    let rows = r.model.object_rows(crate::object_list::Kind::Structures);
    rows.iter().next().map(|x| x.key.clone())
}

/// When a tool window opens (Go to, Move, a deletion's confirmation): it
/// opens at the crosshair in first person (else at the mouse), and a
/// captured mouse is freed — a window needs the cursor.
pub(super) fn popups(ctx: &egui::Context, r: &mut Ready) {
    // A menu opened: what was going on stops, as with Escape — the mouse
    // is freed, a wire being strung and an alignment being laid out are
    // given up — so the menu's command works on the first click.
    let menu = egui::Popup::is_any_open(ctx);
    if menu && !r.menu_open {
        log::info!("a menu opened; mouse captured: {}", r.view3d.captured);
        if r.view3d.captured {
            crate::view3d::View3d::set_captured(&mut r.view3d.captured, ctx, false);
        }
        r.xsections.free_mouse(ctx);
        if !r.chain.is_empty() {
            r.cancel_string_wire();
        }
        if !r.new_alignment.is_empty() {
            r.cancel_new_alignment();
        }
    }
    r.menu_open = menu;
    if std::mem::take(&mut r.release_mouse) {
        if r.view3d.captured {
            log::info!("a page opened from the 3D view: the mouse is freed");
            crate::view3d::View3d::set_captured(&mut r.view3d.captured, ctx, false);
        }
        r.xsections.free_mouse(ctx);
    }
    r.popup_fresh = r.popup_opened == Some(ctx.cumulative_frame_nr());
    // In the frames after it opened, a tool window reaching past the bottom
    // or the right of the screen from where it was opened is moved back onto
    // it (2026-10-25: Apply was off the screen) — by its size in each of
    // these frames: egui draws a table's long texts too narrow, and so the
    // window too tall, before it knows the columns. Later it is moved when
    // it grows past the screen (a list opened in it, a calculation shown;
    // 2026-12-31: Apply was below the screen again). Dragged afterwards, it
    // may go anywhere.
    let opened = r
        .popup_opened
        .is_some_and(|opened| (1..=6).contains(&ctx.cumulative_frame_nr().saturating_sub(opened)));
    let screen = ctx.content_rect();
    r.popup_moved = None;
    for key in TOOL_WINDOWS {
        let id = egui::Id::new((key.to_owned(), r.popup_serial));
        let Some(rect) = ctx.memory(|m| m.area_rect(id)) else {
            continue;
        };
        let size = id.with("size");
        let before = ctx.data_mut(|d| {
            let before = d.get_temp::<egui::Vec2>(size);
            d.insert_temp(size, rect.size());
            before
        });
        let grew = before.is_some_and(|b| (rect.size() - b).max_elem() > 0.5);
        let from = if opened {
            r.popup_from + POPUP_BESIDE
        } else {
            rect.min
        };
        let past = (from + rect.size() - screen.max).max(egui::Vec2::ZERO);
        let at = (from - past).max(screen.min);
        let moved = (at - rect.min).length() > 0.5;
        if moved && (opened || (grew && past.max_elem() > 0.5)) {
            r.popup_at = at - POPUP_BESIDE;
            r.popup_moved = Some(key);
        }
    }
    let open = r.goto.is_some()
        || r.coord_dialog.is_some()
        || r.route_choice.is_some()
        || r.move_dialog.is_some()
        || r.station.is_some()
        || r.point_delete.is_some()
        || r.spread_delete.is_some()
        || r.confirm.is_some()
        || r.replace.is_some()
        || r.editor.is_some()
        || r.display_window.is_some()
        || r.lines_window.is_some()
        || r.link_window.is_some()
        || r.point_chooser.is_some();
    if open && !r.popup_open {
        let crosshair = r.view3d.rect.map(|x| x.center());
        let at = if r.view3d.captured {
            crosshair
        } else {
            ctx.pointer_latest_pos().or(crosshair)
        };
        // Kept on the screen (at least its top-left part).
        let screen = ctx.content_rect();
        let at = at.unwrap_or(egui::pos2(400.0, 200.0));
        r.popup_at = egui::pos2(
            at.x.clamp(screen.min.x, (screen.max.x - 320.0).max(screen.min.x)),
            at.y.clamp(screen.min.y, (screen.max.y - 240.0).max(screen.min.y)),
        );
        r.popup_from = r.popup_at;
        r.popup_serial += 1;
        r.popup_opened = Some(ctx.cumulative_frame_nr());
        r.popup_fresh = true;
        log::info!("a window opens at {:?}", r.popup_at);
        if r.view3d.captured {
            crate::view3d::View3d::set_captured(&mut r.view3d.captured, ctx, false);
        }
        r.xsections.free_mouse(ctx);
    }
    r.popup_open = open;
}

/// A 3D view (the main one or a cut's panel) holds the mouse.
fn mouse_held(r: &Ready) -> bool {
    r.view3d.captured || r.xsections.captured()
}

/// Frees the mouse held by the 3D view and by the cuts' panels.
fn free_mouse(ctx: &egui::Context, r: &mut Ready) {
    if r.view3d.captured {
        crate::view3d::View3d::set_captured(&mut r.view3d.captured, ctx, false);
    }
    r.xsections.free_mouse(ctx);
}

/// Escape while a 3D view holds the mouse only frees it: taken when the
/// frame begins, before a window, a tool's step or the tool held sees it;
/// a second Escape does what it does without the mouse held (decided
/// 2026-12-15: a window opened in first person was closed by the Escape
/// that freed the mouse to click it).
pub(super) fn escape_frees_mouse(ctx: &egui::Context, r: &mut Ready) {
    if mouse_held(r) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        log::info!("Escape: the mouse is freed, nothing else");
        free_mouse(ctx, r);
    }
}

/// What is drawn over the 3D view without asking anything, also while
/// the mouse is held: the hotbar, the panel of Follow and snap (shown
/// while the tool is held: scrolling the hotbar past it in first person
/// keeps the mouse).
pub(super) fn passive_layers() -> [egui::Id; 4] {
    [
        egui::Id::new(crate::tools::HOTBAR),
        super::click_ground::said_id(),
        crate::follow::window_id(),
        crate::dockable::docked_id(crate::dockable::Panel::Follow),
    ]
}

/// At the end of the frame, every window drawn: a window that opened in
/// it while a 3D view holds the mouse frees the mouse, so that its
/// buttons can be clicked at once — whichever window it is
/// ([`crate::view3d::View3d::window_opened`]; decided 2026-12-15).
pub(super) fn free_mouse_for_new_window(ctx: &egui::Context, r: &mut Ready) {
    if !mouse_held(r) {
        return;
    }
    if let Some(layer) = crate::view3d::View3d::window_opened(ctx, &passive_layers()) {
        log::info!("a window opened ({:?}): the mouse is freed", layer.id);
        free_mouse(ctx, r);
    }
}

/// The keys of the tool windows ([`tool_window`]).
const TOOL_WINDOWS: [&str; 13] = [
    "xsection",
    "link",
    "move",
    "goto",
    "confirm",
    "display-cases",
    "editor",
    "point-delete",
    "spread-delete",
    "station",
    "sag-limits",
    "coordinates",
    "alignment-route",
];

#[cfg(test)]
#[test]
fn every_tool_window_is_named_once() {
    let once: std::collections::BTreeSet<_> = TOOL_WINDOWS.into_iter().collect();
    assert_eq!(once.len(), TOOL_WINDOWS.len());
}

/// How far beside the click a tool window opens.
const POPUP_BESIDE: egui::Vec2 = egui::vec2(16.0, 16.0);

/// A tool window: opens next to [`Ready::popup_at`] (again each time it
/// opens, whatever a window of its id was in an earlier run: window
/// places are remembered between runs), can be dragged anywhere, also
/// partly off the screen.
pub(super) fn tool_window(
    r: &Ready,
    key: &str,
    title: impl Into<egui::WidgetText>,
) -> egui::Window<'static> {
    let at = r.popup_at + POPUP_BESIDE;
    let w = egui::Window::new(title).id(egui::Id::new((key.to_owned(), r.popup_serial)));
    // Fixed in the frame it opens: egui (0.36) puts a movable window back
    // where it was remembered, over `current_pos`.
    let w = if r.popup_fresh || r.popup_moved == Some(key) {
        w.fixed_pos(at)
    } else {
        w.default_pos(at)
    };
    w.collapsible(false).resizable(false).constrain(false)
}

/// The Cross-section window: Open cut (or Enter) opens a cut in a tab of
/// its own, Escape closes. A structure clicked in a view while it is open
/// is taken.
pub(super) fn cut_window(ctx: &egui::Context, r: &mut Ready) {
    let Some(mut d) = r.xsections.dialog.take() else {
        return;
    };
    d.follow(&r.selection);
    let views = r.model.alignment_views();
    let mut out = crate::xsection::DialogOut::None;
    tool_window(r, "xsection", "Cross-section").show(ctx, |ui| {
        out = crate::xsection::dialog_ui(ui, &mut d, &r.model, &views);
    });
    if out == crate::xsection::DialogOut::None && !ctx.text_edit_focused() {
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            out = crate::xsection::DialogOut::Open;
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            out = crate::xsection::DialogOut::Close;
        }
    }
    match out {
        crate::xsection::DialogOut::Open => match d.spec(&views) {
            Some(spec) => r.open_cut(spec),
            None => r.xsections.dialog = Some(d),
        },
        crate::xsection::DialogOut::Close => {}
        crate::xsection::DialogOut::None => r.xsections.dialog = Some(d),
    }
}

/// The Go to window: a search (a structure's number, type or route; the
/// keyboard is in it when the window opens), the list of what matches,
/// those of the routes worked on first ([`crate::object_list`]); Enter
/// goes to the structure chosen (the one whose number is typed, else the
/// first match), Escape closes.
pub(super) fn goto_window(ctx: &egui::Context, r: &mut Ready) {
    use crate::object_list;
    let Some(mut chosen) = r.goto.clone() else {
        return;
    };
    let mut search = std::mem::take(&mut r.goto_search);
    let mut go = false;
    let mut close = false;
    let rows = r.model.object_rows(object_list::Kind::Structures);
    let show_routes = r.model.line.routes.len() > 1;
    let id = egui::Id::new(("goto-list", r.popup_serial));
    let mut found = object_list::shown_kept(ctx, id, &rows, &search);
    tool_window(r, "goto", "Go to structure").show(ctx, |ui| {
        ui.set_max_width(340.0);
        object_list::keep(ui, id);
        crate::tool_ui::intro_of(
            ui,
            "Type a structure's number (or part of it), its type or its route, or choose it in \
             the list: the views turn to it and it is selected.",
            "G opens this window too; Enter goes to the structure chosen (the one whose number \
             you typed, else the first match), so does a double-click in the list. The routes \
             worked on (Versions › Working on…) come first; the rest of the line is under Other \
             routes, closed at first. The search finds both. The list shows each structure with \
             its type, and its routes where they are not clear.",
            crate::tools::Tool::GoTo,
        );
        let field = ui.add(
            egui::TextEdit::singleline(&mut search)
                .hint_text(if show_routes {
                    "search: number, type or route"
                } else {
                    "search: number or type"
                })
                .desired_width(f32::INFINITY),
        );
        // The keyboard is in the search when the window opens, and while
        // nothing else has it.
        ohl_ui::tool_window::first_field(ui, &field);
        if ctx.memory(|m| m.focused().is_none()) {
            field.request_focus();
        }
        if field.changed() {
            found = object_list::shown_kept(ctx, id, &rows, &search);
            if let Some(k) = found.best {
                chosen = rows.row(k).key.clone();
            }
        }
        let none = found.searching && found.found.is_empty();
        if none {
            crate::menu::error_label(ui, format!("No structure matches \"{}\"", search.trim()));
        } else if found.searching {
            let (n, on) = (found.found.len(), found.found_worked);
            ui.label(
                egui::RichText::new(if rows.has_others() {
                    format!("{n} structure(s) match, {on} on the routes worked on")
                } else {
                    format!("{n} structure(s) match")
                })
                .small()
                .weak(),
            );
        }
        let how = object_list::Choose {
            current: Some(&chosen),
            note: "Not on the routes worked on: Go to turns the views to it all the same; its \
                   wires are drawn from their stringing data, not calculated (not at all with \
                   Hide the other routes).",
            ..Default::default()
        };
        let picked = object_list::choose(ui, id, &rows, &search, how, 260.0);
        if let Some(p) = picked {
            go |= p.double;
            chosen = p.key;
        }
        if !none {
            let side = rows.find(&chosen).map_or("", |x| x.side.as_str());
            ui.label(if show_routes && !side.is_empty() {
                format!("To {chosen}, {side}")
            } else {
                format!("To {chosen}")
            });
        }
        match crate::tool_ui::buttons(ui, "Go", !none, None, crate::tool_ui::Keys::Both) {
            Some(crate::tool_ui::Pressed::Action) => go = true,
            Some(crate::tool_ui::Pressed::Cancel) => close = true,
            None => {}
        }
    });
    let none = found.searching && found.found.is_empty();
    go |= ctx.input(|i| i.key_pressed(egui::Key::Enter));
    go &= !none;
    close |= ctx.input(|i| i.key_pressed(egui::Key::Escape));
    r.goto_search = search;
    if go {
        r.go_to_structure(&chosen);
        r.goto = None;
    } else if close {
        r.goto = None;
    } else {
        r.goto = Some(chosen);
    }
}

/// Shortcuts (not while typing in a text field): ⌘Z undo, Shift+⌘Z redo,
/// Delete or Backspace deletes what is selected (all of it), Escape clears
/// the selection when nothing else takes it, M holds the Move
/// tool, E opens the inventory, 1–9 choose a hotbar slot; the wheel scrolls
/// the hotbar while the mouse is captured.
pub(super) fn edit_keys(ctx: &egui::Context, r: &mut Ready) {
    use crate::tools::Tool;
    // The wire being strung: Enter ends it, Backspace takes the last point
    // back. Escape (mouse captured or not, a field focused) cancels it: the
    // points go; the tool stays held and the view keeps the mouse (the key
    // is taken: a second Escape frees the mouse). (The section window
    // opened by Enter: [`editor_window`].)
    // A handle being dragged in the 3D view: Escape gives the drag up.
    let cut_drag = r
        .xsections
        .views
        .values()
        .any(|v| v.view.handles.drag.is_some());
    if (r.view3d.handles.drag.is_some() || cut_drag)
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        r.view3d.handles.cancel();
        for v in r.xsections.views.values_mut() {
            v.view.handles.cancel();
        }
        r.status = Some(("drag cancelled: nothing changed".into(), false));
    }
    // (The alignment tools' windows take Enter and Escape themselves.)
    let windows = r.editor.is_some()
        || r.goto.is_some()
        || r.move_dialog.is_some()
        || r.coord_dialog.is_some()
        || r.route_choice.is_some();
    if !r.chain.is_empty()
        && !windows
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        r.cancel_string_wire();
    }
    // A jumper being laid out (Add jumper): Escape gives it up.
    if (r.jumper_from.is_some() || r.jumper_tap.is_some())
        && !windows
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        r.jumper_from = None;
        r.jumper_tap = None;
        r.jumper_via.clear();
        r.status = Some(("Add jumper: cancelled".into(), false));
    }
    // The jumper being laid out: Backspace takes the last click back.
    if (r.jumper_from.is_some() || r.jumper_tap.is_some())
        && !windows
        && !ctx.text_edit_focused()
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace))
    {
        r.jumper_back();
    }
    // An attachment point chosen with the Link (or Move attachment point)
    // tool: Escape gives it up.
    if r.link_from.is_some()
        && !windows
        && r.link_window.is_none()
        && r.point_chooser.is_none()
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        r.link_from = None;
        r.status = Some(("Link: cancelled".into(), false));
    }
    // A spacer being laid out (Add string): Escape gives it up.
    if r.spacer_from.is_some()
        && !windows
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        r.spacer_from = None;
        r.status = Some(("Add spacer: cancelled".into(), false));
    }
    // A new alignment being laid out: the same keys.
    if !r.new_alignment.is_empty() && !windows {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            r.cancel_new_alignment();
        } else if !ctx.text_edit_focused() {
            let (enter, back) = ctx.input_mut(|i| {
                use egui::{Key, Modifiers};
                (
                    i.consume_key(Modifiers::NONE, Key::Enter),
                    i.consume_key(Modifiers::NONE, Key::Backspace),
                )
            });
            if enter && r.reroute {
                r.finish_reroute(None);
            } else if enter {
                r.finish_new_alignment();
            } else if back {
                r.new_alignment.pop();
                if r.new_alignment.is_empty() {
                    r.reroute = false;
                }
                r.alignment_drafted(None);
            }
        }
    }
    if !r.chain.is_empty() && !ctx.text_edit_focused() && !windows {
        let (enter, back) = ctx.input_mut(|i| {
            use egui::{Key, Modifiers};
            (
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Backspace),
            )
        });
        if enter {
            r.finish_chain();
        } else if back {
            r.chain.pop();
            r.update_draft();
        }
    }
    if !ctx.text_edit_focused() {
        // The corners of a LiDAR area being clicked: Backspace takes one
        // back ([`crate::lidar_window::frame`]), it deletes nothing.
        let lidar_corners = r
            .lidar_window
            .as_ref()
            .is_some_and(|w| w.drawing.is_some() && !w.corners.is_empty());
        // Redo first: Shift+⌘Z also matches ⌘Z when shift is ignored.
        let (save, redo, undo, delete, move_key, inventory, slot) = ctx.input_mut(|i| {
            use egui::{Key, Modifiers};
            let save = i.consume_key(Modifiers::COMMAND, Key::S);
            let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
            let undo = !redo && i.consume_key(Modifiers::COMMAND, Key::Z);
            let digits = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ];
            (
                save,
                redo,
                undo,
                i.consume_key(Modifiers::NONE, Key::Delete)
                    || (!lidar_corners && i.consume_key(Modifiers::NONE, Key::Backspace)),
                i.consume_key(Modifiers::NONE, Key::M),
                i.consume_key(Modifiers::NONE, Key::E),
                digits
                    .iter()
                    .position(|k| i.consume_key(Modifiers::NONE, *k)),
            )
        });
        let editable = r.model.can_edit().is_ok();
        if save {
            r.save_all();
        }
        // (A viewer's undo: their own notes and kept measurements.)
        if undo && r.model.may_undo() {
            r.perform(crate::edit::Action::Undo);
        }
        if redo && r.model.may_undo() {
            r.perform(crate::edit::Action::Redo);
        }
        if move_key {
            r.hotbar.hold(Tool::Move);
        }
        if r.inventory && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            r.inventory = false;
        }
        if inventory {
            r.inventory = !r.inventory;
            if r.inventory && r.view3d.captured {
                crate::view3d::View3d::set_captured(&mut r.view3d.captured, ctx, false);
            }
            if r.inventory {
                r.xsections.free_mouse(ctx);
            }
        }
        if let Some(k) = slot {
            r.hotbar.active = k;
        }
        // Over the Sheet preview's sheet, the annotation selected there.
        if delete && !r.drawings.annotate.delete_key() && editable {
            r.delete_selected();
        }
        // Nothing else took Escape: the selection goes (all of it; the
        // mouse held by the 3D view is freed first).
        let busy = windows
            || r.view3d.captured
            || r.inventory
            || r.hotbar.tool() != Tool::Select
            || r.context_menu.is_some()
            || r.coord_dialog.is_some()
            || r.route_choice.is_some()
            || r.point_delete.is_some()
            || r.spread_delete.is_some()
            || r.confirm.is_some()
            || r.replace.is_some()
            || r.display_window.is_some()
            || r.lines_window.is_some()
            || r.working_on.is_some()
            || r.model.route_asked.is_some()
            || !r.chain.is_empty()
            || !r.new_alignment.is_empty()
            || r.jumper_from.is_some()
            || r.jumper_tap.is_some()
            || r.link_from.is_some()
            || r.link_window.is_some()
            || r.point_chooser.is_some()
            || r.spacer_from.is_some()
            || r.drawings.annotate.takes_escape();
        if (r.selection != Selection::None || !r.model.selected_also.is_empty())
            && !busy
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            r.select(Selection::None);
        }
    }
    // Captured mouse: the wheel (without Ctrl) scrolls the hotbar, wheel
    // down to the next slot.
    if r.view3d.captured {
        let (lines, points, now) = ctx.input(|i| {
            let (mut lines, mut points) = (0.0f32, 0.0f32);
            for e in &i.events {
                if let egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } = e
                    && !modifiers.ctrl
                {
                    log::debug!("hotbar wheel: {unit:?} {delta:?}");
                    match unit {
                        egui::MouseWheelUnit::Point => points += delta.y,
                        _ => lines += delta.y.signum(),
                    }
                }
            }
            (lines, points, i.time)
        });
        if let Some(step) = r.wheel.step(lines, points, now) {
            r.hotbar.scroll(step);
        }
    }
}

/// The first steps window's section of the manual.
pub const FIRST_STEPS_HELP: (&str, &str) =
    ("user-guide/project-windows", "new-project-first-steps");

/// The Controls windows' section of the manual.
pub const CONTROLS_HELP: (&str, &str) = ("user-guide/desktop-app", "the-controls-windows");

/// The tool windows: hotbar, inventory, Go to, Move structure, the
/// editor, the confirmation of a deletion.
/// A new project's first steps: 1. its route, 2. its alignment (the New
/// alignment tool held, with a hint).
pub(super) fn first_steps_window(ctx: &egui::Context, r: &mut Ready) {
    let Some((name, description)) = &mut r.first_steps else {
        return;
    };
    let mut create = false;
    let mut later = false;
    crate::menu::window("New project: first steps")
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            crate::help::guide_button(ui, "New project: first steps", FIRST_STEPS_HELP);
            ui.label(egui::RichText::new("1. The route").strong());
            ui.label(
                egui::RichText::new(
                    "A route is the path of the line: it is made of alignments, and the \
                     structures, wires and checks belong to it. Name it:",
                )
                .small(),
            );
            egui::Grid::new("first-route")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label("name");
                    ui.add(egui::TextEdit::singleline(name).desired_width(200.0));
                    ui.end_row();
                    ui.label("description");
                    ui.add(
                        egui::TextEdit::singleline(description)
                            .desired_width(200.0)
                            .hint_text("what it is (free text)"),
                    );
                    ui.end_row();
                });
            ui.label(egui::RichText::new("2. Its alignment").strong());
            ui.label(
                egui::RichText::new(
                    "Then draw its alignment: the New alignment tool is held — click its \
                     points in order on the ground and type each one's E and N, Enter to make \
                     it.",
                )
                .small(),
            );
            ui.horizontal(|ui| {
                create = ui
                    .add_enabled(
                        !name.trim().is_empty(),
                        egui::Button::new("Create the route"),
                    )
                    .clicked();
                later = ui.button("Later").clicked();
            });
        });
    if later {
        r.first_steps = None;
    }
    if create && let Some((name, description)) = r.first_steps.clone() {
        let stored = r.model.stored_line().unwrap_or(&r.model.line).clone();
        match crate::editors::new_route(&stored, &name, &name) {
            Ok((what, mut command)) => {
                if let ohl_session::Command::Put { value, .. } = &mut command {
                    value["description"] = description.trim().into();
                }
                if r.perform(crate::edit::Action::Command { what, command }) {
                    r.first_steps = None;
                    r.hotbar.hold(crate::tools::Tool::NewAlignment);
                    r.status = Some((
                        format!(
                            "Route {} made. Step 2, its alignment: click its points in \
                             order, Enter to make it",
                            name.trim()
                        ),
                        false,
                    ));
                }
            }
            Err(e) => r.status = Some((e, true)),
        }
    }
}

/// The alignment tools' windows: a point's coordinates, a new alignment's
/// routes.
pub(super) fn alignment_windows(ctx: &egui::Context, r: &mut Ready) {
    r.coordinates_height(ctx);
    let title = r.coord_dialog.as_ref().map_or("", |d| d.title());
    let window = tool_window(r, "coordinates", title);
    if let Some(d) = &mut r.coord_dialog
        && let Some(done) = d.ui(ctx, window)
    {
        let (purpose, connect, structure) = (d.purpose, d.connect, d.structure.clone());
        r.coord_dialog = None;
        if let Ok(p) = done {
            let point = ohl_line::AlignmentPoint {
                structure,
                ..ohl_line::AlignmentPoint::free("", p)
            };
            if purpose == crate::alignment_tools::CoordFor::AddAlignment && !connect {
                r.add_free_point(point);
            } else {
                r.place_alignment_point(purpose, point, "the coordinates given");
            }
        }
    }
    // (The line read where it is: not copied while the window is open.)
    let stored = r.model.stored_line().unwrap_or(&r.model.line);
    let window = tool_window(r, "alignment-route", "New alignment: its route");
    if let Some(c) = &mut r.route_choice
        && let Some(action) = c.ui(ctx, window, stored, &r.model)
    {
        use crate::alignment_tools::RouteChoiceAction;
        match action {
            RouteChoiceAction::Make { route, new } => r.make_new_alignment(route, new),
            RouteChoiceAction::Back => {
                if let Some(c) = r.route_choice.take() {
                    r.new_alignment = c.points;
                    r.alignment_drafted(None);
                }
            }
        }
    }
}

/// The pylon builder.
pub(super) fn pylon_windows(ctx: &egui::Context, r: &mut Ready) {
    if let Some(mut b) = r.pylon_builder.take() {
        let mut open = true;
        if let Some(crate::pylon_builder::BuilderAction::Save {
            id,
            text,
            replace,
            notes,
        }) = b.ui(ctx, &r.model, &mut open)
        {
            let again = replace.is_some();
            b.message = Some(match r.save_built_type(&id, &text, replace) {
                Ok(p) => {
                    // Built again: the structures of that type follow.
                    if again {
                        r.refresh_views();
                    }
                    b.rebuild = Some(id.clone());
                    let mut m = format!("structure type {id} written: {}", p.display());
                    if !notes.is_empty() {
                        m.push_str("\nKept, to look at:");
                        for n in &notes {
                            m.push_str(&format!("\n- {n}"));
                        }
                    }
                    (m, !notes.is_empty())
                }
                Err(e) => (e, true),
            });
        }
        if open {
            r.pylon_builder = Some(b);
        }
    }
}

/// The measuring tools each frame: the point a view found under the
/// cursor measured live, Escape starting again, the picks given up when
/// another tool is taken, the panel.
fn measuring_frame(ctx: &egui::Context, r: &mut Ready) {
    let hover = r.measure_hover.take();
    match r.hotbar.tool().measure() {
        Some(kind) => {
            // (Only with picks to give up: else Escape frees the mouse.)
            if !r.measuring.picks.is_empty()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                r.measuring.cancel();
            }
            let case_name = r
                .model
                .cases
                .get(r.case)
                .map_or(String::new(), |c| c.case.name.clone());
            let pick = hover.and_then(|u| crate::measure::resolve(&r.model, r.case, &u));
            r.measuring.hover(&r.model, kind, &case_name, pick);
        }
        None if r.hotbar.tool() == crate::tools::Tool::Follow => {
            let case_name = r
                .model
                .cases
                .get(r.case)
                .map_or(String::new(), |c| c.case.name.clone());
            let typing = ctx.egui_wants_keyboard_input();
            if r.measuring.follow.subject.is_some()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                r.measuring.follow.subject = None;
                r.measuring.follow.live = None;
            }
            // (The alignments borrowed, not copied every frame.)
            let m = &mut r.measuring;
            m.lines.update(&r.model);
            m.follow
                .hover(&r.model, r.case, &m.lines, &case_name, hover.as_ref(), ctx);
            if !typing && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::N)) {
                m.follow.closest(&r.model, r.case, &m.lines, &case_name);
                m.follow.pinned = m.follow.live.is_some();
            }
            // What the views draw: the object's point and the measured line.
            r.measuring.picks.clear();
            r.measuring.live = r.measuring.follow.live.clone();
            r.measuring.hover = r
                .measuring
                .follow
                .live
                .as_ref()
                .and_then(|m| m.picks.first().cloned());
            r.measuring.kind = None;
            r.measuring.follow.panel(ctx, &r.model);
            if std::mem::take(&mut r.measuring.follow.closed) {
                r.hotbar.hold(crate::tools::Tool::Select);
            }
        }
        None => {
            if r.measuring.kind.is_some() || r.measuring.live.is_some() {
                r.measuring.cancel();
                r.measuring.kind = None;
            }
        }
    }
    r.measuring.refresh_kept(
        &r.model,
        r.case,
        crate::measure::Others::of(&r.model.section_display),
    );
    // The Measurements panel or a note's window just opened (a measuring
    // tool's click in first person): the mouse is freed to use it.
    let opened = (r.measuring.open && !r.measuring.was_open) || r.measuring.note_opened;
    if opened {
        r.release_mouse = true;
        r.measuring.note_opened = false;
    }
    r.measuring.was_open = r.measuring.open;
    let user = r.model.user_name();
    // The time a kept one is stamped with (asked only while it can be
    // kept).
    let time = if r.measuring.open || r.measuring.note.is_some() {
        r.model
            .session()
            .and_then(|s| s.now().ok())
            .unwrap_or_default()
    } else {
        String::new()
    };
    let before = r.model.section_display.clone();
    r.measuring
        .window(ctx, &mut r.model.section_display, &user, &|| time.clone());
    if r.model.section_display != before {
        r.refresh_views();
        // Others' shown or hidden: drawn from this frame.
        r.measuring.refresh_kept(
            &r.model,
            r.case,
            crate::measure::Others::of(&r.model.section_display),
        );
    }
    // Kept and deleted: one command each (undo as any edit).
    let actions = std::mem::take(&mut r.measuring.actions);
    if !actions.is_empty() {
        for (what, command) in actions {
            r.perform(crate::edit::Action::Command { what, command });
        }
        r.measuring.refresh_kept(
            &r.model,
            r.case,
            crate::measure::Others::of(&r.model.section_display),
        );
    }
}

pub(super) fn tool_windows(
    ctx: &egui::Context,
    r: &mut Ready,
    rs: Option<&eframe::egui_wgpu::RenderState>,
) {
    // The first structures of an empty line: the plan fits them.
    let on_line = !r.model.line.structures.is_empty();
    if on_line && !r.plan_on_line {
        r.plan.refit();
    }
    r.plan_on_line = on_line;
    // At the bottom of the 3D view, only while it is shown (and while the
    // inventory arranges it).
    let shown = r.view3d.drawn;
    r.view3d.drawn = false;
    r.plan.drawn = None;
    // Else at the bottom of a cut's panel shown.
    let mut cut_rect = None;
    for v in r.xsections.views.values_mut() {
        if std::mem::take(&mut v.view.drawn) && cut_rect.is_none() {
            cut_rect = v.view.rect;
        }
    }
    if shown || cut_rect.is_some() || r.inventory {
        let at = match (shown, r.view3d.rect, cut_rect) {
            (true, Some(v), _) => v.center_bottom(),
            (false, _, Some(c)) => c.center_bottom(),
            _ => ctx.content_rect().center_bottom(),
        };
        // Look down (Edit LiDAR points): asked, never done by the tool.
        let typed = r.coord_dialog.is_none() && r.types_points();
        match crate::tools::hotbar_ui(ctx, &mut r.hotbar, at, r.inventory, shown, typed) {
            Some(crate::tools::HintAsked::LookDown) => {
                if let Some(c) = &mut r.view3d.camera {
                    c.pitch = crate::lidar_window::STRAIGHT_DOWN;
                }
            }
            Some(crate::tools::HintAsked::TypeCoordinates) => r.type_coordinates(),
            None => {}
        }
    }
    crate::tools::inventory_ui(ctx, &mut r.inventory, &mut r.hotbar);
    let part = crate::perf::span("tool windows: editors and tools");
    goto_window(ctx, r);
    cut_window(ctx, r);
    move_window(ctx, r);
    point_delete_window(ctx, r);
    spread_delete_window(ctx, r);
    first_steps_window(ctx, r);
    alignment_windows(ctx, r);
    crate::replace::window(ctx, r, rs);
    link_windows::link_windows(ctx, r);
    // An editor open when the frame began takes Escape before the LiDAR
    // editing window ([`crate::lidar_window::frame`]).
    let editor_open = r.editor.is_some();
    editor_window(ctx, r, rs);
    sag_limits_window(ctx, r);
    rule_file_question(ctx, r);
    crate::cloud_watch::lost_files_window(ctx, r);
    // The jumper being laid out drawn as String wire's points, the On span
    // window's places where they go: drawn again when they changed (a
    // click, a key, a value typed, a window opened or closed).
    if r.sync_jumper_draft() | r.sync_on_span_ghost() {
        ctx.request_repaint();
    }
    r.string_library_frame(ctx);
    drop(part);
    {
        let _s = crate::perf::span("tool windows: the LiDAR ground");
        crate::lidar_edit::frame(ctx, r, editor_open);
        r.surfaces.look_at_ground(&mut r.model);
    }
    let part = crate::perf::span("tool windows: display, survey, drawings, plans");
    display_window(ctx, r);
    angles_window(ctx, r);
    survey_window(ctx, r);
    survey_io_windows(ctx, r);
    r.drawings.show(ctx, &mut r.model, r.case);
    // The sheet annotations placed, moved, changed or deleted: one
    // command each (undo as any edit).
    for (what, command) in std::mem::take(&mut r.drawings.annotate.actions) {
        r.perform(crate::edit::Action::Command { what, command });
    }
    // Each plan window apart, keeping its own template in the project
    // (and the phase plan its groups; decided 2026-11-08).
    r.plans.set.others = r.plans.sheets();
    let plugins = r.drawings.settings().plugin_templates.clone();
    let start = r.drawings.settings().sheet.template.clone();
    for w in r.plans.all() {
        w.keep(&mut r.model, ctx, &start);
        let answered = crate::sheet_ui::taken_ui(ctx, &mut w.template_taken);
        if let Some(a) = answered.or(w.action.take()) {
            let template = &mut w.sheet.template;
            match crate::sheet_ui::template_action(&mut r.model, template, &plugins, a) {
                Ok(taken) => w.template_taken = taken,
                Err(e) => w.error = Some(e),
            }
        }
        if w.open {
            let mut wanted = w.wanted(&r.model, r.case, r.drawings.settings());
            wanted.extend(crate::drawings::shown_cases(&r.model, r.case));
            // (The whole line, whatever the routes worked on.)
            r.model.want_whole(wanted, ctx);
        }
        w.ui(ctx, &r.model, r.case, r.drawings.settings());
    }
    drop(part);
    let part = crate::perf::span("tool windows: stations, measures, settings");
    super::click_ground::waiting_frame(ctx, r);
    super::station::station_frame(ctx, r);
    measuring_frame(ctx, r);
    if let Some((path, text)) = r.case_groups.ui(ctx, &r.model)
        && r.write_table_file(&path, &text)
    {
        r.status = Some(("weather case groups saved".into(), false));
    }
    if let Some(s) = r.case_groups.said.take() {
        r.status = Some(s);
    }
    if std::mem::take(&mut r.model.drawings_setting_changed) {
        r.drawings.load(&r.model);
    }
    r.drawings.save(&mut r.model, ctx);
    controls_window(ctx, r);
    creep_stretch_window(ctx, r);
    crate::structure_groups::window(ctx, r);
    crate::merge_cases::window(ctx, r);
    bimetallic_window(ctx, r);
    crate::route_parameters::window(ctx, r);
    solver_window(ctx, r);
    circuit_join_window(ctx, r);
    if let Some(remote) = r.model.remote.as_mut()
        && let Some(note) = crate::network_window::working_set_window(ctx, remote)
    {
        r.status = Some(note);
    }
    drop(part);
    let _part = crate::perf::span("tool windows: backgrounds, working on, checks' windows");
    defaults_window(ctx, r);
    crs_windows(ctx, r);
    if let Some(changed) = r.backgrounds.show(ctx, &r.model) {
        crate::backgrounds::reload(r, changed);
    }
    if crate::height_model::window(ctx, &mut r.height, &r.model) {
        crate::backgrounds::reload(
            r,
            Some(crate::backgrounds::Shown {
                layer: crate::scene::Layer::HeightModel,
                key: crate::height_model::PLAN_KEY.into(),
            }),
        );
        r.model
            .hidden_backgrounds
            .remove(crate::height_model::VIEW3D_KEY);
    }
    crate::height_model::remove_window(ctx, r);
    // (Before the windows it opens: Escape closes those first.)
    crate::working_on::window(ctx, r);
    crate::working_on::question(ctx, r);
    crate::project_lines::window(ctx, r);
    crate::working_tree::window(ctx, r);
    crate::offline_copy::window(ctx, r);
    crate::network_offline::window(ctx, r);
    // The Clearance page checks against the checks' ground: read when it
    // is not (once per surface; decided 2026-12-07).
    if r.thermal.open && r.thermal.page == crate::thermal::Page::Clearance {
        if r.model.ground_for_checks().is_some() {
            r.thermal.ground_read = None;
        } else if r.thermal.ground_read != r.model.check_surface {
            r.model.ensure_check_ground();
            r.thermal.ground_read.clone_from(&r.model.check_surface);
        }
    }
    let out = crate::thermal::window(
        ctx,
        &mut r.thermal,
        &r.model,
        r.clearances.rules.as_ref(),
        &r.clearances.check,
    );
    if let Some(spans) = out.go {
        r.go_to_all(spans);
    }
    // The clearances the Clearance page found, drawn while it is open (as
    // the other checks' marks), off once it is closed.
    if let Some(marks) = out.marks {
        use crate::app::MarksFrom;
        use crate::scene::Layer;
        if marks.is_empty() {
            if r.marks_from == MarksFrom::Thermal {
                r.plan.marks.clear();
                r.view3d.marks.clear();
                r.profile.marks.clear();
                r.view3d.dirty.insert(Layer::Clearances);
            }
        } else {
            r.marks_from = MarksFrom::Thermal;
            r.plan.marks = marks.iter().map(|m| m.0).collect();
            r.profile.marks.clone_from(&marks);
            r.view3d.marks = marks;
            r.view3d.dirty.insert(Layer::Clearances);
        }
    }
    if let Some(go) = r.bom.show(ctx, &r.model) {
        r.go_to_all(go);
    }
    if let Some(go) = r.parts.show(ctx, &r.model) {
        r.go_to_all(go);
    }
    if let Some((what, command)) = r.staking.show(ctx, &r.model) {
        // "Apply the extension chosen" (O30.4 (b), decided 2026-12-13): one
        // undoable edit, the structure checks then run again (said).
        let applied = r.perform(crate::edit::Action::Command {
            what: what.clone(),
            command,
        });
        let outcome = if applied {
            Ok(what)
        } else {
            Err(r
                .status
                .as_ref()
                .map_or_else(|| "the edit was refused".to_owned(), |s| s.0.clone()))
        };
        r.staking.applied(outcome);
    }
    r.spot.show(ctx, &r.model);
    r.stringing_chart.ui(ctx, &r.model);
    r.clipping_offsets.ui(ctx, &r.model);
    if r.reports.open {
        // The clearance checks' last runs (the clearance report's).
        let vertical = r.vertical_clearances.out_of_date(&r.model);
        let radial = r.radial_clearances.out_of_date(&r.model);
        let internal = r.internal_clearances.out_of_date(&r.model);
        let galloping_stale = r.galloping.out_of_date(&r.model);
        let limits_stale =
            (r.thermal).out_of_date_of(&r.model, crate::thermal::ClearanceMode::Limit);
        let vegetation_stale = r.vegetation.out_of_date(&r.model);
        let cases_stale = r.line_cases.out_of_date(&r.model);
        let usage_stale = [
            r.wire_tensions.out_of_date(&r.model),
            r.string_checks.out_of_date(&r.model),
            r.loads.out_of_date(&r.model),
        ];
        let wires_stale = r.clearances.stale.then_some("the model or the case shown");
        let checks = crate::reports::Checks {
            runs: crate::reports::Runs {
                vertical: r.vertical_clearances.runs(),
                radial: r.radial_clearances.runs(),
                wires: r.clearances.generation,
                internal: r.internal_clearances.job.generation,
                galloping: r.galloping.job.generation,
                limits: r.thermal.limit_runs(),
                vegetation: crate::reports::VegetationRun::count(&r.vegetation),
                design_code: r.line_cases.runs(),
                usage: [
                    r.wire_tensions.job.generation,
                    r.string_checks.job.generation,
                    r.loads.runs(),
                ],
            },
            usage: crate::reports::UsageRuns {
                wires: (r.wire_tensions.job.result.as_ref())
                    .map(|x| (x, usage_stale[0].as_deref())),
                strings: (r.string_checks.job.result.as_ref())
                    .map(|x| (x, usage_stale[1].as_deref())),
                structures: r.loads.last_run().map(|x| (x, usage_stale[2].as_deref())),
            },
            design_code: r.line_cases.report(cases_stale.as_deref()),
            wires: r.clearances.report.as_ref().map(|x| (x, wires_stale)),
            galloping: (r.galloping.job.result.as_ref()).map(|x| (x, galloping_stale.as_deref())),
            limits: (r.thermal.limits_run()).map(|x| (x, limits_stale.as_deref())),
            vegetation: crate::reports::VegetationRun::of(&r.vegetation)
                .map(|x| (x, vegetation_stale.as_deref())),
            internal: r
                .internal_clearances
                .job
                .result
                .as_ref()
                .map(|x| (x, internal.as_deref())),
            vertical: r
                .vertical_clearances
                .report
                .as_ref()
                .map(|x| (x, vertical.as_deref())),
            radial: r
                .radial_clearances
                .report
                .as_ref()
                .map(|x| (x, radial.as_deref())),
        };
        r.reports.ui(ctx, &r.model, &checks);
    }
    if let Some(text) = r.reports.notes.asked.take() {
        r.status = Some(match crate::reports::notes::keep(&mut r.model, &text) {
            Ok(()) => {
                r.reports.notes.done(&r.model);
                ("The project's notes kept in the project".to_owned(), false)
            }
            Err(e) => (format!("The project's notes: {e}"), true),
        });
    }
    string_builder_window(ctx, r);
    pylon_windows(ctx, r);
    let Some((impacts, confirmed)) = r.confirm.clone() else {
        return;
    };
    let several = match &confirmed {
        crate::edit::Action::Command { command, .. } => crate::edit::deletions(command),
        _ => 1,
    };
    let title = match &impacts[..] {
        [one] if several < 2 => format!("Delete {}?", one.what()),
        _ => format!("Delete {several} objects?"),
    };
    let mut decision: Option<bool> = None;
    tool_window(r, "confirm", title).show(ctx, |ui| {
        crate::tool_ui::intro_of(
            ui,
            "Deleting it also deletes or changes what is listed below. Check the list, then \
             Delete all or Cancel.",
            "What depends on it cannot stay without it (a section without its strings, a \
             jumper without its section ends…), so it goes in the same step. It is one \
             change of the project: Edit › Undo (⌘Z) brings everything back.",
            crate::tools::Tool::Delete,
        );
        ui.label(egui::RichText::new("This also deletes or changes:").strong());
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for impact in &impacts {
                    if several > 1 {
                        ui.label(egui::RichText::new(format!("With {}:", impact.what())).strong());
                    }
                    for (title, items) in impact.groups() {
                        if items.is_empty() {
                            continue;
                        }
                        let title = format!("{title} ({})", items.len());
                        ui.label(egui::RichText::new(title).strong());
                        for it in items {
                            ui.label(egui::RichText::new(format!("  {it}")).small());
                        }
                    }
                }
            });
        ui.label(egui::RichText::new("Undo (⌘Z) brings everything back.").weak());
        match crate::tool_ui::buttons(ui, "Delete all", true, None, crate::tool_ui::Keys::Escape) {
            Some(crate::tool_ui::Pressed::Action) => decision = Some(true),
            Some(crate::tool_ui::Pressed::Cancel) => decision = Some(false),
            None => {}
        }
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        decision = Some(false);
    }
    match decision {
        Some(true) => {
            r.perform(confirmed);
        }
        Some(false) => r.confirm = None,
        None => {}
    }
}

/// The Project › Terrain menu: the ground surface (TIN) and the LiDAR points, with
/// the classes drawn.
pub(super) fn terrain_menu(ui: &mut egui::Ui, r: &mut Ready, out: &mut Vec<crate::menu::Command>) {
    ui.label(egui::RichText::new("Routes and alignments").small().weak());
    for kind in [
        crate::tables::TableKind::Routes,
        crate::tables::TableKind::Alignments,
        crate::tables::TableKind::AlignmentPoints,
    ] {
        let c = crate::menu::Command::Table(kind);
        if c.menu_item(ui) {
            out.push(c);
        }
    }
    ui.separator();
    ui.label(egui::RichText::new("Ground surface").small().weak());
    if ui
        .button("Terrain surfaces (TIN)…")
        .on_hover_text(
            "The surfaces kept in the project: import, build from LiDAR, the active one (the \
             ground), others shown, export, delete",
        )
        .clicked()
    {
        r.surfaces.show(&r.model);
        ui.close();
    }
    if ui
        .button("Survey points…")
        .on_hover_text(
            "The survey points kept with the ground surface: change one, turn points off or on, \
             change codes inside an area (Alt + drag in the plan)",
        )
        .clicked()
    {
        r.survey_points.get_or_insert_with(Default::default);
        ui.close();
    }
    // (The tool Edit LiDAR points is in the Tools menu only, as every
    // tool: decided 2026-12-15.)
    if ui
        .button("Find duplicate LiDAR points…")
        .on_hover_text(
            "Opens the LiDAR points window at its Clean section: duplicate points found over the \
             whole cloud, checked, the exact copies withheld. No area to draw; the tool is not \
             taken and the view does not move",
        )
        .clicked()
    {
        // Clean without drawing an area first (2026-12-15: the window
        // otherwise opens only once an area is closed by Enter).
        crate::lidar_window::LidarWindow::show_clean(r);
        ui.close();
    }
    if ui
        .button("Contour lines…")
        .on_hover_text(
            "Contour lines of the ground every interval: drawn in the plan, written as DXF or a \
             shapefile with their heights (a drawing only)",
        )
        .clicked()
    {
        r.contours_window.get_or_insert_with(Default::default);
        ui.close();
    }
    if ui
        .button("Profile between two points…")
        .on_hover_text(
            "The ground, the other surfaces and the wires crossing a cut from A to B, picked in \
             the plan (two clicks) or typed",
        )
        .clicked()
    {
        r.profile_window.get_or_insert_with(Default::default);
        ui.close();
    }
    ui.separator();
    crate::menu::options_menu(ui, "Backgrounds", |ui| crate::backgrounds::menu(ui, r));
    ui.menu_button("Coordinate system", |ui| {
        ui.label(
            egui::RichText::new(format!("Now: {}", ohl_crs::describe(&r.model.line.crs)))
                .small()
                .weak(),
        );
        ui.label(
            egui::RichText::new(format!(
                "Height datum: {}",
                crate::crs::describe_height_datum(&r.model)
            ))
            .small()
            .weak(),
        );
        if ui
            .button("Define…")
            .on_hover_text(
                "Which coordinate system the project's coordinates are in, and the vertical \
                 datum of its heights (nothing moves)",
            )
            .clicked()
        {
            r.crs.define = Some(crate::crs::Define::new(&r.model));
            ui.close();
        }
        if ui
            .button("Coordinate system calculator…")
            .on_hover_text("Converts points from one coordinate system to another")
            .clicked()
        {
            r.crs.calculator = Some(crate::crs::Calculator::new(&r.model));
            ui.close();
        }
        if ui
            .add_enabled(r.crs.job.is_none(), egui::Button::new("Reproject project…"))
            .on_hover_text(
                "Moves the whole project (lines, surfaces, point clouds) into another \
                 coordinate system, as a new project file",
            )
            .clicked()
        {
            r.crs.reproject = Some(crate::crs::Reproject::new());
            ui.close();
        }
    });
    ui.separator();
    ui.menu_button("Survey data", |ui| {
        crate::cloud_choice::menu(ui, r);
        // (A large cloud holds no point in memory: read by place.)
        if r.model.points.is_empty() && r.model.cloud.is_none() {
            ui.add_enabled(false, {
                let none = match r.model.clouds_unchosen() {
                    [] => "LiDAR: no point cloud",
                    _ => "LiDAR: no point cloud chosen",
                };
                egui::Button::new(none)
            });
            return;
        }
        if ui
            .button("Survey data display options…")
            .on_hover_text("The LiDAR classes shown: tick or untick as many as you like")
            .clicked()
        {
            if r.survey_window.is_none() {
                r.survey_window = Some(SurveyDraft::of(&r.model));
            }
            ui.close();
        }
        if ui
            .button("Class colours…")
            .on_hover_text(
                "The display colour of the points by class number, from a class scheme file \
                 (.ohlc)",
            )
            .clicked()
        {
            r.class_window.get_or_insert_with(Default::default);
            ui.close();
        }
    });
}

/// The views whose controls Help › Controls shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlsPage {
    /// The 3D view.
    View3d,
    /// The plan.
    Plan,
    /// The profile.
    Profile,
    /// A cross-section view.
    CrossSection,
}

impl ControlsPage {
    /// Every page, in the menu's order.
    pub const ALL: [ControlsPage; 4] = [
        ControlsPage::View3d,
        ControlsPage::Plan,
        ControlsPage::Profile,
        ControlsPage::CrossSection,
    ];

    /// Name in the menu.
    pub fn name(self) -> &'static str {
        match self {
            ControlsPage::View3d => "3D",
            ControlsPage::Plan => "Plan",
            ControlsPage::Profile => "Profile",
            ControlsPage::CrossSection => "Cross-section",
        }
    }
}

/// What a right-click's menu offers on `target` (besides Properties, Zoom
/// to and Delete…): the tools that apply, by their names in the menu;
/// `true`: the tool stays held after (a tool of several clicks).
pub(crate) fn menu_tools(target: &Selection) -> Vec<(crate::tools::Tool, &'static str, bool)> {
    use crate::tools::Tool;
    match target {
        Selection::Structure(_) => vec![
            (Tool::Edit, "Edit…", false),
            (Tool::Move, "Move…", false),
            (Tool::Station, "Move or copy by station…", true),
            (Tool::Replace, "Replace structure…", false),
            (Tool::AddString, "Add string…", false),
            (Tool::AddPost, "Add post insulator…", false),
            (Tool::AddJumper, "Add jumper", true),
        ],
        Selection::Span { .. } => vec![
            (Tool::Edit, "Edit…", false),
            (Tool::OnSpan, "Point or load on the span…", false),
            (Tool::MeasureClearance, "Measure the clearance", true),
        ],
        Selection::Jumper(_) => vec![
            (Tool::Edit, "Edit…", false),
            (Tool::OnSpan, "Point on the jumper…", false),
        ],
        Selection::Attachment { .. } | Selection::String { .. } => vec![
            (Tool::Edit, "Edit…", false),
            (Tool::AddString, "Add string…", false),
        ],
        Selection::Point { .. } => vec![
            (Tool::AddString, "Add string…", false),
            (Tool::AddPost, "Add post insulator…", false),
            (Tool::Link, "Link to a joint…", true),
            (Tool::MovePoint, "Move to a joint…", true),
        ],
        Selection::AlignmentPoint { .. } => vec![
            (Tool::Edit, "Edit…", false),
            (Tool::AddStructure, "Add structure here…", false),
        ],
        Selection::SpanPoint { .. }
        | Selection::Spread { .. }
        | Selection::Spacer(_)
        | Selection::JumperPoint { .. } => vec![(Tool::Edit, "Edit…", false)],
        Selection::LidarPoint(_) | Selection::SurveyPoint(_) => {
            vec![(Tool::AddAlignment, "Add alignment point here…", false)]
        }
        Selection::None => Vec::new(),
    }
}

/// The menu a right-click in a view opened ([`ContextMenu`]): at the
/// click, on what it selected; closed by a choice, a click elsewhere or
/// Escape.
pub(super) fn context_menu_window(ctx: &egui::Context, r: &mut Ready) {
    use crate::tools::Tool;
    let Some(menu) = r.context_menu.clone() else {
        return;
    };
    // (Selected again elsewhere meanwhile: it closes.)
    if menu.target != Selection::None && r.selection != menu.target {
        r.context_menu = None;
        return;
    }
    let editable = r.model.can_edit().is_ok();
    let held = r.hotbar.tool();
    // The profile's place as the station shown along its alignment.
    let cut_shown = menu
        .cut
        .as_ref()
        .map(|(a, s)| r.model.line.stationing_of(a).shown(*s));
    enum Choice {
        Properties,
        ZoomTo,
        Tool(Tool, bool),
        Cut(String),
        ProfileCut(String, f64),
    }
    let mut choice: Option<Choice> = None;
    let area = egui::Area::new(egui::Id::new("view-context-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu.at)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_min_width(180.0);
                if menu.target != Selection::None {
                    ui.label(egui::RichText::new(menu.target.describe()).strong());
                    ui.separator();
                    if ui.button("Properties").clicked() {
                        choice = Some(Choice::Properties);
                    }
                    if ui
                        .button("Zoom to")
                        .on_hover_text("The 3D view and the plan brought to it")
                        .clicked()
                    {
                        choice = Some(Choice::ZoomTo);
                    }
                    let tools = menu_tools(&menu.target);
                    if !tools.is_empty() {
                        ui.separator();
                    }
                    for (tool, name, keep) in tools {
                        let b = egui::Button::new((tool.image(ui.ctx(), 16.0), name))
                            .image_tint_follows_text_color(true);
                        if ui
                            .add_enabled(editable || !tool.edits(), b)
                            .on_hover_text(tool.help())
                            .clicked()
                        {
                            choice = Some(Choice::Tool(tool, keep));
                        }
                    }
                    // The tool held, when it is not listed: used on it.
                    if held != Tool::Select
                        && !menu_tools(&menu.target).iter().any(|(t, _, _)| *t == held)
                        && held != Tool::Delete
                        && ui
                            .add_enabled(
                                editable || !held.edits(),
                                egui::Button::new(format!("Use {} on it", held.name())),
                            )
                            .clicked()
                    {
                        choice = Some(Choice::Tool(held, true));
                    }
                    if let Selection::Structure(id) = &menu.target
                        && ui
                            .button("Cross-section here")
                            .on_hover_text("A cut across the line at this structure, in a tab")
                            .clicked()
                    {
                        choice = Some(Choice::Cut(id.clone()));
                    }
                }
                if let Some((alignment, station)) = &menu.cut
                    && ui
                        .button(format!(
                            "Cross-section here (station {})",
                            ohl_drawing::format_station(cut_shown.unwrap_or(*station))
                        ))
                        .on_hover_text(
                            "A cut across the line at this station, perpendicular to the \
                             alignment, in a tab of its own (C: the window)",
                        )
                        .clicked()
                {
                    choice = Some(Choice::ProfileCut(alignment.clone(), *station));
                }
                if menu.target != Selection::None {
                    ui.separator();
                    if ui
                        .add_enabled(editable, egui::Button::new("Delete…"))
                        .on_hover_text(Tool::Delete.help())
                        .clicked()
                    {
                        choice = Some(Choice::Tool(Tool::Delete, false));
                    }
                }
            });
        });
    let now = ctx.cumulative_frame_nr();
    let outside = now > menu.opened
        && ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !area.response.rect.contains(p))
        });
    let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if choice.is_some() || outside || escape {
        r.context_menu = None;
    }
    let target = menu.target.clone();
    match choice {
        Some(Choice::Properties) => r.open_page = Some((Tab::Properties, None)),
        Some(Choice::ZoomTo) => r.go_to(target),
        Some(Choice::Tool(tool, keep)) => r.use_tool_as(tool, target, keep),
        Some(Choice::Cut(id)) => r.cross_section_at(&id),
        Some(Choice::ProfileCut(alignment, station)) => {
            r.profile.cut_request = Some((alignment, station));
        }
        None => {}
    }
}

/// Whether Escape has something else to give up now (a window, a step of
/// a tool, a drag, a menu, the mouse held by the 3D view): taken when the
/// frame begins, before those close on it.
pub(super) fn escape_busy(ctx: &egui::Context, r: &Ready) -> bool {
    r.view3d.captured
        || r.goto.is_some()
        || r.coord_dialog.is_some()
        || r.route_choice.is_some()
        || r.move_dialog.is_some()
        || r.station.is_some()
        || r.point_delete.is_some()
        || r.spread_delete.is_some()
        || r.confirm.is_some()
        || r.replace.is_some()
        || r.editor.is_some()
        || r.display_window.is_some()
        || r.lines_window.is_some()
        || r.first_steps.is_some()
        || r.inventory
        || r.context_menu.is_some()
        || !r.chain.is_empty()
        || !r.new_alignment.is_empty()
        || r.jumper_from.is_some()
        || r.jumper_tap.is_some()
        || r.link_from.is_some()
        || r.link_window.is_some()
        || r.point_chooser.is_some()
        || r.spacer_from.is_some()
        || !r.measuring.picks.is_empty()
        || r.view3d.handles.drag.is_some()
        || r.view3d.area.is_some()
        || r.profile.area.is_some()
        || r.lidar_window.is_some()
        || !r.left_behind.files.is_empty()
        || egui::Popup::is_any_open(ctx)
}

/// Escape with nothing else to give up ([`escape_busy`] when the frame
/// began; no field typed in): back to the Select tool (OHL-Design
/// UI review, 2026-10-26).
pub(super) fn escape_to_select(ctx: &egui::Context, r: &mut Ready) {
    if r.escape_busy || r.captured_before || ctx.egui_wants_keyboard_input() {
        return;
    }
    if r.hotbar.tool() != crate::tools::Tool::Select
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        r.hotbar.hold(crate::tools::Tool::Select);
        r.status = Some(("Select".into(), false));
    }
}

/// A grid of input → action rows.
pub(super) fn controls_grid(ui: &mut egui::Ui, id: &str, rows: &[(String, String)]) {
    egui::Grid::new(id).striped(true).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(egui::RichText::new(k).strong());
            ui.label(v);
            ui.end_row();
        }
    });
}

/// Project › Structures › String builder ([`crate::string_builder`]): its
/// save written into the string library as the String shapes table's
/// (one undoable change); Internal clearances… opens that window.
fn string_builder_window(ctx: &egui::Context, r: &mut Ready) {
    match r.string_builder.show(ctx, &r.model) {
        crate::string_builder::Out::None => {}
        crate::string_builder::Out::Save(path, text) => {
            let ok = r.write_insulator_files(&[(path, Some(text))]) == Some(true);
            r.string_builder.saved(ok, r.status.clone());
        }
        crate::string_builder::Out::InternalClearances => {
            r.internal_clearances.show(&r.model);
        }
    }
}

/// Help › Controls › 3D / Plan / Profile: how the view is moved and
/// used (the 3D view: its navigation scheme, speed, look sensitivity).
pub(super) fn controls_window(ctx: &egui::Context, r: &mut Ready) {
    let Some(page) = r.controls_window else {
        return;
    };
    let mut open = true;
    let row = |k: &str, v: &str| (k.to_owned(), v.to_owned());
    crate::menu::window(format!("Controls: {}", page.name()))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            crate::help::guide_button(ui, "Controls", CONTROLS_HELP);
            let clicks = crate::controls::click_rows();
            let select_double = "double-click (Select held)";
            // The 2D views' drags by the scheme chosen (the 3D page).
            let cad = r.view3d.controls.mouse.middle_double_fits;
            let drag_2d = if cad {
                "middle drag (Shift too)"
            } else {
                "drag (any button)"
            };
            match page {
                ControlsPage::View3d => {
                    let c = &mut r.view3d.controls;
                    ui.horizontal(|ui| {
                        ui.label("Navigation scheme");
                        egui::ComboBox::from_id_salt("controls")
                            .selected_text(c.name)
                            .show_ui(ui, |ui| {
                                for p in crate::controls::Controls::presets() {
                                    if ui.selectable_label(c.name == p.name, p.name).clicked() {
                                        log::info!("controls: {}", p.name);
                                        // Keep the chosen speed.
                                        let speed = c.speed;
                                        *c = p;
                                        c.speed = speed;
                                    }
                                }
                            });
                    });
                    ui.add(
                        egui::Slider::new(&mut c.speed, 1.0..=2000.0)
                            .text("speed, m/s")
                            .logarithmic(true),
                    );
                    if c.capture {
                        // Shown ×1000 (milliradians per pixel): a readable number.
                        let mut mrad = c.mouse_sensitivity * 1000.0;
                        if ui
                            .add(
                                egui::Slider::new(&mut mrad, 0.3..=10.0)
                                    .text("look sensitivity")
                                    .logarithmic(true),
                            )
                            .changed()
                        {
                            c.mouse_sensitivity = mrad / 1000.0;
                        }
                    }
                    ui.separator();
                    let mut rows = c.describe();
                    rows.push(row(
                        "1–9, a click on a slot (the wheel in first person)",
                        "choose a tool of the hotbar",
                    ));
                    rows.push(row("E", "tool inventory"));
                    rows.push(row("C", "cross-section: a cut across the line (a window)"));
                    controls_grid(ui, "controls-3d", &rows);
                }
                ControlsPage::Plan => {
                    let mut rows = vec![row(drag_2d, "pan"), row("scroll", "zoom at the pointer")];
                    if cad {
                        rows.push(row("double middle-click", "show the whole line"));
                    }
                    rows.extend(clicks);
                    rows.push(row(select_double, "select and centre on it"));
                    rows.push(row("C", "cross-section: a cut across the line (a window)"));
                    controls_grid(ui, "controls-plan", &rows);
                }
                ControlsPage::Profile => {
                    let mut rows = vec![
                        row(drag_2d, "move along the route"),
                        row("scroll", "zoom along the route at the pointer"),
                    ];
                    if cad {
                        rows.push(row("double middle-click", "show the whole route"));
                    }

                    rows.extend(clicks);
                    rows.push(row(select_double, "show the whole route"));
                    rows.push(row(
                        "Alt + left drag (Select held)",
                        "box: the LiDAR points dotted in it, their class changed together",
                    ));
                    rows.push(row(
                        "Alt + Shift + left drag (Select held)",
                        "lasso: the same in a free shape (Esc: give up)",
                    ));
                    rows.push(row(
                        "right-click",
                        "the menu also has Cross-section here (at that station)",
                    ));
                    rows.push(row("C", "cross-section: a cut across the line (a window)"));
                    controls_grid(ui, "controls-profile", &rows);
                }
                ControlsPage::CrossSection => {
                    let mut rows = vec![row(
                        "drags, scroll, keys",
                        "as in the 3D view (its control scheme: the 3D page)",
                    )];
                    rows.extend(clicks);
                    rows.push(row(
                        "Home, Back to the cut view",
                        "the front view: looking ahead, orthographic, 1:1",
                    ));
                    rows.push(row(
                        "Orthographic / Perspective",
                        "the projection (it opens orthographic)",
                    ));
                    rows.push(row(
                        ", (comma)",
                        "move the cut one step back along the line",
                    ));
                    rows.push(row(". (full stop)", "move the cut one step ahead"));
                    rows.push(row("⏮ ⏭", "move the cut to the structure before / after"));
                    rows.push(row("C", "another cut (a window)"));
                    rows.push(row(
                        "click its outline in the 3D view",
                        "its panel to the front",
                    ));
                    controls_grid(ui, "controls-xsection", &rows);
                }
            }
        });
    if !open {
        r.controls_window = None;
    }
}
