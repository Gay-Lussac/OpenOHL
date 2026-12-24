// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Use for the ticked**: a foundation, a ground and whether it is confirmed
//! chosen for several structures at once. Handed over in one file beside the
//! line's ([`Choices`]), which OHL-Design takes as one edit, structure by
//! structure and never over something newer; its answer comes back beside the
//! file ([`ohl_structure_link::line_file::Answer`]). The table shows what the
//! line says, before and after: nothing is taken for granted here.

use std::time::{Duration, Instant};

use eframe::egui;
use ohl_foundation_model::choice::{Choices, ForOne, StandsOn};
use ohl_foundation_model::library::Named;
use ohl_structure_edit::write_whole;
use ohl_structure_link::line_file::{PlaceHead, choices_path};
use ohl_ui::tool_window;

use super::LineTable;

/// How long OHL-Design may take before it is said that it has not taken what
/// was handed over, and the file with it is taken back.
const TAKES: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 8 });
/// The same once it has the file: an edit of thousands of structures.
const ANSWERS: Duration = Duration::from_secs(90);

/// What is chosen for the ticked structures; none: as it is at each.
#[derive(Default)]
pub struct ForTicked {
    pub foundation: Option<String>,
    pub ground: Option<String>,
    pub confirmed: Option<bool>,
    /// The foundations and the grounds beside the structures.
    pub offered: [Vec<Named>; 2],
    /// The last choices handed over and not answered: which, and when.
    given: Option<(u64, Instant)>,
    /// What came of the last ones, and whether something was not taken.
    pub said: Option<(String, bool)>,
}

/// What the line says `p` stands on.
fn says(p: &PlaceHead) -> StandsOn {
    let f = p.foundation.clone().unwrap_or_default();
    StandsOn {
        foundation: f.foundation_type,
        ground: f.ground,
        confirmed: f.confirmed,
    }
}

impl ForTicked {
    /// What `p` would stand on by it.
    fn wanted(&self, p: &PlaceHead) -> StandsOn {
        let says = says(p);
        let ground = self.ground.clone().or_else(|| says.ground.clone());
        StandsOn {
            foundation: self.foundation.clone().or(says.foundation),
            // (Another ground is not confirmed by the tick of the last one.)
            confirmed: match self.confirmed {
                Some(on) => on && ground.is_some(),
                None => says.confirmed && ground == says.ground,
            },
            ground,
        }
    }
}

impl LineTable {
    /// What is chosen for each ticked structure where that is not what the
    /// line says.
    pub fn choices(&self) -> Vec<ForOne> {
        let Some(f) = self.line() else {
            return Vec::new();
        };
        (f.places.iter())
            .filter(|p| self.ticked.contains(&p.structure))
            .filter_map(|p| {
                let (stands_on, instead_of) = (self.choose.wanted(p), says(p));
                (stands_on != instead_of).then(|| ForOne {
                    structure: p.structure.clone(),
                    at: (p.foundation.as_ref().map(|f| f.at)).filter(|_| stands_on.confirmed),
                    stands_on,
                    instead_of,
                })
            })
            .collect()
    }

    /// Hands them over to OHL-Design.
    pub fn use_for_ticked(&mut self) {
        let all = Choices::new(self.choices());
        let to = choices_path(&self.path);
        let done = all.to_toml().and_then(|text| {
            write_whole(&to, text.as_bytes()).map_err(|e| format!("{}: {e}", to.display()))
        });
        match done {
            Ok(()) => {
                self.choose.given = Some((all.made, Instant::now()));
                self.choose.said = None;
            }
            Err(e) => self.choose.said = Some((e, true)),
        }
    }

    /// Whether choices wait for OHL-Design.
    pub fn is_handed(&self) -> bool {
        self.choose.given.is_some()
    }

