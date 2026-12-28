// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Make the load cases** (2026-12-22; built, in active development, not
//! approved yet): Loads › Make the load cases… on a placed structure asks a
//! design-code plugin for the load cases its code wants here
//! ([`ohl_structure_link::made_cases`]). The window shows the type of
//! structure the plugin proposes with its reason, the earth wires at the
//! top, the building stages, the cases beyond the code — each the user's to
//! change — and the cases that come out, before anything is created.
//! **Create** keeps them beside the structure file, for this placed
//! structure alone; cases written by hand are never touched.
//!
//! When what the plugin reads changes (the line, the body), they are made
//! again on a thread of their own with the same entries
//! ([`StructureApp::follow_made`]); where that cannot be, the results say
//! so. The line's own load cases they take the place of are not run beside
//! them ([`crate::load_cases_tab::LoadCasesTab::made`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_plugins::structure_load_cases::PlacedStructure;
use ohl_structure_link::made_cases::{
    self, Answer, Confirmation, MadeBy, MadeCases, MadeEntries, MadeStage, Offer, Stand,
    StringsHung,
};
use ohl_structure_link::plugin_check;
use ohl_structure_loads::made_cases_path;

use crate::app::{StructureApp, error_label};
use crate::layout::Panel;

/// The window's title.
pub const TITLE: &str = ohl_structure_link::placed_run::MADE_WINDOW;

/// The manual's page of the window (page, anchor).
pub const PAGE: (&str, &str) = ("user-guide/structure-made-cases", "make-the-load-cases");

const INTRO: &str = "Creates the load cases a design code asks for on this structure, from the \
     wires at it in the line. Nothing is created before Create.";

const MORE: &str = "The line gives every wire at the structure: where it goes, how it is held and \
     its pull in each of the line's load cases. A design-code plugin turns them into the load \
     cases of its code: which wires pull, with how much of their pull, the wind on the body, the \
     factor. The cases are kept for this place alone, beside the structure file; another place \
     with the same structure file has its own. When the line changes they are made again with the \
     same entries, and the message says what is new. Load cases you wrote are never touched.";

/// How to give the line the load cases the plugin reads.
const HOW_TO_ADD: &str = "To add them, in OHL-Design: Project \u{203a} Criteria \u{203a} Design \
     code\u{2026}, choose this plugin, Generate. The line is solved with them and this window \
     follows by itself (a structure in a group takes the cases of its groups: Project \u{203a} \
     Structures \u{203a} Load cases per group\u{2026}).";

/// What an answer was asked for: the plugin, the entries (none: its
/// proposal's), the fingerprint of what it was sent.
type Asked = (PathBuf, Option<MadeEntries>, String);

/// The plugins found that make load cases, and what went wrong.
type Found = (Vec<Offer>, Vec<String>);

/// The cases a run's time is of: the fingerprint of what they were made
/// from, and how many.
type OfCases = (String, usize);

/// The state of the window.
#[derive(Default)]
pub struct MadeWindow {
    /// What the plugins are sent, as of the key.
    sent: Option<(Key, Result<PlacedStructure, String>)>,
    /// The plugins that make load cases of structures, and what went wrong.
    pub offers: Option<Found>,
    finding: Option<Receiver<Found>>,
    /// The plugin chosen, in `offers`.
    pub chosen: usize,
    /// The entries (none until the first proposal came).
    pub entries: Option<MadeEntries>,
    /// The plugin's last answer and how long it took.
    pub answer: Option<(Asked, Answer, Duration)>,
    asking: Option<(Asked, Receiver<(Answer, Duration)>)>,
    /// How long a run of the cases takes, by the fingerprint and number.
    estimate: Option<(OfCases, Option<Duration>)>,
    estimating: Option<(OfCases, Receiver<Option<Duration>>)>,
    /// The name of a stage being typed.
    stage: String,
    /// The delete button was pressed: asked once more.
    delete: bool,
}

/// A remaking going on after a change of the line.
pub struct Remake {
    rx: Receiver<Result<MadeCases, String>>,
    key: Key,
    /// They are those of the line of now, asked only whether their kind is
    /// still the one proposed.
    current: bool,
}

/// How often the file of the made cases is looked at.
const MADE_POLL: std::time::Duration = std::time::Duration::from_millis(500);

/// What the made cases were last compared with.
#[derive(Default)]
pub struct Followed {
    key: Option<Key>,
    remake: Option<Remake>,
    /// Its folder is hashed again only when its code was written again.
    build: Option<Build>,
    /// When the file of the made cases was written, as last looked at, and
    /// when that was.
    seen: Option<(Option<std::time::SystemTime>, Instant)>,
}

/// What a plugin is sent depends on: the file, the loads, the extension,
/// the plugins in use, when the parameter file of the made cases' plugin
/// was written (OHL-Design hands over another one: 2026-12-22) and when its
/// code was (another build: 2026-12-24).
type Key = (
    u64,
    u64,
    Option<String>,
    Vec<(String, PathBuf)>,
    Option<std::time::SystemTime>,
    Option<std::time::SystemTime>,
);

