// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The window **Saved after the project was closed**: library files that
//! OHL-Structure or OHL-Foundations saved into a working copy whose
//! OHL-Design had been closed, or had crashed ([`crate::library_copies`]).
//! They are in no project; here they are taken into it, or let be.

use std::time::{Duration, Instant, SystemTime};

use eframe::egui;

use crate::app::Ready;
use crate::library_copies::{Left, in_step, left_behind};
use crate::model::library_folder;

/// How often the copies left are looked at: OHL-Structure may save into one
/// while the project is open again.
const EVERY: Duration = Duration::from_secs(5);

/// Where the manual tells of it.
pub const HELP: (&str, &str) = (
    "user-guide/project-windows",
    "saved-after-the-project-was-closed",
);

/// What is offered.
#[derive(Default)]
pub struct Offered {
    /// The files, each with its tick (none at first).
    pub files: Vec<(Left, bool)>,
    /// Closed with Cancel: these are asked about again when the project is
    /// opened the next time.
    later: Vec<Left>,
    looked: Option<Instant>,
}

/// Each frame: the copies left looked at now and then.
pub fn frame(r: &mut Ready) {
    let o = &mut r.left_behind;
    if o.looked.is_some_and(|t| t.elapsed() < EVERY) {
        return;
    }
    o.looked = Some(Instant::now());
    let (Some(work), Some(session)) = (&r.model.library_dir, r.model.session()) else {
        return;
    };
    let found = left_behind(work, session);
    let before = std::mem::take(&mut o.files);
    o.files = found
        .into_iter()
        .filter(|l| !o.later.contains(l))
        .map(|l| {
            let tick = before
                .iter()
                .find(|(b, _)| *b == l)
                .is_some_and(|(_, t)| *t);
            (l, tick)
        })
        .collect();
}

/// The ticked files taken into the project, as a library page's save; the
/// others stay offered.
pub fn take(r: &mut Ready) {
    let Some(work) = r.model.library_dir.clone() else {
        return;
    };
    let ticked: Vec<Left> = (r.left_behind.files.iter())
        .filter(|(_, t)| *t)
        .map(|(l, _)| l.clone())
        .collect();
    for l in &ticked {
        let at = work.join(library_folder(l.kind)).join(&l.name);
        if let Err(e) = ohl_io::cache::write_replacing(&at, l.text.as_bytes()) {
            r.status = Some((format!("{}: {e}", at.display()), true));
            return;
        }
    }
    r.library_saved(
        crate::library::LibraryKind::StructureTypes,
        crate::library::PageAction::Saved(work),
    );
    r.left_behind.looked = None;
    if r.status.as_ref().is_none_or(|(_, error)| !error) {
        let n = ticked.len();
        let files = if n == 1 { "file" } else { "files" };
        r.status = Some((
            format!("{n} library {files} saved after the project was closed, now kept in it"),
            false,
        ));
    }
    // (What the project holds now is no longer offered.)
    frame(r);
}

/// None of them is offered any more: the project stays as it is. The files
/// go with their copies a day later.
pub fn let_be(r: &mut Ready) {
    for (l, _) in r.left_behind.files.drain(..) {
        in_step(&l.work, SystemTime::now());
    }
}

fn ago(at: SystemTime) -> String {
    let s = at.elapsed().map_or(0, |d| d.as_secs());
    match s {
        0..3600 => format!("{} min ago", s / 60),
        3600..172_800 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86_400),
    }
}

/// The window, while there is something to offer (docs/development/
/// tool-pages.md). It opens by itself: nothing is ticked, and Enter, which
/// may be meant for what one was doing, does nothing here.
pub fn window(ctx: &egui::Context, r: &mut Ready) {
    use crate::tool_ui::{Keys, Pressed};
    if r.left_behind.files.is_empty() {
        return;
    }
    let refused = r.model.can_edit().err();
    let held = |l: &Left| {
        let texts = r.model.session().map(|s| s.library_texts(l.kind));
        texts.is_some_and(|t| t.contains_key(&l.name))
    };
    let held: Vec<bool> = r.left_behind.files.iter().map(|(l, _)| held(l)).collect();
    let (mut pressed, mut leave, mut open) = (None, false, true);
    crate::menu::window("Saved after the project was closed")
        .open(&mut open)
        .collapsible(false)
        .default_width(560.0)
        .show(ctx, |ui| {
            crate::tool_ui::intro(
                ui,
                "These library files were saved in OHL-Structure or OHL-Foundations after this \
                 project was closed. The project does not have them: tick those it is to take.",
                "They stayed open while OHL-Design was closed, or stopped by a crash, and saved \
                 into its working copy, which nothing reads any more. A file that takes the place \
                 of the project's replaces what the project has now, also what was changed there \
                 since. Taken files are one change: Undo gives the project's own back.",
                HELP,
            );
            egui::ScrollArea::vertical()
                .max_height(crate::menu::TEXT_BOX_HEIGHT)
                .show(ui, |ui| {
                    let grid = egui::Grid::new("left-behind").num_columns(3);
                    grid.show(ui, |ui| {
                        for ((l, tick), held) in r.left_behind.files.iter_mut().zip(held) {
                            ui.checkbox(tick, &l.name);
                            ui.label(format!("saved {}", ago(l.at)));
                            ui.label(if held {
                                "takes the place of the project's"
                            } else {
                                "new in the project"
                            });
                            ui.end_row();
                        }
                    });
                });
            if r.left_behind.files.len() > 1 && ui.small_button("Tick all").clicked() {
                r.left_behind.files.iter_mut().for_each(|(_, t)| *t = true);
            }
            if let Some(why) = &refused {
                crate::menu::error_label(ui, why);
            }
            let any = r.left_behind.files.iter().any(|(_, t)| *t);
            let why_not = refused.as_deref().or((!any).then_some("tick a file first"));
            (pressed, leave) = crate::tool_ui::buttons_with(
                ui,
                "Take into the project",
                why_not.is_none(),
                why_not,
                Keys::Escape,
                |ui| {
                    ui.button("Leave the project as it is")
                        .on_hover_text(
                            "None of them is taken, and it is not asked again; the files are \
                             deleted a day later. Cancel asks again when the project is opened \
                             the next time",
                        )
                        .clicked()
                },
            );
        });
    if !open
        || (pressed.is_none()
            && !leave
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)))
    {
        pressed = Some(Pressed::Cancel);
    }
    match pressed {
        Some(Pressed::Action) => take(r),
        Some(Pressed::Cancel) => {
            let files = std::mem::take(&mut r.left_behind.files);
            let files = files.into_iter().map(|(l, _)| l);
            r.left_behind.later.extend(files);
        }
        None if leave => let_be(r),
        None => {}
    }
}
