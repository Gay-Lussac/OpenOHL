// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **Terrain background** window of host mode (roadmap O50): aerial
//! photos and heights already on this computer made into a background file,
//! as `ohl network background import` makes it ([`ohl_background::make`]).
//! The files are looked at first and what they give is said; nothing is
//! written before **Run**. The work has a thread of its own, beside the
//! hosted server if there is one; the window may be closed meanwhile.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_background::corridor::Corridor;
use ohl_background::height::Watch;
use ohl_background::make::{self, Found, Made, Progress, Wish, time};
use ohl_background::room::size;
use ohl_ui::tool_window as tw;

use crate::host::HostForm;

/// Height of the lists of files, and of what was found, points.
const LIST_HEIGHT: f32 = 84.0;

/// Threads that read and pack while the app hosts a server: the rest of the
/// computer is the server's and the database's (measured:
/// docs/development/performance.md).
const BESIDE_A_SERVER: usize = 2;

/// What the window asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct TilesForm {
    /// The background file.
    pub file: String,
    /// Aerial photos: files and folders.
    pub photos: Vec<PathBuf>,
    /// Height files and folders.
    pub heights: Vec<PathBuf>,
    /// Full detail everywhere, not in the corridor only.
    pub everywhere: bool,
    /// The corridor's width, km.
    pub corridor: f64,
    /// Beyond it: pixels of about this size, m.
    pub beyond: f64,
    /// The photo tiles' JPEG quality.
    pub quality: u8,
    /// Who made the photos (empty: as it is in the file).
    pub photo_credit: String,
    /// Who made the heights (likewise).
    pub height_credit: String,
}

impl Default for TilesForm {
    fn default() -> Self {
        let w = Wish::default();
        Self {
            file: String::new(),
            photos: Vec::new(),
            heights: Vec::new(),
            everywhere: false,
            corridor: w.corridor.unwrap_or(1.0),
            beyond: w.beyond,
            quality: w.quality,
            photo_credit: String::new(),
            height_credit: String::new(),
        }
    }
}

impl TilesForm {
    /// Why it cannot be looked at yet.
    fn missing(&self) -> Option<&'static str> {
        if self.photos.is_empty() && self.heights.is_empty() {
            return Some("Add aerial photos or heights first");
        }
        self.file
            .trim()
            .is_empty()
            .then_some("Name the background file first")
    }

    fn wish(&self) -> Wish {
        let text = |t: &str| Some(t.trim().to_owned()).filter(|t| !t.is_empty());
        Wish {
            file: PathBuf::from(self.file.trim()),
            photos: self.photos.clone(),
            heights: self.heights.clone(),
            corridor: (!self.everywhere).then_some(self.corridor),
            beyond: self.beyond,
            quality: self.quality,
            photo_credit: text(&self.photo_credit),
            height_credit: text(&self.height_credit),
        }
    }
}

/// What the work and the window share.
struct Shared {
    stop: AtomicBool,
    now: Mutex<Progress>,
}

impl Shared {
    fn now(&self) -> MutexGuard<'_, Progress> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the work says.
enum Said {
    Found(Found),
    /// None: let go before Run.
    Ended(Result<Option<Made>, String>),
}

/// Files being looked at, or tiles being made.
struct Work {
    shared: Arc<Shared>,
    said: mpsc::Receiver<Said>,
    /// Run; dropped without it: nothing is written.
    go: mpsc::Sender<()>,
    form: TilesForm,
    found: Option<Found>,
    running: bool,
}

impl Work {
    fn start(form: TilesForm, host: HostForm, threads: usize) -> Self {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            now: Mutex::new(Progress::new("reading the lines", "", 0)),
        });
        let (tell, said) = mpsc::channel();
        let (go, wait) = mpsc::channel();
        let (wish, of) = (form.wish(), shared.clone());
        std::thread::Builder::new()
            .name("ohl-server-app-tiles".into())
            .spawn(move || {
                let mut ask = |found: &Found| {
                    let _ = tell.send(Said::Found(found.clone()));
                    wait.recv().is_ok()
                };
                let work = || work(&wish, &host, &of, threads, &mut ask);
                let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
                let end = end.unwrap_or_else(|_| Err("it stopped by a fault".into()));
                let _ = tell.send(Said::Ended(end));
            })
            .expect("a thread");
        Self {
            shared,
            said,
            go,
            form,
            found: None,
            running: false,
        }
    }
}