/// The made cases' plugin as found: its folder, when its code was written,
/// and its marks.
type Build = (PathBuf, Option<std::time::SystemTime>, MadeBy);

/// Runs `work` on a thread of its own; its answer comes by the receiver.
fn on_thread<T: Send + 'static>(
    ctx: &egui::Context,
    work: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(work());
        ctx.request_repaint();
    });
    rx
}

/// The answer of `rx` when it came (a thread that ended without one: none
/// ever, `Err`).
fn taken<T>(rx: &Receiver<T>) -> Result<Option<T>, ()> {
    match rx.try_recv() {
        Ok(x) => Ok(Some(x)),
        Err(TryRecvError::Empty) => Ok(None),
        Err(TryRecvError::Disconnected) => Err(()),
    }
}

/// "0.4 s", "2 min".
fn time_words(d: Duration) -> String {
    let s = d.as_secs_f64();
    if s < 0.1 {
        "under 0.1 s".into()
    } else if s < 90.0 {
        format!("{s:.1} s")
    } else {
        format!("{:.0} min", s / 60.0)
    }
}

/// What changed from `old` to `new`, in words ("3 new, 1 gone").
fn changed_words(old: &MadeCases, new: &MadeCases) -> String {
    let count = |a: &MadeCases, b: &MadeCases| {
        a.cases
            .iter()
            .filter(|c| !b.cases.iter().any(|d| d.recipe.name == c.recipe.name))
            .count()
    };
    match (count(new, old), count(old, new)) {
        (0, 0) => "the same cases, their forces the line's of now".into(),
        (n, g) => format!("{n} new, {g} gone"),
    }
}

impl StructureApp {
    /// What a design-code plugin is sent of this placed structure, or why
    /// nothing can be.
    fn sent_to_plugins(&self) -> Result<PlacedStructure, String> {
        let f = self.file.as_ref().ok_or("Open a structure first")?;
        let v = self.loads.info.as_ref().ok_or(
            "Open the structure from its place in a line (OHL-Design: right-click the structure, \
             Open in OHL-Structure\u{2026}): the load cases are made from the wires there",
        )?;
        if v.wire_ends.is_empty()
            && let Some(n) = &v.note
        {
            // (The note often starts with these words itself.)
            let why = n.strip_prefix("no values from the line: ").unwrap_or(n);
            return Err(format!("No values from the line: {why}"));
        }
        let dir = self.folder().unwrap_or(Path::new("."));
        let extension = self.results_extension();
        made_cases::sent(
            f.structure(),
            dir,
            &self.loads.sections,
            v,
            extension.as_deref(),
        )
    }

    /// When the code or the manifest of design-code plugin `name` in use was
    /// last written (none: it is not in use).
    fn code_written(&self, name: &str) -> Option<std::time::SystemTime> {
        let l = (self.plugins.listed.iter())
            .find(|l| self.plugins.enabled(l) && l.found.name() == name)?;
        let entry = l.found.manifest.as_ref().ok()?.entry_path();
        [entry, ohl_plugins::manifest_path(&l.found.dir)]
            .iter()
            .filter_map(|p| std::fs::metadata(p).ok()?.modified().ok())
            .max()
    }

    /// Design-code plugin `name` as it is in use here, or why there is none.
    fn plugin_here(&mut self, name: &str) -> Result<MadeBy, String> {
        let plugins = self.plugins.codes();
        let dir = plugins.iter().find(|p| p.0 == name).map(|p| p.1.clone());
        let written = self.code_written(name);
        if let Some((d, w, by)) = &self.followed.build
            && Some(d) == dir.as_ref()
            && *w == written
        {
            return Ok(by.clone());
        }
        let by =
            MadeBy::found(name, &plugins).map_err(|e| format!("{e} (File \u{203a} Plugins)"))?;
        self.followed.build = dir.map(|d| (d, written, by.clone()));
        Ok(by)
    }

    /// What [`StructureApp::sent_to_plugins`] depends on (none: no file).
    fn sent_key(&self) -> Option<Key> {
        let parameters = self.loads.made.as_ref().and_then(|m| {
            let dir = self.folder()?.join(plugin_check::BESIDE);
            std::fs::metadata(dir.join(format!("{}.toml", m.made_by.plugin)))
                .and_then(|m| m.modified())
                .ok()
        });
        let code = (self.loads.made.as_ref()).and_then(|m| self.code_written(&m.made_by.plugin));
        Some((
            self.file.as_ref()?.revision(),
            self.loads.generation(),
            self.results_extension(),
            self.plugins.codes(),
            parameters,
            code,
        ))
    }

    /// Opens the window; with cases made before, on their plugin and
    /// entries.
    pub(crate) fn open_made_window(&mut self) {
        self.made_window = Some(MadeWindow {
            entries: self.loads.made.as_ref().map(|m| m.entries.clone()),
            ..MadeWindow::default()
        });
    }

