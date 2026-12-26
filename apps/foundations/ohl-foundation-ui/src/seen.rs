// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a structure stands on, **seen only**: in OHL-Structure, which draws
//! the foundation under the structure and says which one it is; it is made
//! and calculated in OHL-Foundations. What is shown is what the line says,
//! and of a structure on its own what was chosen for it in OHL-Foundations
//! (the choice file beside it). Nothing is written here.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_foundation_model::choice::{Choice, StandsOn};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_render::Scene;

use crate::files::written;
use crate::lie::{Lie, lowest};
use crate::of_line::{Followed, OfLine, word};
use crate::pages::Which;
use crate::picked::{Kept, Picked};
use crate::scene::{Drawn, scene};

/// Its page and section of the user guide.
pub const SEEN_GUIDE: (&str, &str) = ("user-guide/structure-foundation", "foundation");

/// How often the files are looked at.
const LOOK: Duration = Duration::from_secs(1);

/// The structure as it stands now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeenAt {
    /// Its folder (none: in no file yet).
    pub dir: Option<PathBuf>,
    /// The choice file beside it.
    pub choice: Option<PathBuf>,
    /// The placed structure (none: on its own).
    pub placed: Option<String>,
    /// What the line says (none: it says nothing, or there is no line).
    pub of_line: Option<OfLine>,
}

/// One of the two files as shown: its id, and the file or why none.
struct Shown<T> {
    id: String,
    file: Result<Picked<T>, String>,
}

impl<T: Kept> Shown<T> {
    fn values(&self) -> Option<&T> {
        self.file.as_ref().ok()?.read.as_ref().ok()
    }

    /// Its id and its name, else why it is not shown.
    fn words(&self) -> Result<String, String> {
        let p = self.file.as_ref().map_err(Clone::clone)?;
        p.read.as_ref().map_err(Clone::clone)?;
        let name = p.value("name").and_then(|v| v.as_str()).unwrap_or_default();
        Ok(match name.trim() {
            "" => self.id.clone(),
            n => format!("{} \u{2014} {n}", self.id),
        })
    }
}

/// What is shown of it.
#[derive(Default)]
pub struct Seen {
    at: SeenAt,
    looked: Option<Instant>,
    choice: Option<Choice>,
    /// Why the choice file does not read.
    choice_error: Option<String>,
    choice_seen: Option<Option<SystemTime>>,
    says: StandsOn,
    find: Followed,
    foundation: Option<Shown<FoundationType>>,
    ground: Option<Shown<GroundProfile>>,
}

/// The file of `id`: the one read before kept while it is the same.
fn follow<T: Kept>(
    now: &mut Option<Shown<T>>,
    id: Option<&String>,
    find: &mut Followed,
    at: &SeenAt,
    which: Which,
) {
    let Some(id) = id else {
        *now = None;
        return;
    };
    let found = find.find(at.dir.as_deref(), which, id);
    let before = now.take();
    let file = match (found, before.and_then(|b| b.file.ok())) {
        (Err(e), _) => Err(e.words(word(which), id)),
        (Ok(f), Some(mut p)) if p.doc.path() == Some(&f) => {
            p.look(at.dir.as_deref());
            Ok(p)
        }
        (Ok(f), _) => Ok(Picked::open(f)),
    };
    *now = Some(Shown {
        id: id.clone(),
        file,
    });
}

impl Seen {
    /// Everything read again that can have changed (each frame it is shown).
    pub fn look(&mut self, at: SeenAt, ctx: &egui::Context) {
        ctx.request_repaint_after(LOOK);
        if self.at == at && self.looked.is_some_and(|t| t.elapsed() < LOOK) {
            return;
        }
        if self.at.choice != at.choice {
            self.choice_seen = None;
        }
        (self.at, self.looked) = (at, Some(Instant::now()));
        let time = self.at.choice.as_deref().and_then(written);
        if self.choice_seen != Some(time) {
            let read = self.at.choice.as_deref().map_or(Ok(None), Choice::load);
            self.choice_error = read.as_ref().err().cloned();
            self.choice = read.ok().flatten();
            self.choice_seen = Some(time);
        }
        self.says = match (&self.at.of_line, &self.at.placed) {
            (Some(l), _) => StandsOn {
                foundation: l.foundation.clone(),
                ground: l.ground.clone(),
                confirmed: l.confirmed,
            },
            (None, Some(_)) => StandsOn::default(),
            (None, None) => (self.choice.as_ref())
                .map(|c| c.stands_on.clone())
                .unwrap_or_default(),
        };
        let (says, find, at) = (&self.says, &mut self.find, &self.at);
        let id = says.foundation.as_ref();
        follow(&mut self.foundation, id, find, at, Which::Foundation);
        follow(
            &mut self.ground,
            says.ground.as_ref(),
            find,
            at,
            Which::Ground,
        );
    }

