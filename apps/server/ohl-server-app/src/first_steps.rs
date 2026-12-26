// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a new network still needs before people can work on it
//! (2026-12-25): shown on the Overview to a network admin until all of it
//! is done, the next one with the button to its page.

use eframe::egui;
use ohl_server::admin::{Overview, RightsView};
use ohl_session::rights::Subject;
use ohl_ui::tool_window as tw;

use crate::app::{App, OpTab, Page};

/// One step.
pub struct Step {
    /// What to do.
    pub title: &'static str,
    /// How, in a sentence.
    pub how: &'static str,
    /// The page it is done on.
    pub page: Page,
    /// Done.
    pub done: bool,
}

/// The steps of the network `o` with the rights `r`, in their order.
pub fn steps(o: &Overview, r: &RightsView) -> [Step; 4] {
    let others: Vec<_> = r
        .users
        .iter()
        .filter(|u| u.active && !u.network_admin)
        .collect();
    let may_work = others.iter().any(|u| {
        r.assignments.iter().any(|a| {
            !a.deny
                && match &a.subject {
                    Subject::User(name) => *name == u.name,
                    Subject::Group(name) => u.groups.contains(name),
                }
        })
    });
    [
        Step {
            title: "Bring in a project",
            how: "Lines › Import a line…: a project of OHL-Design becomes a line of the \
                  network.",
            page: Page::Lines,
            done: o.models > 0,
        },
        Step {
            title: "Invite the people who work on it",
            how: "Users and groups › Invite a user…: each gets a personal invitation, pasted in \
                  OHL-Design under File › Join a network.",
            page: Page::Users,
            done: !others.is_empty(),
        },
        Step {
            title: "Say what each may do",
            how: "Assignments: a role (designer, checker…) on a line, some routes or a region. \
                  Without one a user sees nothing.",
            page: Page::Assignments,
            done: may_work,
        },
        Step {
            title: "Make the first backup",
            how: "Operations › Backups › Back up now, then the restore drill, which shows that \
                  the backup can be read back.",
            page: Page::Operations,
            done: o.last_backup.is_some(),
        },
    ]
}

impl App {
    /// The steps still open, on the Overview (network admins).
    pub(crate) fn first_steps(&mut self, ui: &mut egui::Ui, o: &Overview) {
        if !o.full {
            return;
        }
        self.rights_needed();
        let Some(r) = self.conn.as_ref().and_then(|c| c.data.rights.as_ref()) else {
            return;
        };
        if !r.network_admin {
            return;
        }
        let steps = steps(o, r);
        let Some(next) = steps.iter().position(|s| !s.done) else {
            return;
        };
        let mut open = None;
        ui.group(|ui| {
            tw::heading(
                ui,
                "Getting started",
                "What this network still needs before people can work on it. It goes away once \
                 all of it is done.",
            );
            for (k, s) in steps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(if s.done { "✔" } else { "–" });
                    if k == next {
                        ui.strong(s.title);
                        if ui.button(format!("Open {}", s.page.name())).clicked() {
                            open = Some(s.page);
                        }
                    } else if s.done {
                        ui.weak(s.title);
                    } else {
                        ui.label(s.title);
                    }
                });
                if k == next {
                    ui.label(s.how);
                }
            }
        });
        ui.add_space(6.0);
        if let Some(page) = open {
            if page == Page::Operations {
                self.op_tab = OpTab::Backups;
            }
            self.page = page;
        }
    }
}
