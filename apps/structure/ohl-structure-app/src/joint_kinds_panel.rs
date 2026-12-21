// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Joints to detail** (2026-12-21), a fold at the top of the Joints panel:
//! the structure's joints by kind ([`ohl_structure_link::joint_kinds_near`]),
//! how many of each are detailed, and the next step for each: open one, or
//! use the detail there is at the others. 63 joints to detail are 7 kinds.
//! Worked out when it is open only.

use std::sync::Arc;

use eframe::egui;
use ohl_structure_edit::Handle;
use ohl_structure_link::joint_kinds_near::{KindRow, NEAR_DEG, kind_rows};

use crate::app::StructureApp;

/// The rows worked out, and for which file and libraries.
type Rows = ((u64, u64), Arc<Vec<KindRow>>);

/// The kinds worked out, for the (file revision, libraries stamp) they are
/// of.
#[derive(Default)]
pub struct KindsCache(Option<Rows>);

/// What is asked for in the fold.
enum Ask {
    Open(String),
    Use(String),
    Show(Vec<String>),
}

/// The fold's first line: how far the joints are (the one rule of
/// [`ohl_structure_link::joint_state`]: a foot is never detailed, counted
/// apart).
pub(crate) fn summary(rows: &[KindRow]) -> String {
    let joints: usize = rows.iter().map(|r| r.joints.len()).sum();
    let done = rows.iter().filter(|r| r.finished()).count();
    let at: usize = rows.iter().map(|r| r.detailed.len()).sum();
    let feet: usize = rows.iter().map(|r| r.feet.len()).sum();
    let feet = ohl_structure_link::joint_state::feet_words(feet)
        .map_or(String::new(), |w| format!(", {w}"));
    format!(
        "{} kinds, {joints} joints: {at} detailed{feet}, {} of {} kinds finished",
        rows.len(),
        done,
        rows.len(),
    )
}

impl StructureApp {
    /// The kinds of the file as it is; none: no file, or its joints do not
    /// read.
    pub(crate) fn joint_kind_rows(&mut self) -> Option<Arc<Vec<KindRow>>> {
        let key = (self.file.as_ref()?.revision(), self.libs_stamp);
        if let Some((k, r)) = &self.joints.kinds.0
            && *k == key
        {
            return Some(r.clone());
        }
        let details = self.joint_details()?;
        let d = details.as_ref().as_ref().ok()?;
        let t = self.file.as_ref()?.structure();
        let rows = Arc::new(kind_rows(t, d, NEAR_DEG, true));
        self.joints.kinds.0 = Some((key, rows.clone()));
        Some(rows)
    }

    /// The fold.
    pub(crate) fn joint_kinds_fold(&mut self, ui: &mut egui::Ui) {
        let mut ask = None;
        egui::CollapsingHeader::new("Joints to detail")
            .id_salt("joint-kinds")
            .show(ui, |ui| {
                let Some(rows) = self.joint_kind_rows() else {
                    ui.label("The joints cannot be read: Joint details says why.");
                    return;
                };
                if rows.is_empty() {
                    ui.label("No joint where two members meet yet.");
                    return;
                }
                ui.label(summary(&rows)).on_hover_text(
                    "Joints whose members arrive in the same classes and directions (within 10°, \
                     mirrored or turned, at any width of the body) are one kind: detail one of \
                     them, then use it at the others. Detailed: every member end there has its \
                     connection and no hand detail is asked for. A foot waits for its base (a \
                     stub or a base plate, given by hand): never detailed, counted apart. It does \
                     not say that the joint holds: the calculation does.",
                );
                egui::ScrollArea::vertical()
                    .id_salt("joint-kinds-rows")
                    .max_height(220.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for r in rows.iter() {
                            if let Some(a) = kind_row(ui, r) {
                                ask = Some(a);
                            }
                        }
                    });
            });
        match ask {
            Some(Ask::Open(j)) => {
                self.selected = vec![Handle::Joint(j.clone())];
                self.open_in_detail(Handle::Joint(j));
            }
            Some(Ask::Use(j)) => {
                self.apply_window = Some(crate::apply_window::ApplyWindow::new(&j));
            }
            Some(Ask::Show(j)) => {
                self.selected = j.into_iter().map(Handle::Joint).collect();
            }
            None => {}
        }
    }
}

/// A kind's row: its joints and members, how far it is, its next step.
fn kind_row(ui: &mut egui::Ui, r: &KindRow) -> Option<Ask> {
    let mut ask = None;
    let to_do = r.to_do();
    ui.horizontal_wrapped(|ui| {
        let name = if r.joints.len() == 1 {
            r.joints[0].clone()
        } else {
            format!("{} and {} more", r.joints[0], r.joints.len() - 1)
        };
        if ui
            .link(name)
            .on_hover_text(format!(
                "Shows them in the 3D view: {}",
                r.joints.join(", ")
            ))
            .clicked()
        {
            ask = Some(Ask::Show(r.joints.clone()));
        }
        ui.label(egui::RichText::new(&r.what).weak());
        match (r.detailed.first(), to_do.first()) {
            (Some(_), None) if r.feet.is_empty() => {
                ui.label("detailed");
            }
            (_, None) => {}
            (Some(from), Some(_)) => {
                ui.label(
                    egui::RichText::new(format!(
                        "{} of {} detailed",
                        r.detailed.len(),
                        r.joints.len()
                    ))
                    .color(ui.visuals().warn_fg_color),
                );
                if ui
                    .button(format!("Use {from}'s at the others…"))
                    .on_hover_text(format!(
                        "Opens Use this detail at other joints for {from}; without a whole \
                         detail: {}",
                        to_do.join(", ")
                    ))
                    .clicked()
                {
                    ask = Some(Ask::Use(from.clone()));
                }
            }
            (None, Some(j)) => {
                ui.label(egui::RichText::new("not detailed").color(ui.visuals().warn_fg_color));
                if ui
                    .button(format!("Open {j}"))
                    .on_hover_text(
                        "Opens it in the Detail view, to detail it once; its detail can then be \
                         used at the others of its kind",
                    )
                    .clicked()
                {
                    ask = Some(Ask::Open((*j).to_owned()));
                }
            }
        }
        if !r.feet.is_empty() {
            ui.label(
                egui::RichText::new(if r.feet.len() == 1 {
                    ohl_structure_link::joint_state::FOOT_WORDS.to_owned()
                } else {
                    format!(
                        "{} feet: base detail by hand (stub or base plate)",
                        r.feet.len()
                    )
                })
                .color(ui.visuals().warn_fg_color),
            )
            .on_hover_text(format!(
                "Every end detailed but the leg's on the foundation: its base is given by hand, \
                 the layout does not make it. A connection given for that end makes the joint \
                 whole. {}",
                r.feet.join(", ")
            ));
        }
    });
    ask
}