    /// What it stands on, in rows.
    pub fn ui(&self, ui: &mut egui::Ui) {
        let warn = ui.visuals().warn_fg_color;
        let whose = match &self.at.placed {
            Some(p) => format!("What the line says {p} stands on"),
            None => "What was chosen for this structure in OHL-Foundations".to_owned(),
        };
        if self.says == StandsOn::default() {
            ui.weak("Nothing chosen yet: pick or make it in OHL-Foundations");
        } else {
            ui.weak(whose);
            let row = |ui: &mut egui::Ui, title: &str, words: Option<Result<String, String>>| {
                ui.label(title);
                match words {
                    None => ui.weak("none"),
                    Some(Ok(t)) => ui.add(egui::Label::new(t).wrap()),
                    Some(Err(e)) => {
                        ui.add(egui::Label::new(egui::RichText::new(e).color(warn)).wrap())
                    }
                };
                ui.end_row();
            };
            egui::Grid::new("foundation-seen")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    row(ui, "Foundation", self.foundation.as_ref().map(Shown::words));
                    let taken = (self.foundation.as_ref().and_then(Shown::values))
                        .map_or(&[][..], |f| &f.taken);
                    if !taken.is_empty() {
                        ui.label("From the library").on_hover_text(
                            "The entries of the library of foundation parts it takes values from",
                        );
                        ui.vertical(|ui| {
                            for t in taken {
                                let text = egui::RichText::new(format!("{}: {t}", t.place()));
                                let open = t.origin.is_some_and(|o| o.to_confirm());
                                let text = match t.otherwise().is_empty() && !open {
                                    true => text,
                                    false => text.color(warn),
                                };
                                let mut tip = t.values_in_words();
                                for o in t.otherwise() {
                                    tip += &format!("\n{o}");
                                }
                                ui.add(egui::Label::new(text).wrap()).on_hover_text(tip);
                            }
                        });
                        ui.end_row();
                    }
                    row(ui, "Ground", self.ground.as_ref().map(Shown::words));
                    if self.ground.is_none() {
                        return;
                    }
                    ui.label("");
                    ui.vertical(|ui| {
                        if let Some(d) = self.away() {
                            ui.weak(d);
                        }
                        if self.says.confirmed {
                            ui.label("Confirmed for this structure");
                        } else {
                            ui.colored_label(warn, "Not confirmed for this structure");
                        }
                    });
                    ui.end_row();
                });
        }
        if let Some(e) = &self.choice_error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        if let Some(c) = &self.choice
            && self.at.placed.is_some()
            && c.stands_on != self.says
        {
            let text = format!(
                "Chosen in OHL-Foundations, and not what the line says: {}",
                c.stands_on.words()
            );
            ui.colored_label(warn, text);
        }
    }

    /// How far from the structure the ground was taken, in words.
    fn away(&self) -> Option<String> {
        let line = self.at.of_line.as_ref()?;
        let g = self.ground.as_ref()?.values()?;
        Some(match g.distance_to(line.at, line.crs.as_deref()) {
            Ok(d) => format!("Taken {d:.1} m from the structure"),
            Err(e) => format!("Its distance {e}"),
        })
    }

    /// What the 3D view draws of it under `feet` (`pole`: the pole's
    /// diameter there), m: a number that changes with it, and the scene when
    /// the view drew another one (`drawn`) last (none: nothing to draw).
    pub fn scene(
        &self,
        feet: &[[f64; 3]],
        pole: Option<f64>,
        drawn: Option<u64>,
    ) -> Option<(u64, Option<Scene>)> {
        let of = self.foundation.as_ref()?.values()?;
        let mut h = DefaultHasher::new();
        let stamp = |p: Option<u64>| p.unwrap_or_default();
        stamp((self.foundation.as_ref()).and_then(|s| Some(s.file.as_ref().ok()?.state())))
            .hash(&mut h);
        stamp((self.ground.as_ref()).and_then(|s| Some(s.file.as_ref().ok()?.state())))
            .hash(&mut h);
        let surface = self.at.of_line.as_ref().and_then(|l| l.surface);
        let falls = surface.map_or([0.0; 2], |s| [s.slope_deg, s.falls_to_deg]);
        (feet.iter().flatten().chain(&falls).map(|v| v.to_bits()))
            .chain(pole.map(f64::to_bits))
            .for_each(|v| v.hash(&mut h));
        let key = h.finish();
        if drawn == Some(key) {
            return Some((key, None));
        }
        let line = self.at.of_line.as_ref();
        let ground =
            (self.ground.as_ref().and_then(Shown::values)).map(|g| OfLine::on_terrain(line, g));
        let lie = Lie::new(ground.as_deref(), Some(of), feet, lowest(feet));
        let s = scene(&Drawn {
            bodies: &lie.bodies(of, feet, pole),
            feet,
            lie: &lie,
            picked: &[],
            loads: &[],
            inside: None,
            governs: &[],
            ghost: false,
        });
        Some((key, Some(s)))
    }
}
