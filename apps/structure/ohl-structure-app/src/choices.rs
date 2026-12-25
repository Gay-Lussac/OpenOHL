// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the member windows (Choose the members, Create the members) have
//! to choose from: no bolt beside the structure, or a single equal angle,
//! said once before the run, each with one button that brings the
//! invented example library (2026-12-21). Nothing is brought by itself.

use eframe::egui;

use crate::app::StructureApp;
use crate::libraries::LibKind;

/// The shipped series of equal angles, in the shipped `sections` folder.
pub const ANGLE_SERIES: &str = "example-angles.ohlsec";

/// Something the member windows need and do not find.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// No bolt beside the structure: no joint can be judged.
    NoBolts,
    /// So many equal angles (0 or 1): nothing to choose from.
    FewAngles(usize),
}

impl Gap {
    fn words(self) -> String {
        match self {
            Gap::NoBolts => "No bolt library beside the structure: without a bolt no joint can be \
                 checked, and every member end would be listed as a joint-fit problem."
                .into(),
            Gap::FewAngles(0) => {
                "No equal angle in the cross-section libraries beside the structure.".into()
            }
            Gap::FewAngles(_) => "Only 1 equal angle in the cross-section libraries beside the \
                 structure: nothing to choose from."
                .into(),
        }
    }

    fn button(self) -> &'static str {
        match self {
            Gap::NoBolts => "Bring the example bolts (invented)",
            Gap::FewAngles(_) => "Bring the example angles (invented)",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Gap::NoBolts => {
                "Copies the bolts shipped with OpenOHL into Bolts/ beside the structure. Their \
                 sizes and strengths are invented: to try with, not to build with. Your own: \
                 File › Import › Bolt libraries"
            }
            Gap::FewAngles(_) => {
                "Copies the series of fifteen equal angles shipped with OpenOHL into Sections/ \
                 beside the structure. Its sizes and its steel are invented: to try with, not to \
                 build with. Your own: File › Import › Cross-section libraries"
            }
        }
    }
}

/// The gaps in words, each with its button; the one asked for.
pub fn gaps_ui(ui: &mut egui::Ui, gaps: &[Gap]) -> Option<Gap> {
    let mut asked = None;
    for g in gaps {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, g.words());
            if ui.button(g.button()).on_hover_text(g.tip()).clicked() {
                asked = Some(*g);
            }
        });
    }
    asked
}

impl StructureApp {
    /// What the member windows would miss now.
    pub(crate) fn choice_gaps(&mut self) -> Vec<Gap> {
        let mut out = Vec::new();
        if self.file.as_ref().is_none_or(|f| f.path().is_none()) {
            return out;
        }
        let angles = self
            .loads
            .sections
            .sections
            .iter()
            .filter(|s| matches!(s.shape, ohl_sections::Shape::EqualAngle { .. }))
            .count();
        if angles < 2 {
            out.push(Gap::FewAngles(angles));
        }
        if self.bolt_library().0.bolts.is_empty() {
            out.push(Gap::NoBolts);
        }
        out
    }

    /// Brings the example library that closes `gap`; whether it did (why
    /// not: the message, or a name taken is asked about first).
    pub(crate) fn bring_example(&mut self, gap: Gap) -> bool {
        let (kind, folder, file) = match gap {
            Gap::NoBolts => (LibKind::Bolts, "bolts", None),
            Gap::FewAngles(_) => (LibKind::Sections, "sections", Some(ANGLE_SERIES)),
        };
        let mut from = ohl_core::files::shipped_library(folder);
        if let Some(f) = file {
            from.push(f);
        }
        self.import_library(kind, &from).is_ok_and(|n| n > 0)
    }
}