fn work(
    wish: &Wish,
    host: &HostForm,
    shared: &Shared,
    threads: usize,
    go_on: &mut dyn FnMut(&Found) -> bool,
) -> Result<Option<Made>, String> {
    wish.check()?;
    let e = |e: ohl_store_pg::NetError| e.to_string();
    let net = ohl_store_pg::Network::connect(&host.url()?).map_err(e)?;
    let crs = net.meta("crs").map_err(e)?.unwrap_or_default();
    let mut lines = Corridor::default();
    for m in net.plan_lines().map_err(e)? {
        lines.join(Corridor::of(m.alignments, &m.structures, &m.spans));
    }
    drop(net);
    let watch = Watch {
        stage: &|name, unit, whole| *shared.now() = Progress::new(name, unit, whole),
        done: &|done| {
            let mut now = shared.now();
            now.done = now.done.max(done);
        },
        stopped: &|| shared.stop.load(Ordering::SeqCst),
        keeping: &|| true,
        threads,
    };
    make::make(wish, &crs, lines, &watch, go_on)
}

/// The window and its work.
#[derive(Default)]
pub struct Tiles {
    /// Whether the window is shown.
    pub shown: bool,
    /// What it asks for.
    pub form: TilesForm,
    work: Option<Work>,
    /// How the last work ended.
    ended: Option<Result<Made, String>>,
}

impl Tiles {
    /// Shows the window, for background file `file` where none is named yet.
    pub fn open(&mut self, file: &str) {
        self.shown = true;
        if self.form.file.trim().is_empty() {
            file.trim().clone_into(&mut self.form.file);
        }
    }

    /// Whether files are looked at or tiles made.
    pub fn busy(&self) -> bool {
        self.work.as_ref().is_some_and(Self::works)
    }

    fn works(w: &Work) -> bool {
        w.running || w.found.is_none()
    }

    /// What was found in the files, once they were looked at.
    pub fn found(&self) -> Option<&Found> {
        self.work.as_ref()?.found.as_ref()
    }

    /// How the last work ended.
    pub fn ended(&self) -> Option<&Result<Made, String>> {
        self.ended.as_ref()
    }

    /// What is being made and how far it is, in a few words.
    pub fn short(&self) -> Option<String> {
        let w = self.work.as_ref().filter(|w| w.running)?;
        let part = w.shared.now().part();
        Some(match part {
            Some(p) => format!("Making the terrain background: {:.0} %", 100.0 * p),
            None => "Making the terrain background".into(),
        })
    }

    /// Asks the work to stop (it ends within a picture).
    pub fn stop(&mut self) {
        if let Some(w) = &self.work {
            w.shared.stop.store(true, Ordering::SeqCst);
        }
    }

    /// Waits for the work to end, `most` at most.
    pub fn wait(&mut self, most: Duration) {
        let until = Instant::now() + most;
        if self.busy()
            && let Some(w) = &self.work
        {
            while let Ok(Said::Found(_)) = w
                .said
                .recv_timeout(until.saturating_duration_since(Instant::now()))
            {}
        }
        self.work = None;
    }