    /// The structure file's folder.
    fn folder(&self) -> Option<&Path> {
        self.file.as_ref()?.path()?.parent()
    }

    /// Where the made cases of this placed structure are kept.
    fn made_path(&self) -> Option<PathBuf> {
        let at = self.file.as_ref()?.path()?;
        Some(made_cases_path(at, self.loads.placed.as_deref()?))
    }

    /// Where they are read from.
    fn made_file(&self) -> Option<PathBuf> {
        let at = self.file.as_ref()?.path()?;
        Some(MadeCases::file_of(at, self.loads.placed.as_deref()?))
    }

    /// `m` kept beside the structure file and run from now on; what was
    /// done.
    pub(crate) fn keep_made(&mut self, m: MadeCases) -> Result<(), String> {
        let at = self
            .made_path()
            .ok_or("save the structure first: the cases go beside its file")?;
        m.save(&at)?;
        self.loads.set_made(Some(m), None);
        Ok(())
    }

    /// The made cases deleted (their file too).
    fn drop_made(&mut self) -> Result<(), String> {
        // (Also the one of before 2026-12-24, else it is found again.)
        while let Some(at) = self.made_file().filter(|p| p.exists()) {
            ohl_structure_edit::working_copy::remove_file(&at)
                .map_err(|e| format!("{}: {e}", at.display()))?;
        }
        self.loads.set_made(None, None);
        Ok(())
    }

    /// The file of the made cases read again when another program wrote it
    /// (OHL-Design's table of every structure, an undo there): what is here
    /// follows, so that it is not written over with what was here before.
    fn follow_made_file(&mut self) {
        let file = self.file.as_ref().and_then(|f| f.path());
        let Some((file, id)) = file.zip(self.loads.placed.as_deref()) else {
            return;
        };
        if (self.followed.seen).is_some_and(|(_, when)| when.elapsed() < MADE_POLL) {
            return;
        }
        let at = made_cases_path(file, id);
        let written = std::fs::metadata(&at).and_then(|m| m.modified()).ok();
        let before = self.followed.seen.replace((written, Instant::now()));
        if before.is_some_and(|(w, _)| w == written) {
            return;
        }
        match MadeCases::of_placed(file, id) {
            Ok(now) if now == self.loads.made => {}
            Ok(now) => {
                let words = match &now {
                    Some(m) => format!(
                        "the {} load cases by the design code are another version now: taken over",
                        m.cases.len()
                    ),
                    None => "the load cases by the design code were taken away".to_owned(),
                };
                self.loads.set_made(now, None);
                (self.followed.key, self.followed.remake) = (None, None);
                self.say_from_line(format!("{words} (from OHL-Design)"));
            }
            Err(e) => self.message = Some((e, true)),
        }
    }

    /// Each frame: whether the made cases are those of the line and the
    /// structure as they are; if not, made again with the same plugin and
    /// entries, on a thread of its own.
    pub(crate) fn follow_made(&mut self, ctx: &egui::Context) {
        self.follow_made_file();
        if let Some(r) = self.followed.remake.take() {
            match taken(&r.rx) {
                Ok(None) => {
                    self.followed.remake = Some(r);
                    return;
                }
                Ok(Some(Ok(new))) => {
                    self.remade(new);
                    self.followed.key = None;
                }
                Ok(Some(Err(_))) | Err(()) if r.current => {}
                Ok(Some(Err(e))) => self.not_remade(&r.key, e),
                Err(()) => self.not_remade(&r.key, "the plugin's run stopped".into()),
            }
            return;
        }
        let (Some(key), Some(old)) = (self.sent_key(), &self.loads.made) else {
            return;
        };
        // No values yet (being computed): the cases stay as they are.
        if self
            .loads
            .info
            .as_ref()
            .is_none_or(|i| i.wire_ends.is_empty())
        {
            return;
        }
        if self.followed.key.as_ref() == Some(&key) {
            return;
        }
        self.followed.key = Some(key.clone());
        let s = match self
            .sent_to_plugins()
            .and_then(|s| made_cases::with_parameters(s, self.folder(), &old.made_by.plugin))
        {
            Ok(s) => s,
            Err(e) => {
                self.loads.made_not_current(e);
                return;
            }
        };
        let old = old.clone();
        let here = self.plugin_here(&old.made_by.plugin);
        let stand = old.stand(&s, here.as_ref());
        let current = stand == Stand::Current;
        match &stand {
            Stand::Current => {
                self.loads.made_is_current();
                // (A file from before confirmations were kept: the plugin is
                // asked whether it still proposes the kind. Where it cannot
                // be, the cases go on saying so.)
                if !old.kind_unknown() {
                    return;
                }
            }
            Stand::OtherState | Stand::Before => {}
            // Never made again by themselves with another build: its cases
            // are to be looked at.
            Stand::OtherBuild(_) | Stand::NotKnown(_) => {
                let why = stand.why().unwrap_or_default();
                self.loads.made_not_current(why);
                return;
            }
        }
        let by = old.made_by.clone();
        let Some(plugin) = self.plugins.codes().into_iter().find(|p| p.0 == by.plugin) else {
            if current {
                return;
            }
            self.loads.made_not_current(format!(
                "the plugin {} is not in use here (File \u{203a} Plugins)",
                by.plugin
            ));
            return;
        };
        let rx = on_thread(ctx, move || {
            let host = plugin_check::host()?;
            let (offers, problems) = made_cases::offers(host, &[plugin]);
            let Some(o) = offers.first() else {
                return Err(problems.join("; "));
            };
            if let Some(other) = by.other_than(&o.by) {
                return Err(format!(
                    "{other}: Loads \u{203a} {TITLE}\u{2026} makes them with it"
                ));
            }
            made_cases::remake(host, o, &s, &old)
        });
        self.followed.remake = Some(Remake { rx, key, current });
    }

