// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The question asked when something brought in (a library file, a rule
//! file, a sheet template, a drawing) has the name of another one that is
//! there: **Overwrite**, **Keep both** (the new one under a free name,
//! shown) or **Cancel**. One question for all of a run, with their list.
//! One copy for every place that asks.

use std::path::Path;

use eframe::egui;
pub use ohl_files::WhenTaken;
use ohl_files::{Brought, NotBrought};

use crate::tool_window::{self, Keys, Pressed};

/// The window's title.
pub const TITLE: &str = "The name is taken";

/// The list's height at most: a long one scrolls, the buttons stay in view.
const LIST_HEIGHT: f32 = 180.0;

/// What is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// Where the names are taken: "the project", "the folder Sections".
    pub place: String,
    /// Each name taken, and the free one it gets when both are kept.
    pub taken: Vec<(String, String)>,
    /// How many are brought in, those of free names with them.
    pub of: usize,
    /// Why both cannot be kept, if so.
    pub only_one: Option<String>,
}

/// The answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Written, as said.
    Write(WhenTaken),
    /// Nothing is written.
    Cancel,
}

impl Question {
    /// Of files to be written ([`Brought`]); none when no name is taken.
    pub fn of(place: &str, files: &Brought) -> Option<Self> {
        let name = |p: &Path| {
            p.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        };
        let taken: Vec<_> = files.taken().map(|(a, f)| (name(a), name(f))).collect();
        (!taken.is_empty()).then(|| Self {
            place: place.to_owned(),
            taken,
            of: files.len(),
            only_one: None,
        })
    }

    /// The sentence at the top.
    fn sentence(&self) -> String {
        match (self.taken.as_slice(), self.of) {
            ([(name, _)], 1) => format!("There is another {name} in {} already.", self.place),
            ([_], of) => format!(
                "1 of these {of} has a name taken in {} already:",
                self.place
            ),
            (list, of) => format!(
                "{} of these {of} have names taken in {} already:",
                list.len(),
                self.place
            ),
        }
    }

    /// The window, until it is answered. `guide` opens its section of the
    /// manual. Escape is Cancel.
    pub fn window(
        &self,
        ctx: &egui::Context,
        guide: impl FnOnce() -> Result<(), String>,
    ) -> Option<Answer> {
        let mut answer = None;
        egui::Window::new(TITLE)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                tool_window::intro(ui, &self.sentence(), "", "name-taken", guide);
                self.list(ui);
                let mut both = false;
                let (pressed, ()) =
                    tool_window::buttons_with(ui, "Overwrite", true, None, Keys::Escape, |ui| {
                        both = ui
                            .add_enabled(self.only_one.is_none(), egui::Button::new("Keep both"))
                            .on_hover_text(
                                "The one there stays; the new one gets the free name shown",
                            )
                            .clicked();
                    });
                answer = match pressed {
                    Some(Pressed::Action) => Some(Answer::Write(WhenTaken::Overwrite)),
                    Some(Pressed::Cancel) => Some(Answer::Cancel),
                    None if both => Some(Answer::Write(WhenTaken::KeepBoth)),
                    None => None,
                };
            });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some(Answer::Cancel);
        }
        answer
    }

    /// What Overwrite and Keep both do to each.
    fn list(&self, ui: &mut egui::Ui) {
        let many = self.of > 1 || self.taken.len() > 1;
        egui::ScrollArea::vertical()
            .id_salt("name-taken-list")
            .max_height(LIST_HEIGHT)
            .show(ui, |ui| {
                for (name, free) in &self.taken {
                    ui.label(match (&self.only_one, many) {
                        (None, true) => format!("{name}: both kept, the new one is {free}"),
                        (None, false) => format!("Both kept, the new one is {free}."),
                        (Some(_), true) => name.clone(),
                        (Some(_), false) => return,
                    });
                }
            });
        if let Some(why) = &self.only_one {
            ui.label(format!("Both cannot be kept: {why}"));
        }
        ui.label("Overwrite: what is there now is replaced.");
    }
}

/// Files waiting for the answer to their question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The files.
    pub files: Brought,
    /// What is asked about them.
    pub question: Question,
}

/// What became of files to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Written: where each is now.
    Written(Vec<std::path::PathBuf>),
    /// To be asked first: nothing is written.
    Asked(Box<Waiting>),
}

impl Waiting {
    /// Writes `files` where no name is taken; else what is to be asked.
    /// `place`: where, in the question's words; `only_one`: why both of a
    /// name cannot be kept, if so.
    pub fn bring(place: &str, files: Brought, only_one: Option<String>) -> Result<Outcome, String> {
        match Question::of(place, &files) {
            Some(q) => Ok(Outcome::Asked(Box::new(Self {
                files,
                question: Question { only_one, ..q },
            }))),
            None => Self::done(place, only_one, files.write(WhenTaken::KeepBoth)),
        }
    }

    /// Writes them as answered; asked again where a place was taken or
    /// changed meanwhile.
    pub fn answered(self, when: WhenTaken) -> Result<Outcome, String> {
        let Question {
            place, only_one, ..
        } = self.question;
        let written = self.files.write(when);
        Self::done(&place, only_one, written)
    }

    fn done(
        place: &str,
        only_one: Option<String>,
        written: Result<Vec<std::path::PathBuf>, NotBrought>,
    ) -> Result<Outcome, String> {
        match written {
            Ok(done) => Ok(Outcome::Written(done)),
            Err(NotBrought::Failed(e)) => Err(e),
            Err(NotBrought::Taken(files)) => {
                let question = Question::of(place, &files).ok_or("a file changed meanwhile")?;
                Ok(Outcome::Asked(Box::new(Self {
                    files,
                    question: Question {
                        only_one,
                        ..question
                    },
                })))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_names_what_is_taken() {
        let mut q = Question {
            place: "the project".into(),
            taken: vec![("a.ohlw".into(), "a-2.ohlw".into())],
            of: 1,
            only_one: None,
        };
        assert_eq!(
            q.sentence(),
            "There is another a.ohlw in the project already."
        );
        q.of = 3;
        assert_eq!(
            q.sentence(),
            "1 of these 3 has a name taken in the project already:"
        );
    }
}
