// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What no longer fits after a paste** (2026-12-21). An end, a member's
//! section or a plate can be pasted without a look at the joints it reaches;
//! nothing about it stays silent: the joints are looked at beside the
//! window ([`ohl_structure_link::use_detail::no_longer_fit`]) and a line at
//! the bottom names those where something is wrong that was not before, each
//! a click to it. The line goes with the next edit, or is closed.

use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use ohl_structure_edit::Handle;

use crate::app::StructureApp;

/// A joint and what is wrong there.
type Wrong = Vec<(String, String)>;

/// The joints looked at after a paste, for the file as it was then.
pub(crate) struct Misfits {
    revision: u64,
    pub(crate) job: Option<Receiver<Result<Wrong, String>>>,
    pub(crate) joints: Wrong,
    /// Why nothing could be looked at.
    pub(crate) not: Option<String>,
}

impl StructureApp {
    /// Looks at `joints` of the file as it is now against `before`.
    pub(crate) fn look_for_misfits(&mut self, before: String, joints: BTreeSet<String>) {
        let bolts = self.bolt_library();
        let Some(f) = &self.file else { return };
        if joints.is_empty() {
            self.misfits = None;
            return;
        }
        let (after, revision) = (f.text(), f.revision());
        let dir = f
            .path()
            .and_then(|p| p.parent())
            .map(std::path::Path::to_owned);
        let lib = self.loads.sections.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(ohl_structure_link::use_detail::no_longer_fit(
                &before,
                &after,
                &joints,
                &lib,
                &bolts.0,
                dir.as_deref(),
            ));
        });
        self.misfits = Some(Misfits {
            revision,
            job: Some(rx),
            joints: Vec::new(),
            not: None,
        });
    }

    /// The joints members `ids` end at.
    pub(crate) fn joints_of(&self, ids: &[String]) -> BTreeSet<String> {
        self.file
            .iter()
            .flat_map(|f| &f.structure().members)
            .filter(|m| ids.contains(&m.id))
            .flat_map(|m| m.nodes.iter().cloned())
            .collect()
    }

    /// The joint plate `id` is at.
    pub(crate) fn joint_of_plate(&self, id: &str) -> BTreeSet<String> {
        self.file
            .iter()
            .flat_map(|f| &f.structure().plates)
            .filter(|p| p.id == id)
            .map(|p| p.joint.clone())
            .collect()
    }

    /// The line at the bottom of the window.
    pub(crate) fn misfits_bar(&mut self, ui: &mut egui::Ui) {
        let revision = self.file.as_ref().map(|f| f.revision());
        let Some(m) = &mut self.misfits else { return };
        if Some(m.revision) != revision {
            self.misfits = None;
            return;
        }
        if let Some(rx) = &m.job {
            match rx.try_recv() {
                Ok(Ok(w)) => (m.joints, m.job) = (w, None),
                Ok(Err(e)) => (m.not, m.job) = (Some(e), None),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(_) => m.job = None,
            }
        }
        if m.joints.is_empty() && m.not.is_none() {
            return;
        }
        let (mut close, mut to) = (false, None);
        egui::Panel::bottom("misfits").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let warn = ui.visuals().warn_fg_color;
                if let Some(why) = &m.not {
                    ui.colored_label(
                        warn,
                        format!("Whether the joints still fit is not known: {why}"),
                    );
                } else {
                    ui.colored_label(
                        warn,
                        match m.joints.len() {
                            1 => "1 joint no longer fits:".to_owned(),
                            n => format!("{n} joints no longer fit:"),
                        },
                    );
                    for (j, why) in m.joints.iter().take(12) {
                        if ui.link(j).on_hover_text(why).clicked() {
                            to = Some(j.clone());
                        }
                    }
                    if m.joints.len() > 12 {
                        ui.label(format!("and {} more", m.joints.len() - 12));
                    }
                }
                close = ui.small_button("Close").clicked();
            });
        });
        if let Some(j) = to {
            self.selected = vec![Handle::Joint(j.clone())];
            crate::tables::zoom_to(ui.ctx(), Handle::Joint(j));
        }
        if close {
            self.misfits = None;
        }
    }
}