    /// The cases could not be made again from what was `key`: said; not
    /// tried again before something changes.
    fn not_remade(&mut self, key: &Key, why: String) {
        let same = self.sent_key().as_ref() == Some(key);
        self.loads.made_not_current(why);
        self.followed.key = self.sent_key().filter(|_| same);
    }

    /// The cases made again after a change.
    fn remade(&mut self, new: MadeCases) {
        let words = self
            .loads
            .made
            .as_ref()
            .map(|old| changed_words(old, &new))
            .unwrap_or_default();
        let n = new.cases.len();
        let same = (self.loads.made.as_ref()).is_some_and(|old| old.sent == new.sent);
        let two_ways = (self.loads.made.as_ref())
            .is_some_and(|old| old.version < 3 && !old.entries.stages.is_empty());
        let mut said = if same && two_ways {
            format!(
                "The {n} load cases by the design code made again ({words}): those of a building \
                 stage both with the strings of the wires not strung yet and without them"
            )
        } else if same {
            "The load cases by the design code: the file keeps now what their type was confirmed \
             for"
            .to_owned()
        } else {
            format!(
                "The line or the structure changed: the {n} load cases by the design code made \
                 again ({words})"
            )
        };
        if let Some(why) = &new.lapsed {
            said += &format!(". Look at the type of the structure again: {why}");
        }
        match self.keep_made(new) {
            Ok(()) => self.say_from_line(said),
            Err(e) => {
                self.message = Some((format!("the load cases made again are not kept: {e}"), true))
            }
        }
    }