    /// Takes what the work says.
    fn poll(&mut self) -> Option<PathBuf> {
        let w = self.work.as_mut()?;
        match w.said.try_recv() {
            Ok(Said::Found(f)) => w.found = Some(f),
            Ok(Said::Ended(end)) => {
                let file = w.form.wish().file;
                self.work = None;
                self.ended = end.transpose();
                return matches!(self.ended, Some(Ok(_))).then_some(file);
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.work = None;
                self.ended = Some(Err("it stopped by a fault".into()));
            }
        }
        None
    }

    /// The window, when it is shown, beside a server hosted with background
    /// file `hosted` (empty: none); a background file just made.
    pub(crate) fn window(
        &mut self,
        ctx: &egui::Context,
        host: &HostForm,
        hosted: Option<&str>,
    ) -> Option<PathBuf> {
        let made = self.poll();
        if !self.shown {
            return made;
        }
        let mut open = true;
        // The fields scroll where the screen is low; what was found and the
        // buttons stay.
        let fields = (ctx.content_rect().height() - 330.0).max(120.0);
        egui::Window::new("Make the terrain background")
            .collapsible(false)
            .default_width(620.0)
            .default_pos([40.0, 60.0])
            .open(&mut open)
            .show(ctx, |ui| self.contents(ui, host, hosted, fields));
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.shown = false;
        }
        made
    }

    fn contents(&mut self, ui: &mut egui::Ui, host: &HostForm, hosted: Option<&str>, fields: f32) {
        tw::intro(
            ui,
            "Makes aerial photos and heights that are already on this computer into tiles, in one \
             background file: sharp near the lines, coarse everywhere else.",
            "The web viewer draws them under the lines; no check uses them. Nothing is \
             downloaded. The files are looked at first: what they give, how much room it takes and \
             how long it lasts is said before Run, and nothing is written until then. The server \
             goes on meanwhile, and this window may be closed.",
            "tiles",
            || {
                crate::help::open_section(
                    "user-guide/server-background",
                    "make-the-background-in-ohl-server",
                )
            },
        );
        let busy = self.busy();
        egui::ScrollArea::vertical()
            .id_salt("tiles-fields")
            .max_height(fields)
            .show(ui, |ui| ui.add_enabled_ui(!busy, |ui| self.fields(ui)));
        // Another wish than the one looked at: to be looked at anew.
        if !busy && self.work.as_ref().is_some_and(|w| w.form != self.form) {
            self.work = None;
        }
        ui.add_space(4.0);
        if busy {
            self.progress(ui);
            return;
        }
        let found = self.work.as_ref().and_then(|w| w.found.as_ref());
        if let Some(f) = found {
            ui.separator();
            let sum = if f.nothing_to_do() {
                "Everything wanted is in the file already.".to_owned()
            } else {
                format!(
                    "About {} more in the file, about {} on this computer.",
                    size(f.bytes()),
                    time(f.time())
                )
            };
            ui.strong(sum);
            lines(ui, "tiles-found", &f.describe());
            match &f.room {
                Ok(None) => {}
                Ok(Some(note)) => {
                    ui.label(*note);
                }
                Err(e) => {
                    ohl_ui::messages::error_label(ui, egui::RichText::new(e));
                }
            }
        } else if let Some(end) = &self.ended {
            ui.separator();
            said_at_the_end(ui, end, hosted, &self.form.file);
        }
        let (action, why_not) = match found {
            None => ("Look at the files", self.form.missing()),
            Some(f) if f.room.is_err() => ("Run", Some("The disk has not the room")),
            Some(f) if f.nothing_to_do() && self.credits_alone().is_none() => {
                ("Run", Some("Nothing left to do"))
            }
            Some(_) => ("Run", None),
        };
        match tw::buttons(ui, action, why_not.is_none(), why_not, tw::Keys::Escape) {
            Some(tw::Pressed::Action) => {
                self.ended = None;
                match self.work.as_mut().filter(|w| w.found.is_some()) {
                    Some(w) => {
                        *w.shared.now() = Progress::new("starting", "", 0);
                        w.running = w.go.send(()).is_ok();
                    }
                    None => {
                        let threads = if hosted.is_some() { BESIDE_A_SERVER } else { 0 };
                        let work = Work::start(self.form.clone(), host.clone(), threads);
                        self.work = Some(work);
                    }
                }
            }
            Some(tw::Pressed::Cancel) => {
                self.shown = false;
                self.work = None;
            }
            None => {}
        }
    }

    /// Credits to write though no tile is to be made.
    fn credits_alone(&self) -> Option<()> {
        let f = &self.form;
        (!f.photo_credit.trim().is_empty() || !f.height_credit.trim().is_empty()).then_some(())
    }

    fn fields(&mut self, ui: &mut egui::Ui) {
        let f = &mut self.form;
        egui::Grid::new("tiles-form").num_columns(2).show(ui, |ui| {
            tw::label(
                ui,
                "Background file",
                "The file the tiles go into (.ohlbg). One that is there is added to: further \
                 photos, further lines. Put it on a disk with room to grow.",
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut f.file)
                        .hint_text("country.ohlbg")
                        .desired_width(340.0),
                );
                if ui.button("Choose…").clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .add_filter("Terrain background", &["ohlbg"])
                        .set_file_name("country.ohlbg")
                        .save_file()
                {
                    f.file = p.display().to_string();
                }
            });
            ui.end_row();
            files(
                ui,
                "Aerial photos",
                "GeoTIFF, or TIFF, JPEG, PNG with a world file, north-up. Sets of different \
                 pixels go in together: the fine one is used near the lines, the coarse one \
                 elsewhere. Of two pictures of the same place and size, the last by name is taken.",
                &["tif", "tiff", "jpg", "jpeg", "png"],
                &mut f.photos,
            );
            files(
                ui,
                "Heights",
                "GeoTIFF heights or ESRI ASCII grids, all with one spacing. They replace the \
                 heights already in the file.",
                &["tif", "tiff", "asc"],
                &mut f.heights,
            );
            tw::label(
                ui,
                "Corridor",
                "The width of the strip in full detail around the lines, half on each side. \
                 Wider: more room and more time. A narrower one removes nothing from a file that \
                 is there.",
            );
            ui.horizontal(|ui| {
                ui.add_enabled(
                    !f.everywhere,
                    egui::DragValue::new(&mut f.corridor)
                        .range(0.0..=100.0)
                        .speed(0.1)
                        .suffix(" km"),
                );
                ui.checkbox(&mut f.everywhere, "full detail everywhere")
                    .on_hover_text(
                        "As far as the files reach, for everybody on the network. It takes far \
                         more room and time: look at the files to see how much.",
                    );
            });
            ui.end_row();
            tw::label(
                ui,
                "Beyond it",
                "Outside the corridor: photo pixels of about this size, heights not closer than \
                 this. Smaller: sharper everywhere, more room.",
            );
            ui.add(
                egui::DragValue::new(&mut f.beyond)
                    .range(0.1..=100.0)
                    .speed(0.1)
                    .suffix(" m"),
            );
            ui.end_row();
            tw::label(
                ui,
                "Picture quality",
                "JPEG quality of the photo tiles, 1 to 100. Lower takes less room, and shows it.",
            );
            ui.add(egui::DragValue::new(&mut f.quality).range(1..=100));
            ui.end_row();
            for (name, what, text) in [
                ("Photos by", "photos", &mut f.photo_credit),
                ("Heights by", "heights", &mut f.height_credit),
            ] {
                tw::label(
                    ui,
                    name,
                    &format!(
                        "Who made the {what}, as their terms ask it to be said. It is shown \
                         wherever they are drawn. Empty: as it is in the file."
                    ),
                );
                ui.add(egui::TextEdit::singleline(text).desired_width(340.0));
                ui.end_row();
            }
        });
    }

    fn progress(&mut self, ui: &mut egui::Ui) {
        let Some(w) = &self.work else { return };
        let now = w.shared.now().clone();
        let stopping = w.shared.stop.load(Ordering::SeqCst);
        ui.separator();
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(if stopping {
                "Stopping…".to_owned()
            } else {
                format!("{}…", now.stage)
            });
        });
        if let Some(p) = now.part() {
            ui.add(
                egui::ProgressBar::new(p as f32)
                    .text(now.words().unwrap_or_default())
                    .desired_width(ui.available_width()),
            );
        }
        ui.separator();
        ui.horizontal(|ui| {
            let stop = ui
                .add_enabled(!stopping, egui::Button::new("Stop"))
                .on_hover_text(if w.running {
                    "Photo tiles already made are kept, and the next Run goes on from there; \
                     heights are made in one go, or not at all"
                } else {
                    "Nothing was written yet"
                });
            if stop.clicked() {
                w.shared.stop.store(true, Ordering::SeqCst);
            }
            if ui
                .button("Close the window")
                .on_hover_text(
                    "Escape: the work goes on; the button at the top shows how far it is",
                )
                .clicked()
            {
                self.shown = false;
            }
        });
    }
}

