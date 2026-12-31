// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Imports of LiDAR points into the project while it is open (2026-12-28).
//!
//! From the start of one until its points are read again, the points here
//! are of before it: no check, drawing, report or edit runs, and what was
//! computed is out of date ([`Model::points_written`]).
//!
//! One begun in this window is known ([`begun`]). One of another program (a
//! second window, `ohl`) is seen in the project file: a thread looks every
//! second whether the file was written, and only then at what it says of its
//! imports ([`ohl_pointcloud::importing`]). When that import ends, its
//! points are read as those of one's own.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_pointcloud::importing::Mark;

use crate::app::Ready;
use crate::cloud_counts::CountsWait;
use crate::model::Model;

/// What is being done to the project's points ([`Model::points_written`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointsWritten {
    /// Files are being imported, by this window.
    Importing,
    /// An action on many points is being applied, in the background.
    Applying,
    /// The points are being read again after an import.
    Reading,
    /// Another of the project's point clouds was chosen and is being read.
    Choosing,
}

impl PointsWritten {
    /// Why what needs the points, or edits the project, waits.
    pub fn words(self) -> String {
        match self {
            Self::Importing => "LiDAR points are still being imported into the project",
            Self::Applying => "an action on the LiDAR points is still being applied",
            Self::Reading => "the LiDAR points are still being read again after the import",
            Self::Choosing => "the point cloud chosen is still being read",
        }
        .to_owned()
    }
}

/// The points of the cloud as the project file has them.
#[derive(Debug, Clone)]
pub struct Seen {
    /// The cloud looked at ([`Model::cloud`]).
    pub of: Option<String>,
    /// When the look began.
    pub at: Instant,
    /// The cloud's mark; none: there is no cloud (or a COPC file, which is
    /// not imported into), or several and none of them chosen.
    pub mark: Option<Mark>,
    /// The point clouds of the project, by name.
    pub clouds: Vec<String>,
}

impl Seen {
    /// The cloud `spec` of the project `file` now.
    pub fn now(file: &Path, spec: Option<&str>) -> Result<Self, String> {
        use ohl_pointcloud::of_spec::{clouds_of, mark_of};
        let at = Instant::now();
        let clouds = match ohl_core::files::is_project_file(file) {
            true => clouds_of(file)?,
            false => Vec::new(),
        };
        let own = file.display().to_string();
        // Which one is meant, still there and still the only one where it is
        // not named; without one, its first cloud may come.
        let there = match spec.map(ohl_lidar::cloud_spec) {
            Some((f, _)) if f != file => true,
            Some((_, Some(name))) => clouds.iter().any(|c| c == name),
            Some((_, None)) | None => clouds.len() == 1,
        };
        let mark = match there {
            true => mark_of(spec.unwrap_or(&own))?,
            false => None,
        };
        let of = spec.map(str::to_owned);
        Ok(Self {
            of,
            at,
            mark,
            clouds,
        })
    }

    /// The files of an import that are not in yet.
    fn unfinished(&self) -> &[String] {
        self.mark.as_ref().map_or(&[], |m| &m.unfinished)
    }
}

impl Model {
    /// Why nothing that needs the whole of the points runs: files of an
    /// import by another program are not in yet, or its program ended before
    /// it did. None: they all are.
    pub fn points_not_whole(&self) -> Option<String> {
        ohl_pointcloud::importing::words(self.points_seen.as_ref()?.unfinished())
    }

    /// The files of an import cut off that are lost, gone on without
    /// ([`ohl_pointcloud::Store::go_on_without`]): every result on the points
    /// says so ([`crate::check_ground::missing`]).
    pub fn points_missing(&self) -> &[String] {
        let mark = self.points_seen.as_ref().and_then(|s| s.mark.as_ref());
        mark.map_or(&[], |m| &m.without)
    }

    /// Whether the import whose files are missing has ended for certain, its
    /// program closed.
    pub(crate) fn import_cut_off(&self) -> bool {
        let mark = self.points_seen.as_ref().and_then(|s| s.mark.as_ref());
        mark.is_some_and(|m| m.cut_off)
    }