    /// The window ([`StructureApp::open_made_window`]).
    pub(crate) fn made_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.made_window.take() else {
            return;
        };
        let sent = match (w.sent.take(), self.sent_key()) {
            (Some((k, s)), Some(key)) if k == key => s,
            _ => self.sent_to_plugins(),
        };
        self.made_jobs(&mut w, sent.as_ref().ok(), ctx);
        let waiting = w.offers.is_none() || w.asking.is_some();
        let existing = self
            .loads
            .made
            .as_ref()
            .map(|m| (m.cases.len(), m.made_by.words(), self.made_marks()));
        let mut open = true;
        let mut pressed = None;
        let mut delete = false;
        egui::Window::new(TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(620.0)
            .default_pos([40.0, 90.0])
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(ui, INTRO, MORE, "made-cases", || {
                    crate::help::open_section(PAGE.0, PAGE.1)
                });
                if let Some((n, by, marks)) = &existing {
                    ui.label(format!(
                        "There are {n} already, by {by}: replaced as a whole."
                    ));
                    for text in marks {
                        ui.colored_label(crate::notes::colour(ui, text), text);
                    }
                }
                let height = (ctx.content_rect().height() - 260.0).max(160.0);
                egui::ScrollArea::vertical()
                    .id_salt("made-window")
                    .max_height(height)
                    .show(ui, |ui| match &sent {
                        Err(e) => {
                            error_label(ui, e.as_str());
                            if self.loads.info.is_some() {
                                ui.label(HOW_TO_ADD);
                            }
                        }
                        Ok(s) => body(ui, &mut w, s),
                    });
                let made = w.answer.as_ref().and_then(|a| a.1.made.as_ref().ok());
                let n = made.map_or(0, |m| m.cases.len());
                let label = if existing.is_some() {
                    format!("Make them again ({n})")
                } else {
                    format!("Create {n} load cases")
                };
                let why = if waiting {
                    "The plugin is working"
                } else {
                    "The line above says what is missing"
                };
                use ohl_ui::tool_window::{Keys, buttons_with};
                let (p, d) = buttons_with(
                    ui,
                    &label,
                    n > 0 && !waiting && sent.is_ok(),
                    Some(why),
                    Keys::Escape,
                    |ui| {
                        existing.is_some()
                            && ui
                                .button(if w.delete {
                                    "Delete them: sure?"
                                } else {
                                    "Delete the made cases"
                                })
                                .on_hover_text(
                                    "The load cases this window made for this place, and their \
                                     file. The line's own load cases are run again. No undo: \
                                     Create makes them again",
                                )
                                .clicked()
                    },
                );
                pressed = p;
                delete = d;
            });
        use ohl_ui::tool_window::Pressed;
        if delete {
            if w.delete {
                self.message = Some(match self.drop_made() {
                    Ok(()) => ("the made load cases deleted".into(), false),
                    Err(e) => (e, true),
                });
                return;
            }
            w.delete = true;
        }
        if pressed == Some(Pressed::Action)
            && let Some((_, a, _)) = w.answer.take()
            && let Ok(mut m) = a.made
        {
            // Creating them confirms the kind they are made for.
            m.confirmed = (sent.as_ref().ok()).map(|s| Confirmation::of(&a.proposal, s));
            let words = format!(
                "{} load cases by {} for {}; Results \u{203a} Run solves them",
                m.cases.len(),
                m.made_by.code,
                m.structure
            );
            match self.keep_made(m) {
                Ok(()) => {
                    self.message = Some((words, false));
                    self.focus(Panel::Results);
                }
                Err(e) => self.message = Some((e, true)),
            }
            return;
        }
        if open && pressed.is_none() {
            w.sent = self.sent_key().map(|k| (k, sent));
            self.made_window = Some(w);
        }
    }

    /// The window's work on threads: the plugins found, the answer for the
    /// entries, the time of a run. Its answers taken when they come.
    fn made_jobs(
        &mut self,
        w: &mut MadeWindow,
        sent: Option<&PlacedStructure>,
        ctx: &egui::Context,
    ) {
        if w.offers.is_none() {
            let rx = w.finding.get_or_insert_with(|| {
                let codes = self.plugins.codes();
                on_thread(ctx, move || match plugin_check::host() {
                    Ok(h) => made_cases::offers(h, &codes),
                    Err(e) => (Vec::new(), vec![e]),
                })
            });
            match taken(rx) {
                Ok(None) => {}
                Ok(Some(found)) => {
                    let name = self.loads.made.as_ref().map(|m| m.made_by.plugin.clone());
                    w.chosen = name
                        .and_then(|n| found.0.iter().position(|o| o.name == n))
                        .unwrap_or(0);
                    w.offers = Some(found);
                }
                Err(()) => {
                    w.offers = Some((
                        Vec::new(),
                        vec!["the plugins could not be looked at".into()],
                    ));
                }
            }
        }
        if let Some((asked, rx)) = w.asking.take() {
            match taken(&rx) {
                Ok(None) => w.asking = Some((asked, rx)),
                Ok(Some((a, took))) => {
                    let mut asked = asked;
                    // The proposal's entries are the user's to change from
                    // here on.
                    if asked.1.is_none() && a.proposal.is_ok() {
                        asked.1 = Some(a.entries.clone());
                        w.entries = Some(a.entries.clone());
                    }
                    w.answer = Some((asked, a, took));
                }
                Err(()) => w.offers = Some((Vec::new(), vec!["the plugin's run stopped".into()])),
            }
        }
        let (Some(s), Some(offer)) = (
            sent,
            w.offers.as_ref().and_then(|o| o.0.get(w.chosen)).cloned(),
        ) else {
            return;
        };
        let s = match made_cases::with_parameters(s.clone(), self.folder(), &offer.name) {
            Ok(s) => s,
            Err(e) => {
                self.message = Some((e, true));
                return;
            }
        };
        let want: Asked = (
            offer.dir.clone(),
            w.entries.clone(),
            made_cases::fingerprint(&s),
        );
        if w.asking.is_none() && w.answer.as_ref().is_none_or(|a| a.0 != want) {
            let entries = want.1.clone();
            let rx = on_thread(ctx, move || {
                let start = Instant::now();
                let a = match plugin_check::host() {
                    Ok(h) => made_cases::ask(h, &offer, &s, entries.as_ref()),
                    Err(e) => Answer {
                        proposal: Err(e.clone()),
                        entries: MadeEntries::default(),
                        made: Err(e),
                    },
                };
                (a, start.elapsed())
            });
            w.asking = Some((want, rx));
        }
        self.time_of_a_run(w, ctx);
    }

    /// The time of a run of the cases shown, from a run of the first ones
    /// on a thread of its own.
    fn time_of_a_run(&self, w: &mut MadeWindow, ctx: &egui::Context) {
        if let Some((key, rx)) = w.estimating.take() {
            match taken(&rx) {
                Ok(None) => {
                    w.estimating = Some((key, rx));
                    return;
                }
                Ok(Some(t)) => w.estimate = Some((key, t)),
                Err(()) => w.estimate = Some((key, None)),
            }
        }
        let Some((asked, Answer { made: Ok(m), .. }, _)) = &w.answer else {
            return;
        };
        let key = (asked.2.clone(), m.cases.len());
        if w.asking.is_some() || w.estimate.as_ref().is_some_and(|e| e.0 == key) {
            return;
        }
        let first: Vec<_> = m.cases.iter().take(4).map(|c| c.recipe.clone()).collect();
        match self.short_run(first) {
            Some(run) => {
                let n = m.cases.len();
                w.estimating = Some((key, on_thread(ctx, move || run(n))));
            }
            None => w.estimate = Some((key, None)),
        }
    }
}

