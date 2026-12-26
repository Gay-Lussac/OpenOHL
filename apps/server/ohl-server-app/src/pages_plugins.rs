// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Plugins page (2026-12-08; admin messages 4): a line's plugin set —
//! the plugins a user needs, at the version and build given, to join the
//! line — what in the line names each one, who is connected and whether
//! they match, and the joins refused for plugins. A route admin changes
//! the set here (or with `ohl network plugins`); the server rechecks
//! everyone connected to the line: who stops matching is made read-only,
//! never disconnected. Every change is in the server's audit.

use std::time::Duration;

use eframe::egui;
use ohl_server::PluginChange;
use ohl_ui::tool_window as tw;

use crate::app::{App, Page};
use crate::pages::LIST_HEIGHT;

/// A content hash shortened for a table (the whole on hover).
fn short_hash(h: &str) -> String {
    if h.is_empty() {
        "—".into()
    } else {
        h.chars().take(12).collect::<String>() + "…"
    }
}

impl App {
    /// The Plugins page.
    pub(crate) fn plugins_page(&mut self, ui: &mut egui::Ui) {
        if self.due("plugins-lines", Duration::from_secs(30))
            && let Some(c) = &mut self.conn
        {
            c.ask_lines();
        }
        let line = self.pages.plugins_line.clone();
        if !line.is_empty()
            && self.due("plugins", Duration::from_secs(10))
            && let Some(c) = &mut self.conn
        {
            c.ask_plugins(&line);
        }
        ui.heading(Page::Plugins.name());
        tw::intro(
            ui,
            "A line's plugin set: the plugins a user needs, at the version and build given, to \
             join the line. A join with a plugin missing, of another version or another build is \
             refused, the message listing each plugin.",
            "Proposed from what the line names when it is imported or first served; changed here \
             or with ohl network plugins by whoever manages the line's rights. After a change \
             the server checks everyone connected again: a user who no longer matches is made \
             read-only (never disconnected) until they install the plugins and report them. An \
             edit naming a plugin the set does not require is refused for everyone until it is \
             added. Route admins join read-only when their plugins do not match; this app's \
             sign-in is never refused for plugins.",
            Page::Plugins.name(),
            || crate::help::open_section("user-guide/ohl-server", &tw::anchor("Plugins")),
        );
        let Some(c) = &mut self.conn else { return };
        let lines: Vec<String> = c
            .data
            .lines
            .as_ref()
            .map(|l| l.iter().map(|l| l.code.clone()).collect())
            .unwrap_or_default();
        let p = &mut self.pages;
        let before = p.plugins_line.clone();
        ui.horizontal(|ui| {
            tw::label(ui, "Line", "The line whose plugin set is shown");
            egui::ComboBox::from_id_salt("plugins-line")
                .selected_text(if p.plugins_line.is_empty() {
                    "line…"
                } else {
                    p.plugins_line.as_str()
                })
                .show_ui(ui, |ui| {
                    for l in &lines {
                        ui.selectable_value(&mut p.plugins_line, l.clone(), l);
                    }
                });
        });
        if p.plugins_line != before {
            c.data.plugins = None;
            let l = p.plugins_line.clone();
            c.ask_plugins(&l);
            return;
        }
        if p.plugins_line.is_empty() {
            return;
        }
        let line = p.plugins_line.clone();
        let Some(v) = c.data.plugins.clone() else {
            ui.spinner();
            return;
        };
        if v.model.as_deref() != Some(line.as_str()) {
            ui.spinner();
            return;
        }
        let mut change: Option<PluginChange> = None;

        ui.add_space(6.0);
        tw::heading(
            ui,
            "The set",
            "Each plugin required, at its version and content hash (SHA-256 of the installed \
             plugin's files; ohl plugin hash prints it), and what in the line names it. An entry \
             without a version is not set yet: nobody matches it until it is.",
        );
        if v.plugins.is_empty() {
            ui.label("None: nobody is refused for plugins on this line.");
        }
        egui::ScrollArea::vertical()
            .id_salt("plugin-set")
            .max_height(LIST_HEIGHT)
            .show(ui, |ui| {
                egui::Grid::new("plugin-set-grid")
                    .num_columns(5)
                    .striped(true)
                    .show(ui, |ui| {
                        for h in ["Plugin", "Version", "Content hash", "Named by", ""] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for row in &v.plugins {
                            let r = &row.plugin;
                            ui.label(&r.name);
                            if r.version.is_empty() {
                                ohl_ui::messages::error_label(
                                    ui,
                                    egui::RichText::new("not set yet"),
                                );
                            } else {
                                ui.label(&r.version);
                            }
                            ui.label(egui::RichText::new(short_hash(&r.hash)).monospace())
                                .on_hover_text(&r.hash);
                            ui.label(if row.named_by.is_empty() {
                                "nothing (added by an admin)".to_owned()
                            } else {
                                row.named_by.join(", ")
                            });
                            if ui
                                .button("Remove")
                                .on_hover_text(
                                    "No longer required (an edit naming it is then refused \
                                     until it is added again)",
                                )
                                .clicked()
                            {
                                change = Some(PluginChange::Remove {
                                    name: r.name.clone(),
                                });
                            }
                            ui.end_row();
                        }
                    });
            });
        if !v.named_outside.is_empty() {
            ohl_ui::messages::error_label(
                ui,
                egui::RichText::new(format!(
                    "Named by the line but not in the set: {} (Propose adds them, version not \
                     set yet)",
                    v.named_outside.join(", ")
                )),
            );
        }
        ui.horizontal(|ui| {
            if ui
                .button("Propose from the line")
                .on_hover_text(
                    "Adds every plugin the line names that the set lacks (its version not set \
                     yet: set it with Require, or Require theirs below)",
                )
                .clicked()
            {
                change = Some(PluginChange::Propose { have: Vec::new() });
            }
            if ui.button("Refresh").clicked() {
                c.ask_plugins(&line);
            }
        });

        ui.add_space(6.0);
        tw::heading(
            ui,
            "Require a plugin",
            "Requires a plugin at a version and content hash (in place of what was required of \
             it). The hash is the one ohl plugin hash prints for the installed plugin, or \
             OHL-Design's Plugin manager shows on hover.",
        );
        let p = &mut self.pages;
        ui.horizontal(|ui| {
            tw::label(ui, "Name", "The plugin's name (its manifest's name)");
            ui.add(egui::TextEdit::singleline(&mut p.plugin_name).desired_width(140.0));
            tw::label(ui, "Version", "Its version (its manifest's version)");
            ui.add(egui::TextEdit::singleline(&mut p.plugin_version).desired_width(70.0));
            tw::label(ui, "Hash", "Its content hash: 64 hexadecimal digits");
            ui.add(
                egui::TextEdit::singleline(&mut p.plugin_hash)
                    .desired_width(220.0)
                    .font(egui::TextStyle::Monospace),
            );
            let ok = !p.plugin_name.trim().is_empty()
                && !p.plugin_version.trim().is_empty()
                && p.plugin_hash.trim().len() == 64
                && p.plugin_hash.trim().chars().all(|c| c.is_ascii_hexdigit());
            if ui
                .add_enabled(ok, egui::Button::new("Require"))
                .on_disabled_hover_text("A name, a version and a hash of 64 hexadecimal digits")
                .clicked()
            {
                change = Some(PluginChange::Require {
                    name: p.plugin_name.trim().to_owned(),
                    version: p.plugin_version.trim().to_owned(),
                    hash: p.plugin_hash.trim().to_ascii_lowercase(),
                });
            }
        });

        ui.add_space(6.0);
        tw::heading(
            ui,
            "Connected",
            "Users connected to the line now, and whether their plugins match the set (who does \
             not is read-only).",
        );
        if v.connected.is_empty() {
            ui.label("Nobody.");
        } else {
            ui.horizontal_wrapped(|ui| {
                for (user, ok) in &v.connected {
                    if *ok {
                        ui.label(format!("{user} ✓"));
                    } else {
                        ohl_ui::messages::error_label(
                            ui,
                            egui::RichText::new(format!("{user}: read-only")),
                        );
                    }
                }
            });
        }

        ui.add_space(6.0);
        tw::heading(
            ui,
            "Refused",
            "The joins refused for plugins since the server started, newest first, with what \
             did not match. Require theirs takes the user's version and hash of that plugin \
             into the set (the others then have to match it).",
        );
        if v.refused.is_empty() {
            ui.label("None.");
        }
        egui::ScrollArea::vertical()
            .id_salt("plugin-refused")
            .max_height(LIST_HEIGHT)
            .show(ui, |ui| {
                egui::Grid::new("plugin-refused-grid")
                    .num_columns(4)
                    .striped(true)
                    .show(ui, |ui| {
                        for h in ["When (UTC)", "User", "What did not match", ""] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for (i, r) in v.refused.iter().enumerate() {
                            for m in &r.mismatches {
                                ui.label(&r.time);
                                ui.label(&r.user);
                                ui.label(m.describe());
                                if m.yours.is_some() {
                                    if ui
                                        .push_id(("theirs", i, &m.required.name), |ui| {
                                            ui.button("Require theirs")
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        change = Some(PluginChange::RequireTheirs {
                                            name: m.required.name.clone(),
                                            user: r.user.clone(),
                                        });
                                    }
                                } else {
                                    ui.label("");
                                }
                                ui.end_row();
                            }
                        }
                    });
            });
        if let Some(ch) = change {
            c.change_plugins(&line, ch);
        }
    }
}
