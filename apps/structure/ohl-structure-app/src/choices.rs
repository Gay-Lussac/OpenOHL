// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the member windows (Choose the members, Create the members) have
//! to choose from: no bolt beside the structure, or a single equal angle,
//! said once before the run, each with the buttons that bring a shipped
//! library (2026-12-21; since 2026-12-25 common European sizes beside the
//! invented examples, [`crate::starters`]). Nothing is brought by itself.

use eframe::egui;

use crate::app::StructureApp;
use crate::starters::{self, Starter};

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

    /// The shipped libraries that close it: the one to start with, then the
    /// invented example.
    fn starters(self) -> [&'static Starter; 2] {
        match self {
            Gap::NoBolts => [&starters::BOLTS, &starters::EXAMPLE_BOLTS],
            Gap::FewAngles(_) => [&starters::ANGLES, &starters::EXAMPLE_ANGLES],
        }
    }
}

/// The words of the button that brings `s`.
fn button(s: &Starter) -> String {
    let first = s.title[..1].to_lowercase();
    match s.title.strip_prefix("European") {
        Some(rest) => format!("Bring the European{rest}"),
        None => format!("Bring the {first}{}", &s.title[1..]),
    }
}

/// The gaps in words, each with its buttons; the library asked for.
pub fn gaps_ui(ui: &mut egui::Ui, gaps: &[Gap]) -> Option<&'static Starter> {
    let mut asked = None;
    for g in gaps {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, g.words());
            for s in g.starters() {
                let tip = format!(
                    "Copies {} beside the structure: {}. {}. Your own: File › Import › {}",
                    s.file,
                    s.what,
                    if s.invented {
                        "Another brings common sizes"
                    } else {
                        starters::COMPARE
                    },
                    s.kind.title()
                );
                if ui.button(button(s)).on_hover_text(tip).clicked() {
                    asked = Some(s);
                }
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
}