impl StructureApp {
    /// What stands against the made cases (not the line's of now, a type
    /// to be looked at again), in the load panels; the window says the same.
    pub(crate) fn made_marks_ui(&self, ui: &mut egui::Ui) {
        for text in self.made_marks() {
            ui.colored_label(crate::notes::colour(ui, &text), text);
        }
    }

    /// In words, as the results say it.
    fn made_marks(&self) -> Vec<String> {
        let Some(m) = &self.loads.made else {
            return Vec::new();
        };
        (self.loads.made_problem.as_deref())
            .map(ohl_structure_link::placed_run::not_current_words)
            .into_iter()
            .chain(m.kind_words())
            .collect()
    }
}

/// The window between its first sentence and its buttons.
fn body(ui: &mut egui::Ui, w: &mut MadeWindow, s: &PlacedStructure) {
    let Some((offers, problems)) = &w.offers else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Looking at the plugins\u{2026}");
        });
        return;
    };
    for p in problems {
        error_label(ui, p.as_str());
    }
    let Some(offer) = offers.get(w.chosen).cloned() else {
        ui.label(
            "No plugin in use makes load cases of structures. File \u{203a} Plugins \u{203a} \
             Plugin manager: add the folder of your design code's plugin (one folder serves \
             OHL-Design and OHL-Structure) or turn it on.",
        );
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Design code:");
        if offers.len() == 1 {
            ui.strong(&offer.offered.code);
        } else {
            egui::ComboBox::from_id_salt("made-plugin")
                .selected_text(&offer.offered.code)
                .show_ui(ui, |ui| {
                    for (k, o) in offers.iter().enumerate() {
                        if ui
                            .selectable_label(k == w.chosen, &o.offered.code)
                            .clicked()
                            && k != w.chosen
                        {
                            w.chosen = k;
                            w.entries = None;
                        }
                    }
                });
        }
        ui.weak(offer.by.words());
    });
    let answer = w.answer.as_ref().map(|(_, a, took)| (a.clone(), *took));
    if let Some(e) = &mut w.entries {
        kinds(ui, e, &offer, answer.as_ref().map(|a| &a.0));
        earth_wires(ui, e, s);
        let made = answer.as_ref().and_then(|a| a.0.made.as_ref().ok());
        let run = w.estimate.as_ref().and_then(|x| x.1);
        stages(ui, e, s, &mut w.stage, made, run);
        groups(ui, e, &offer, answer.as_ref().map(|a| &a.0));
        options(ui, e, &offer);
    }
    ui.separator();
    let Some((answer, took)) = answer else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Asking the plugin\u{2026}");
        });
        return;
    };
    match &answer.made {
        Err(e) => {
            error_label(ui, format!("No load cases: {e}"));
            ui.label(HOW_TO_ADD);
        }
        Ok(m) => {
            let time = match (&w.estimate, &w.estimating) {
                (_, Some(_)) => "the time of a run is being measured".into(),
                (Some((_, Some(t))), _) => format!("a run takes about {}", time_words(*t)),
                _ => "their results need a structure with its members (level 3)".into(),
            };
            ui.strong(format!("{} load cases", m.cases.len()));
            ui.label(format!("Made in {}; {time}.", time_words(took)));
            cases_list(ui, m);
        }
    }
    if w.asking.is_some() {
        ui.spinner();
    }
}

/// 1. The type, with the proposal and its reason.
fn kinds(ui: &mut egui::Ui, e: &mut MadeEntries, offer: &Offer, answer: Option<&Answer>) {
    ohl_ui::tool_window::heading(
        ui,
        "1. Type of the structure",
        "It decides which cases the code asks for. The plugin proposes one from the wires, with \
         its reason; it is yours to confirm or change.",
    );
    match answer.map(|a| &a.proposal) {
        Some(Ok(p)) => {
            let name = offer
                .offered
                .kinds
                .iter()
                .find(|k| k.id == p.kind)
                .map_or(p.kind.as_str(), |k| k.name.as_str());
            ui.label(format!("Proposed: {name} \u{2014} {}", p.reason));
        }
        Some(Err(x)) => {
            error_label(ui, format!("No proposal: {x}"));
        }
        None => {}
    }
    for k in &offer.offered.kinds {
        ui.radio_value(&mut e.kind, k.id.clone(), &k.name)
            .on_hover_text(&k.what);
    }
}

/// A wire set in words: "set 3: earth wire to A, B, 41.2 m up".
fn set_words(s: &PlacedStructure, set: u32) -> String {
    let of: Vec<_> = s.ends.iter().filter(|e| e.set == set).collect();
    let mut to: Vec<&str> = of.iter().map(|e| e.to.as_str()).collect();
    to.dedup();
    let what = of.first().map_or(String::new(), |e| {
        if e.earth {
            "earth wire".into()
        } else {
            match &e.system {
                Some(n) => format!("{n} {}", e.phase).trim().to_owned(),
                None => "conductor".into(),
            }
        }
    });
    let up = of.first().map_or(0.0, |e| e.at.2);
    format!("set {set}: {what} to {}, {up:.1} m up", to.join(", "))
}