    /// Files are being imported, or were: what was computed from the points
    /// is out of date, and so are the times of scan read from the files.
    pub(crate) fn import_noticed(&mut self) {
        self.revisions.points = crate::revision::fresh();
        self.revisions.ground_points = crate::revision::fresh();
        self.imports += 1;
        for words in self.scan_times.values_mut() {
            crate::wirefit::scan_out_of_date(words);
        }
    }
}

/// An import into the project begins, in this window.
pub fn begun(r: &mut Ready) {
    r.model.points_written = Some(PointsWritten::Importing);
    r.model.import_noticed();
    r.clearances.stale = true;
    r.drawings.invalidate_preview();
}

/// How often the project file is looked at.
const EVERY: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 1000 });

/// The thread looking at the project file. Dropped, it has ended and holds
/// the file no longer.
struct Looking {
    of: (PathBuf, Option<String>),
    rx: Receiver<Seen>,
    /// Dropped to end the thread.
    stop: Option<Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Looking {
    /// `known`: what the model has seen of it; only what differs is told.
    fn start(
        ctx: &egui::Context,
        of: (PathBuf, Option<String>),
        known: Option<(Option<Mark>, Vec<String>)>,
    ) -> Self {
        let (stop, stopped) = channel::<()>();
        let (tx, rx) = channel();
        let ((file, spec), ctx) = (of.clone(), ctx.clone());
        let thread = std::thread::spawn(move || {
            let at = spec
                .as_deref()
                .map_or(file.clone(), |s| ohl_lidar::cloud_spec(s).0.to_path_buf());
            let mut last: Option<Written> = None;
            let mut told = known;
            loop {
                let written = written(&at);
                // (Files missing: looked at again though nothing is written,
                // an import ends without a word where its program does.)
                let waits = (told.iter())
                    .any(|(m, _)| m.as_ref().is_some_and(|m| !m.unfinished.is_empty()));
                if last.as_ref() != Some(&written) || waits {
                    // (Being written, or gone: looked at again.)
                    if let Ok(seen) = Seen::now(&file, spec.as_deref()) {
                        last = Some(written);
                        let now = (seen.mark.clone(), seen.clouds.clone());
                        if told.as_ref() != Some(&now) {
                            told = Some(now);
                            if tx.send(seen).is_err() {
                                return;
                            }
                            ctx.request_repaint();
                        }
                    }
                }
                if stopped.recv_timeout(EVERY) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
        Self {
            of,
            rx,
            stop: Some(stop),
            thread: Some(thread),
        }
    }
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(t) = self.thread.take() {
            // (A look is some milliseconds.)
            let _ = t.join();
        }
    }
}

/// When and how long the project file and what is written beside it are.
type Written = [Option<(SystemTime, u64)>; 2];

fn written(file: &Path) -> Written {
    let mut wal = file.as_os_str().to_owned();
    wal.push("-wal");
    [file, Path::new(&wal)].map(|f| {
        let m = std::fs::metadata(f).ok()?;
        Some((m.modified().ok()?, m.len()))
    })
}

/// The looking at the project's file, and what it saw last.
#[derive(Default)]
pub struct Watch {
    looking: Option<Looking>,
    last: Option<Seen>,
    /// The lost files *Go on without them…* asks about (none: it does not).
    pub lost: Option<Lost>,
}

/// The question whether to go on without files of an import cut off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lost {
    /// The files, as shown.
    pub files: Vec<String>,
    /// Why it was not done, when asked for.
    pub failed: Option<String>,
}

/// The title of the question.
pub const LOST: &str = "Go on without LiDAR files";

/// The question about lost files, while it is asked: which they are and what
/// follows; done only on its button.
pub fn lost_files_window(ctx: &egui::Context, r: &mut Ready) {
    use ohl_ui::tool_window::{self, Keys, Pressed};
    let Some(lost) = &r.cloud_watch.lost else {
        return;
    };
    let mut pressed = None;
    egui::Window::new(LOST)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_max_width(520.0);
            let (page, anchor) = crate::guides::LOST_FILES;
            let what = format!(
                "The import of {} file(s) was cut off. Their points are not in the project:",
                lost.files.len()
            );
            tool_window::intro(ui, &what, "", LOST, || {
                crate::help::open_section(page, anchor).map(|_| ())
            });
            egui::ScrollArea::vertical()
                .id_salt("lost-files")
                .max_height(180.0)
                .show(ui, |ui| {
                    for f in &lost.files {
                        ui.label(f);
                    }
                });
            ui.label(
                "If you still have them, import them again: nothing is missing then. If they are \
                 lost for good, the checks can go on without them.",
            );
            crate::menu::error_label(
                ui,
                "From then on every result on the points says NOT ALL CHECKED and names these \
                 files, for everyone who opens the project, until they are imported.",
            );
            if let Some(e) = &lost.failed {
                crate::menu::error_label(ui, e);
            }
            pressed = tool_window::buttons(ui, "Go on without them", true, None, Keys::Escape);
        });
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        pressed = Some(Pressed::Cancel);
    }
    match pressed {
        Some(Pressed::Action) => {
            let files = lost.files.clone();
            let done = go_on_without(&r.model, &files);
            match done {
                Ok(()) => {
                    r.cloud_watch.lost = None;
                    crate::cloud_reload::start(ctx, r);
                }
                Err(e) => r.cloud_watch.lost.as_mut().expect("asked").failed = Some(e),
            }
        }
        Some(Pressed::Cancel) => r.cloud_watch.lost = None,
        None => {}
    }
}

