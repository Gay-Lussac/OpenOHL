// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Stop hosting window (help review V1-1, 2026-12-08): while
//! OHL-Design hosts a project, Open, Close, New project, the example,
//! Quit (also the window's ✕), Stop hosting and joining another server
//! ask first — naming who is connected, and that an edit of theirs the
//! server has not confirmed is lost — as OHL-Server's *Stop the server*
//! does. Escape (or Cancel, or ✕) keeps hosting.

use super::*;

use crate::files::FileAction;

/// The manual's section of the Stop hosting window.
pub const STOP_HOSTING_GUIDE: (&str, &str) = ("user-guide/server", "the-stop-hosting-window");

/// Whether `action` stops the server this application hosts (joining
/// another server stops it once joined).
pub(crate) fn stops_hosting(action: &FileAction) -> bool {
    matches!(
        action,
        FileAction::Open(_)
            | FileAction::Close
            | FileAction::Quit
            | FileAction::New
            | FileAction::NewStarter
            | FileAction::OpenExample
            | FileAction::Leave
            | FileAction::Join
            | FileAction::JoinNetwork
    )
}

/// What the window says `action` does, and its button.
pub(crate) fn words(action: &FileAction) -> (&'static str, &'static str) {
    match action {
        FileAction::Open(_) => ("Opening a file", "Stop hosting and open"),
        FileAction::Close => ("Closing the file", "Stop hosting and close"),
        FileAction::Quit => ("Quitting OHL-Design", "Stop hosting and quit"),
        FileAction::New | FileAction::NewStarter => {
            ("A new project", "Stop hosting and start a new project")
        }
        FileAction::OpenExample => ("Opening the example", "Stop hosting and open the example"),
        FileAction::Join => (
            "Joining another server",
            "Go on (hosting stops once joined)",
        ),
        FileAction::JoinNetwork => ("Joining a network", "Go on (hosting stops once joined)"),
        _ => ("Stopping hosting", "Stop hosting"),
    }
}

impl App {
    /// The users connected to the server hosted here, other than this
    /// application's own: `NAME (role)`.
    pub(crate) fn hosting_others(&self) -> Vec<String> {
        let State::Ready(r) = &self.state else {
            return Vec::new();
        };
        let Some(remote) = &r.model.remote else {
            return Vec::new();
        };
        remote
            .peers
            .iter()
            .filter(|p| p.user != remote.link.user)
            .map(|p| format!("{} ({})", p.user, p.role.as_str()))
            .collect()
    }

    /// The window, while an action waits for it.
    pub(super) fn stop_hosting_window(&mut self, ctx: &egui::Context) {
        let Some((action, unsaved_ok)) = self.confirm_stop_hosting.clone() else {
            return;
        };
        if self.hosting.is_none() {
            // Hosting ended meanwhile (the server failed): nothing to ask.
            self.confirm_stop_hosting = None;
            self.file_action(ctx, action, unsaved_ok);
            return;
        }
        let (what, button) = words(&action);
        let others = self.hosting_others();
        let mut open = true;
        let mut pressed = None;
        egui::Window::new("Stop hosting")
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .open(&mut open)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Stop hosting", STOP_HOSTING_GUIDE);
                ui.add(
                    egui::Label::new(format!(
                        "{what} stops the server this application hosts: every user connected \
                         is let go, and an edit of theirs the server has not confirmed yet is \
                         lost (they make it again)."
                    ))
                    .wrap(),
                );
                ui.label(
                    egui::RichText::new(
                        "Their copies turn read-only; they join again once a server runs. \
                         Every edit the server confirmed is already in the project file.",
                    )
                    .small()
                    .weak(),
                );
                if others.is_empty() {
                    ui.label("Nobody else is connected.");
                } else {
                    ui.label(format!("{} other user(s) connected:", others.len()));
                    egui::ScrollArea::vertical()
                        .max_height(160.0)
                        .show(ui, |ui| {
                            for o in &others {
                                ui.label(format!("• {o}"));
                            }
                        });
                }
                pressed = ohl_ui::tool_window::buttons(
                    ui,
                    button,
                    true,
                    None,
                    ohl_ui::tool_window::Keys::Escape,
                );
            });
        if pressed.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            pressed = Some(ohl_ui::tool_window::Pressed::Cancel);
        }
        if !open {
            pressed = Some(ohl_ui::tool_window::Pressed::Cancel);
        }
        match pressed {
            Some(ohl_ui::tool_window::Pressed::Action) => {
                self.confirm_stop_hosting = None;
                self.stop_hosting_confirmed = true;
                self.file_action(ctx, action, unsaved_ok);
            }
            Some(ohl_ui::tool_window::Pressed::Cancel) => {
                self.confirm_stop_hosting = None;
                if let State::Ready(r) = &mut self.state {
                    r.status = Some(("Still hosting: nothing changed".into(), false));
                }
            }
            None => {}
        }
    }
}