/// The structure's wire sets, those of earth wires only when `earth`.
fn sets_of(s: &PlacedStructure, earth: bool) -> Vec<u32> {
    let mut out: Vec<u32> = s
        .ends
        .iter()
        .filter(|e| !earth || e.earth)
        .map(|e| e.set)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// A tick that puts `x` into `list` or takes it out (`turned`: a tick
/// means out).
fn tick<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    list: &mut Vec<T>,
    x: &T,
    text: String,
    turned: bool,
) -> egui::Response {
    let mut on = list.contains(x) != turned;
    let r = ui.checkbox(&mut on, text);
    if r.changed() {
        if on != turned {
            list.push(x.clone());
        } else {
            list.retain(|y| y != x);
        }
    }
    r
}

/// 2. The earth wires at the top.
fn earth_wires(ui: &mut egui::Ui, e: &mut MadeEntries, s: &PlacedStructure) {
    let sets = sets_of(s, true);
    if sets.is_empty() {
        ui.label("2. Earth wires at the top: none at this structure");
        return;
    }
    ohl_ui::tool_window::heading(
        ui,
        "2. Earth wires at the top",
        "Ticked: at the top of the structure, with the code's cases for an earth wire. Not \
         ticked: it hangs lower and counts as a conductor.",
    );
    egui::ScrollArea::vertical()
        .id_salt("made-earth")
        .max_height(90.0)
        .show(ui, |ui| {
            for set in sets {
                tick(ui, &mut e.top_earth_sets, &set, set_words(s, set), false);
            }
        });
    e.top_earth_sets.sort_unstable();
}

/// Whether the strings of the wires not strung yet hang in stage `st`: what
/// both ways cost, by the cases `made` and the time of their `run`.
fn strings_hung(
    ui: &mut egui::Ui,
    st: &mut MadeStage,
    made: Option<&MadeCases>,
    run: Option<Duration>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Strings of the wires not strung yet:").on_hover_text(
            "Their weight can balance a part of the load of the wires strung, so neither way is \
             the safe one by itself. A point that holds a wire strung and one not strung keeps \
             its strings either way; the results name it.",
        );
        for (way, what) in [
            (
                StringsHung::NotKnown,
                "Every load case of the stage is made with them and without them: each check \
                 takes the worse one",
            ),
            (StringsHung::Hung, "They hang on the structure already"),
            (
                StringsHung::NotHung,
                "They are hung later: nothing of them is on the structure in this stage",
            ),
        ] {
            ui.radio_value(&mut st.strings, way, way.words())
                .on_hover_text(what);
        }
    });
    let more = made
        .filter(|_| st.strings == StringsHung::NotKnown)
        .map(|m| {
            let twice = |c: &&made_cases::MadeCase| {
                c.stage.as_ref() == Some(&st.name)
                    && (c.unstrung.as_ref()).is_some_and(|u| !u.hung && !u.sets.is_empty())
            };
            (m.cases.iter().filter(twice).count(), m.cases.len())
        });
    if let Some((more, all)) = more.filter(|m| m.0 > 0) {
        let time = run.map_or(String::new(), |t| {
            let t = t.mul_f64(more as f64 / all as f64);
            format!(", about {} of a run", time_words(t))
        });
        ui.weak(format!("Both ways: {more} load cases more{time}."));
    }
}

/// 3. The building stages.
fn stages(
    ui: &mut egui::Ui,
    e: &mut MadeEntries,
    s: &PlacedStructure,
    name: &mut String,
    made: Option<&MadeCases>,
    run: Option<Duration>,
) {
    let title = match e.stages.len() {
        0 => "3. Building stages (every wire strung at once)".to_owned(),
        n => format!("3. Building stages ({n} before the last)"),
    };
    egui::CollapsingHeader::new(title)
        .id_salt("made-stages")
        .show(ui, |ui| {
            ui.label(
                "A stage is the wires strung for a time: every case is made for them too. The \
                 last stage, with every wire, is always made.",
            );
            let mut gone = None;
            for (k, st) in e.stages.iter_mut().enumerate() {
                ui.push_id(k, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(&st.name);
                        if ui.small_button("Remove").clicked() {
                            gone = Some(k);
                        }
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("made-stage-sets")
                        .max_height(110.0)
                        .show(ui, |ui| {
                            for set in sets_of(s, false) {
                                tick(ui, &mut st.sets, &set, set_words(s, set), false);
                            }
                        });
                    st.sets.sort_unstable();
                    if sets_of(s, false).iter().any(|x| !st.sets.contains(x)) {
                        strings_hung(ui, st, made, run);
                    }
                });
            }
            if let Some(k) = gone {
                e.stages.remove(k);
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(name)
                        .hint_text("name of a stage")
                        .desired_width(160.0),
                );
                let n = name.trim().to_owned();
                let free = !n.is_empty() && !e.stages.iter().any(|s| s.name == n);
                if ui
                    .add_enabled(free, egui::Button::new("Add a stage"))
                    .on_disabled_hover_text("Give it a name of its own first")
                    .clicked()
                {
                    e.stages.push(MadeStage {
                        name: n,
                        sets: sets_of(s, false),
                        strings: StringsHung::default(),
                    });
                    name.clear();
                }
            });
        });
}