/// `text`, line by line, in a box that scrolls.
fn lines(ui: &mut egui::Ui, id: &str, text: &[String]) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(LIST_HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for l in text {
                ui.add(egui::Label::new(l.trim()).wrap());
            }
        });
}

/// A row for files and folders.
fn files(ui: &mut egui::Ui, name: &str, help: &str, kinds: &[&str], list: &mut Vec<PathBuf>) {
    tw::label(ui, name, help);
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let mut add = Vec::new();
            if ui.button("Add files…").clicked() {
                let chosen = rfd::FileDialog::new().add_filter(name, kinds).pick_files();
                add.extend(chosen.into_iter().flatten());
            }
            if ui
                .button("Add a folder…")
                .on_hover_text("Its files, and those one folder down")
                .clicked()
            {
                add.extend(rfd::FileDialog::new().pick_folder());
            }
            for p in add {
                if !list.contains(&p) {
                    list.push(p);
                }
            }
            if list.is_empty() {
                ui.weak("none");
            } else if ui.button("Clear").clicked() {
                list.clear();
            }
        });
        if list.is_empty() {
            return;
        }
        let mut gone = None;
        egui::ScrollArea::vertical()
            .id_salt((name, "files"))
            .max_height(LIST_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (i, p) in list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("Remove").clicked() {
                            gone = Some(i);
                        }
                        ui.add(egui::Label::new(p.display().to_string()).truncate())
                            .on_hover_text(p.display().to_string());
                    });
                }
            });
        if let Some(i) = gone {
            list.remove(i);
        }
    });
    ui.end_row();
}

/// How the work ended, and what comes next.
fn said_at_the_end(
    ui: &mut egui::Ui,
    end: &Result<Made, String>,
    hosted: Option<&str>,
    file: &str,
) {
    let made = match end {
        Ok(m) => m,
        Err(e) => {
            ohl_ui::messages::error_label(ui, egui::RichText::new(e));
            return;
        }
    };
    match made.wrong() {
        None => {
            ui.strong("Done.");
        }
        Some(why) => {
            ohl_ui::messages::error_label(ui, egui::RichText::new(why));
        }
    }
    let mut text = made.describe();
    let failed = made.failed().iter();
    text.extend(failed.map(|(name, why)| format!("not read: {name}: {why}")));
    lines(ui, "tiles-made", &text);
    if made.heights.is_none() && made.photos.is_none() {
        return;
    }
    ui.label(match hosted {
        Some(b) if b == file.trim() => {
            "The server hands the tiles out from now on; a web page already open shows them once \
             it is loaded again."
        }
        Some(_) => {
            "The server was started without this file. To hand it out: stop the server, and host \
             again with the file named in Terrain background."
        }
        None => "A server hosted with this file in Terrain background hands it out.",
    });
}