    /// What came of those handed over.
    pub(super) fn follow_choices(&mut self) {
        let Some((made, since)) = self.choose.given else {
            return;
        };
        if let Some(a) = (self.line().and_then(|f| f.answer.as_ref())).filter(|a| a.made == made) {
            let taken = match a.taken.len() {
                0 => "Nothing taken by the line".to_owned(),
                1 => format!("Taken by the line for {}", a.taken[0]),
                n => format!("Taken by the line for {n} structures"),
            };
            let not: Vec<String> = (a.refused.iter())
                .map(|(id, why)| format!("\nNot for {id}: {why}"))
                .collect();
            let undo = match a.taken.is_empty() {
                true => "",
                false => ": one edit in OHL-Design, to be undone there",
            };
            let said = format!("{taken}{undo}{}", not.concat());
            self.choose.said = Some((said, !not.is_empty()));
            self.choose.given = None;
            return;
        }
        let waits = choices_path(&self.path).exists();
        if since.elapsed() < if waits { TAKES } else { ANSWERS } {
            return;
        }
        if waits {
            // (Else it would be taken some day later.)
            let _ = std::fs::remove_file(choices_path(&self.path));
        }
        self.choose.given = None;
        let said = "The line has not taken it, nothing is changed: the project is not open in \
                    OHL-Design, or the table was opened by another session of it. Open the table \
                    from OHL-Design again, then use it once more";
        self.choose.said = Some((said.to_owned(), true));
    }

    /// The row under the ticks.
    pub(super) fn choose_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            tool_window::label(
                ui,
                "For the ticked",
                "What the ticked structures stand on, changed in the line for all of them at \
                 once: one edit in OHL-Design, to be undone there. Offered are the foundations and \
                 the grounds beside the structure types; make others in the panels of a structure \
                 opened from OHL-Design. Not needed for a run",
            );
            let c = &mut self.choose;
            for (what, id, offered) in [
                ("Foundation", &mut c.foundation, &c.offered[0]),
                ("Ground", &mut c.ground, &c.offered[1]),
            ] {
                ui.label(what);
                pick(ui, what, id, offered);
            }
            ui.label("Confirmed");
            const WORDS: [(Option<bool>, &str); 3] = [
                (None, AS_IT_IS),
                (Some(true), "confirmed"),
                (Some(false), "not confirmed"),
            ];
            let now = WORDS.iter().find(|w| w.0 == c.confirmed);
            egui::ComboBox::from_id_salt("ticked-confirmed")
                .selected_text(now.map_or("", |w| w.1))
                .width(110.0)
                .show_ui(ui, |ui| {
                    for (v, text) in WORDS {
                        ui.selectable_value(&mut c.confirmed, v, text);
                    }
                })
                .response
                .on_hover_text(
                    "Confirmed: you looked at each of them, and this ground is the one under it, \
                     where it stands now. As it is: another ground than before is not confirmed",
                );
            let n = self.choices().len();
            let why = if self.ticked.is_empty() {
                Some("Tick structures first")
            } else if self.older.is_some() {
                Some("The line is another one by now: open the table from OHL-Design again")
            } else if self.running() {
                Some("Not while structures are run")
            } else if self.is_handed() {
                Some("Handed to the line")
            } else if n == 0 {
                Some("The ticked structures stand on this already")
            } else {
                None
            };
            let used = ui
                .add_enabled(
                    why.is_none(),
                    egui::Button::new(format!("Use for them ({n})")),
                )
                .on_hover_text(
                    "The line takes it for the ticked structures that stand on something else now. \
                     Where the line says something newer than this table, that structure stays as \
                     it is, and it is said. Their results then count no more: run them again",
                )
                .on_disabled_hover_text(why.unwrap_or_default())
                .clicked();
            if used {
                self.use_for_ticked();
            }
            if self.is_handed() {
                ui.spinner();
                ui.weak("Handed to the line");
            }
        });
        if let Some((text, not_all)) = &self.choose.said {
            let first = text.lines().next().unwrap_or_default();
            let not = text.lines().count() - 1;
            let short = match not {
                0 => first.to_owned(),
                n => format!("{first}. Not for {n} (hover: which and why)"),
            };
            let color = match not_all {
                true => ui.visuals().warn_fg_color,
                false => ui.visuals().weak_text_color(),
            };
            ui.colored_label(color, short).on_hover_text(text);
        }
    }
}

const AS_IT_IS: &str = "as it is";

fn pick(ui: &mut egui::Ui, what: &str, id: &mut Option<String>, offered: &[Named]) {
    egui::ComboBox::from_id_salt(("ticked", what))
        .selected_text(id.clone().unwrap_or_else(|| AS_IT_IS.to_owned()))
        .width(150.0)
        .truncate()
        .show_ui(ui, |ui| {
            ui.selectable_value(id, None, AS_IT_IS);
            for n in offered {
                let r = ui.selectable_value(id, Some(n.id.clone()), &n.id);
                if !n.name.is_empty() {
                    r.on_hover_text(&n.name);
                }
            }
            if offered.is_empty() {
                ui.weak("None beside the structure types");
            }
        });
}