/// 4. The cases beyond the code.
fn groups(ui: &mut egui::Ui, e: &mut MadeEntries, offer: &Offer, answer: Option<&Answer>) {
    let all = &offer.offered.groups;
    if all.is_empty() {
        return;
    }
    let made = answer.and_then(|a| a.made.as_ref().ok());
    let count = |id: Option<&str>| {
        made.map_or(0, |m| {
            m.cases
                .iter()
                .filter(|c| match id {
                    Some(g) => c.groups.iter().any(|x| x == g),
                    None => !c.groups.is_empty(),
                })
                .count()
        })
    };
    let on = all.iter().filter(|g| !e.groups_off.contains(&g.id)).count();
    egui::CollapsingHeader::new(format!(
        "4. Cases beyond the code ({on} of {} kinds on: {} cases)",
        all.len(),
        count(None)
    ))
    .id_salt("made-groups")
    .show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.small_button("All on").clicked() {
                e.groups_off.clear();
            }
            if ui
                .small_button("All off")
                .on_hover_text("Only the cases the code itself asks for")
                .clicked()
            {
                e.groups_off = all.iter().map(|g| g.id.clone()).collect();
            }
        });
        for g in all {
            let n = count(Some(&g.id));
            tick(
                ui,
                &mut e.groups_off,
                &g.id,
                format!("{}: {} ({n} here)", g.id, g.name),
                true,
            )
            .on_hover_text(&g.what);
        }
    });
}

/// 5. What the code allows.
fn options(ui: &mut egui::Ui, e: &mut MadeEntries, offer: &Offer) {
    let all = &offer.offered.options;
    if all.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(format!(
        "5. What the code allows ({} taken)",
        e.options.len()
    ))
    .id_salt("made-options")
    .show(ui, |ui| {
        for o in all {
            tick(ui, &mut e.options, &o.id, o.name.clone(), false);
            ui.label(egui::RichText::new(&o.what).small());
        }
    });
}

/// The cases by clause, the notes, the line's cases replaced.
fn cases_list(ui: &mut egui::Ui, m: &MadeCases) {
    if !m.replaces.is_empty() {
        ui.label(format!(
            "Not run a second time, since they are in these: {} of the line's own load cases \
             (hold the pointer here to see which).",
            m.replaces.len()
        ))
        .on_hover_text(m.replaces.join("\n"));
    }
    notes(ui, m);
    let mut by: BTreeMap<(bool, &str), Vec<&made_cases::MadeCase>> = BTreeMap::new();
    for c in &m.cases {
        by.entry((!c.groups.is_empty(), c.clause.as_str()))
            .or_default()
            .push(c);
    }
    egui::ScrollArea::vertical()
        .id_salt("made-cases")
        .max_height(220.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for beyond in [false, true] {
                let of: Vec<_> = by.iter().filter(|(k, _)| k.0 == beyond).collect();
                if of.is_empty() {
                    continue;
                }
                ui.strong(if beyond {
                    "Beyond the code"
                } else {
                    "Asked for by the code"
                });
                for ((_, clause), cases) in of {
                    egui::CollapsingHeader::new(format!("{clause} ({})", cases.len()))
                        .id_salt(("made-clause", beyond, *clause))
                        .show(ui, |ui| {
                            for c in cases {
                                let name = &c.recipe.name;
                                ui.horizontal(|ui| {
                                    if c.twin_of.is_some() {
                                        ui.add_space(14.0);
                                    }
                                    ui.label(name).on_hover_text(&c.recipe.description);
                                });
                            }
                        });
                }
            }
        });
}

/// What the plugin says of all of them, and the red notes of single ones
/// with how many cases have them: the red ones first.
fn notes(ui: &mut egui::Ui, m: &MadeCases) {
    let mut of_cases: BTreeMap<&str, usize> = BTreeMap::new();
    for n in m.cases.iter().flat_map(|c| &c.notes) {
        if crate::notes::tone(n) == ohl_ui::notes::Tone::Red {
            *of_cases.entry(n).or_default() += 1;
        }
    }
    let of_cases = (of_cases.into_iter()).map(|(n, k)| match k {
        1 => format!("{n} (1 case)"),
        _ => format!("{n} ({k} cases)"),
    });
    let all = m.notes.iter().cloned().chain(of_cases);
    crate::notes::show(ui, "made-notes", 120.0, all);
}