/// Writes into the project that `files` are gone on without.
fn go_on_without(model: &Model, files: &[String]) -> Result<(), String> {
    let spec = model.cloud.as_deref().map(ohl_lidar::cloud_spec);
    let (file, name) = spec.unwrap_or((&model.sources.file, None));
    let mut store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
    let cloud = store.cloud(name).map_err(|e| e.to_string())?;
    store
        .go_on_without(&cloud, files)
        .map_err(|e| e.to_string())
}

/// Every frame: takes what was seen of the project's file; an import by
/// another program begun or ended there is dealt with.
pub fn frame(ctx: &egui::Context, r: &mut Ready) {
    let of = (r.model.sources.file.clone(), r.model.cloud.clone());
    let watch = &mut r.cloud_watch;
    if watch.looking.as_ref().is_none_or(|l| l.of != of) {
        // (The one before ends first.)
        watch.looking = None;
        watch.last = None;
        let known = r.model.points_seen.as_ref().filter(|s| s.of == of.1);
        let known = known.map(|s| (s.mark.clone(), s.clouds.clone()));
        watch.looking = Some(Looking::start(ctx, of, known));
    }
    if let Some(seen) = (watch.looking.as_ref()).and_then(|l| l.rx.try_iter().last()) {
        watch.last = Some(seen);
    }
    let m = &r.model;
    // (One's own import, and the reading after it, see to themselves; a
    // reading that failed is asked for again by hand.)
    if m.points_written.is_some() || matches!(m.counts_wait, Some(CountsWait::NotRead { .. })) {
        return;
    }
    let (Some(now), Some(here)) = (&watch.last, &m.points_seen) else {
        return;
    };
    if now.at < here.at || now.of != here.of {
        return;
    }
    if !now.unfinished().is_empty() {
        if now.mark != here.mark {
            let begins = here.unfinished().is_empty();
            r.model.points_seen = Some(now.clone());
            if begins {
                r.model.import_noticed();
                r.clearances.stale = true;
                r.drawings.invalidate_preview();
                let why = r.model.points_not_whole().unwrap_or_default();
                r.status = Some((why, true));
            }
        }
        return;
    }
    let other = match (&here.mark, &now.mark) {
        (Some(a), Some(b)) => a.imported_since(b) || !a.unfinished.is_empty(),
        (None, None) => false,
        _ => true,
    };
    // (Which there are: said and offered where none is read; else offered.)
    let others = now.clouds != here.clouds;
    if other || others && m.cloud.is_none() {
        crate::cloud_reload::start(ctx, r);
    } else if others {
        r.model.points_seen = Some(now.clone());
    }
}
