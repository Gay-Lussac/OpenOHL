// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The points per class of a large point cloud, read in the background
//! after the opening (roadmap O52): they are summed from the list of the
//! cloud's blocks, which grows with the points. A file of before
//! 2026-12-18 gets the index of its blocks first, once.
//!
//! What needs them waits for them and says so
//! ([`crate::model::Model::counts_wait`]): no check runs before
//! ([`crate::model::Model::checks_wait`]: its withheld points and its time
//! limit come from them), the lists of the classes say that they are being
//! counted. The counts are of one state of the file; where points changed
//! while they were read, they are read again. Closing the project stops the
//! reading: its thread ends and lets go of the file before the next one is
//! opened.

use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_core::budget::CancelToken;
use ohl_pointcloud::{Counts, Interrupter};

use crate::app::Ready;
use crate::model::Model;

/// The points per class that are not known yet ([`Model::counts_wait`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountsWait {
    /// The index of the cloud's blocks is being made in the project file
    /// (once, a file of before 2026-12-18): nothing else is written to it
    /// meanwhile.
    Indexing,
    /// The points are being counted.
    Counting,
    /// They could not be counted: why.
    Failed(String),
    /// The points themselves could not be read again after they changed:
    /// those here are of before.
    NotRead {
        /// Why.
        why: String,
        /// *Read again* was asked for ([`crate::cloud_reload::frame`]).
        again: bool,
    },
}

impl CountsWait {
    /// What is said where they are needed.
    pub fn words(&self) -> String {
        match self {
            Self::Indexing => "the index of the project's LiDAR blocks is being made (once)".into(),
            Self::Counting => "the LiDAR points are still being counted by class".into(),
            Self::Failed(e) => format!("the LiDAR points could not be counted by class: {e}"),
            Self::NotRead { why, .. } => format!(
                "the LiDAR points shown are of before the last change: they could not be read \
                 again ({why}); Read again in the status bar"
            ),
        }
    }
}

/// What waits for the points per class (on hover).
const HELP: &str = "The checks and the lists of the LiDAR classes wait for the points of each \
     class, and the 3D view for its points. Moving the views, selecting and choosing the routes \
     worked on do not wait.";

impl Model {
    /// Whether the points per class are being read.
    pub fn counts_pending(&self) -> bool {
        matches!(
            self.counts_wait,
            Some(CountsWait::Indexing | CountsWait::Counting)
        )
    }

    /// Why nothing can be written to the project now: the index of its
    /// LiDAR blocks is being made. None: it can.
    pub fn index_being_made(&self) -> Option<String> {
        (self.counts_wait == Some(CountsWait::Indexing)).then(|| {
            format!(
                "{}; nothing is written to the project until it is there",
                CountsWait::Indexing.words()
            )
        })
    }

    /// Why no check may run now: the ground of the LiDAR points is not
    /// there ([`Model::ground_waits`]), or files of an import are not in
    /// yet ([`Model::points_not_whole`]), or the points per class are not
    /// known yet: what a check says of its withheld points, and how long
    /// it may take, come from them. Nor where the class scheme meant does
    /// not read ([`Model::scheme_failed`]): a rule would look at other
    /// classes than its own. None: nothing is waited for.
    pub fn checks_wait(&self) -> Option<String> {
        self.ground_waits()
            .or_else(|| self.points_not_whole())
            .or_else(|| {
                (self.ground_points_changed()).then(|| crate::model::GroundWait::Making.words())
            })
            .or_else(|| self.counts_wait.as_ref().map(CountsWait::words))
            .or_else(|| self.scheme_not_read())
    }

    /// That the class scheme of the LiDAR points and of the survey's codes
    /// does not read, and what to do. None: it does, or there are none.
    pub fn scheme_not_read(&self) -> Option<String> {
        let why = self.scheme_failed.as_ref()?;
        (self.cloud.is_some() || self.survey.is_some()).then(|| {
            format!(
                "{why}. Which classes a rule looks at is not known, so no check runs. Open a \
                 scheme in Project › Terrain › Survey data › Class colours…, or keep the one \
                 shown there with Save as…"
            )
        })
    }

    /// Takes the points per class.
    fn take_counts(&mut self, counts: Counts) {
        self.class_counts = counts.classes;
        self.withheld_counts = counts.withheld;
        self.counts_wait = None;
    }

    /// Reads the points per class now, where they are waited for (tests:
    /// a model without its window).
    #[cfg(test)]
    pub fn read_counts_now(&mut self) {
        if self.counts_wait.is_none() {
            return;
        }
        let spec = self.cloud.clone().unwrap();
        let (tx, rx) = channel();
        let (stop, at) = (CancelToken::new(), Mutex::default());
        read(&spec, &stop, &at, &tx, &|| {});
        let counts = rx.try_iter().find_map(|s| match s {
            Said::Counted(c) => Some(c.unwrap()),
            Said::Indexed(_) => None,
        });
        self.take_counts(counts.unwrap());
    }
}

/// What the reading says.
enum Said {
    /// The index of the blocks is there, or could not be made (why).
    Indexed(Result<Duration, String>),
    /// The points per class.
    Counted(Result<Counts, String>),
}

/// Reads the points per class of the cloud `spec`, its index of blocks made
/// first where the file has none. `at` holds what ends a statement under
/// way; `stop` is looked at before each.
fn read(
    spec: &str,
    stop: &CancelToken,
    at: &Mutex<Option<Interrupter>>,
    said: &Sender<Said>,
    tell: &dyn Fn(),
) {
    let say = |s: Said| {
        let _ = said.send(s);
        tell();
    };
    let counted = || -> Result<Counts, String> {
        let stopped = || {
            if stop.is_cancelled() {
                Err("stopped".to_owned())
            } else {
                Ok(())
            }
        };
        let (file, name) = ohl_lidar::cloud_spec(spec);
        if !file.is_file() {
            // (None is made by asking.)
            return Err(format!("{} is not there", file.display()));
        }
        let store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
        *at.lock().unwrap_or_else(|e| e.into_inner()) = Some(store.interrupter());
        if !store.has_index().map_err(|e| e.to_string())? {
            stopped()?;
            let t = Instant::now();
            let made = store.index_blocks();
            stopped()?;
            say(Said::Indexed(
                made.map(|_| t.elapsed()).map_err(|e| e.to_string()),
            ));
        }
        let cloud = store.cloud(name).map_err(|e| e.to_string())?;
        stopped()?;
        store.counts(&cloud).map_err(|e| e.to_string())
    };
    let counts = counted();
    say(Said::Counted(counts));
}

/// The reading under way.
struct Run {
    /// The cloud, and the revision of its points when the reading began.
    of: (String, u64),
    stop: CancelToken,
    at: Arc<Mutex<Option<Interrupter>>>,
    rx: Receiver<Said>,
    thread: Option<std::thread::JoinHandle<()>>,
    started: Instant,
}

/// How long the end of a stopped reading is waited for: its statement ends
/// in milliseconds; one that waits for another program writing the file
/// ends on its own later.
const END_MOST: Duration = Duration::from_secs(2);

impl Drop for Run {
    /// Stops it and waits for its thread, so that its connection to the
    /// file is closed.
    fn drop(&mut self) {
        self.stop.cancel();
        let Some(thread) = self.thread.take() else {
            return;
        };
        let t = Instant::now();
        while !thread.is_finished() {
            // (Again and again: a statement begun just after the last one
            // was ended is ended too.)
            if let Some(i) = &*self.at.lock().unwrap_or_else(|e| e.into_inner()) {
                i.interrupt();
            }
            if t.elapsed() > END_MOST {
                log::warn!("counting the LiDAR points: still ending after {END_MOST:?}");
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let _ = thread.join();
    }
}

/// The reading of the points per class of the project open.
#[derive(Default)]
pub struct Reading {
    run: Option<Run>,
}

#[cfg(test)]
thread_local! {
    /// Tests: no reading is begun on this thread's windows while set.
    pub static HOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Reading {
    fn start(&mut self, ctx: &egui::Context, of: (String, u64)) {
        #[cfg(test)]
        if HOLD.get() {
            return;
        }
        let (tx, rx) = channel();
        let (stop, at) = (CancelToken::new(), Arc::new(Mutex::new(None)));
        let (spec, s, a, ctx) = (of.0.clone(), stop.clone(), at.clone(), ctx.clone());
        let thread = std::thread::spawn(move || {
            read(&spec, &s, &a, &tx, &|| ctx.request_repaint());
        });
        self.run = Some(Run {
            of,
            stop,
            at,
            rx,
            thread: Some(thread),
            started: Instant::now(),
        });
    }

    /// Stops the reading (the project is closed): its thread has ended
    /// after it.
    pub fn stop(&mut self) {
        self.run = None;
    }

    /// Whether it runs (tests).
    #[cfg(test)]
    pub fn running(&self) -> bool {
        self.run.is_some()
    }
}

/// Every frame: begins the reading where the points per class are waited
/// for, takes what it says.
pub fn frame(ctx: &egui::Context, r: &mut Ready) {
    if !r.model.counts_pending() {
        r.cloud_counts.stop();
        return;
    }
    let Some(spec) = r.model.cloud.clone() else {
        r.cloud_counts.stop();
        r.model.counts_wait = None;
        return;
    };
    let of = (spec, r.model.revisions.points);
    let Some(run) = &r.cloud_counts.run else {
        r.cloud_counts.start(ctx, of);
        return;
    };
    let counted = loop {
        match run.rx.try_recv() {
            Ok(Said::Indexed(made)) => {
                r.model.counts_wait = Some(CountsWait::Counting);
                let said = match made {
                    Ok(t) => format!("the point cloud's index of blocks made in {t:.1?} (once)"),
                    Err(e) => format!(
                        "the point cloud's blocks are looked up without their index ({e}): \
                         slower on a large cloud"
                    ),
                };
                log::info!("{said}");
                r.model.log.push(said);
            }
            Ok(Said::Counted(c)) => break c,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => break Err("the work stopped".into()),
        }
    };
    // Points changed, or another cloud, while they were read: these may be
    // of before or after; read again.
    if run.of != of {
        r.model.counts_wait = Some(CountsWait::Counting);
        r.cloud_counts.start(ctx, of);
        return;
    }
    let took = run.started.elapsed();
    r.cloud_counts.stop();
    match counted {
        Ok(c) => {
            let said = format!(
                "the LiDAR points counted by class in {took:.1?}: {} in {} classes",
                c.classes.iter().map(|c| c.1).sum::<u64>(),
                c.classes.len()
            );
            log::info!("{said}");
            r.model.log.push(said);
            r.model.take_counts(c);
        }
        Err(e) => {
            let wait = CountsWait::Failed(e);
            r.status = Some((wait.words(), true));
            r.model.counts_wait = Some(wait);
        }
    }
    ctx.request_repaint();
}

/// The status bar's part: what is being read, or why it could not be, with
/// *Read again*.
pub fn status(ui: &mut egui::Ui, r: &mut Ready) {
    let model = &mut r.model;
    if let Some(why) = model.scheme_not_read() {
        ui.separator();
        crate::menu::error_label(ui, egui::RichText::new("class scheme not read").small())
            .on_hover_text(why);
    }
    if let Some(why) = model.points_not_whole() {
        ui.separator();
        crate::menu::error_label(ui, egui::RichText::new("LiDAR points not whole").small())
            .on_hover_text(why);
        if ui
            .add_enabled(
                model.import_cut_off(),
                egui::Button::new("Go on without them…").small(),
            )
            .on_hover_text(
                "Files of an import cut off that are lost for good: names them and asks before \
                 anything is done",
            )
            .on_disabled_hover_text(
                "Possible three hours after the import began or its last file went in: until \
                 then it may still be under way in another window or another program",
            )
            .clicked()
        {
            let seen = model.points_seen.as_ref().and_then(|s| s.mark.as_ref());
            r.cloud_watch.lost = seen.map(|m| crate::cloud_watch::Lost {
                files: m.unfinished.clone(),
                failed: None,
            });
        }
    }
    if let Some(note) = ohl_pointcloud::importing::without_note(model.points_missing()) {
        ui.separator();
        crate::menu::error_label(ui, egui::RichText::new("LiDAR files missing").small())
            .on_hover_text(note);
    }
    if let Some(written) = model.points_written {
        ui.separator();
        ui.spinner();
        ui.label(egui::RichText::new(format!("{}…", written.words())).small())
            .on_hover_text(
                "No check, drawing, report or edit runs meanwhile: the points here are of before",
            );
        return;
    }
    let Some(wait) = &model.counts_wait else {
        return;
    };
    ui.separator();
    let hover = format!("{}. {HELP}", wait.words());
    match wait {
        CountsWait::Indexing | CountsWait::Counting => {
            ui.spinner();
            let said = if *wait == CountsWait::Indexing {
                "making the index of the LiDAR blocks (once)…"
            } else {
                "counting the LiDAR points…"
            };
            ui.label(egui::RichText::new(said).small())
                .on_hover_text(hover);
        }
        CountsWait::Failed(_) => {
            crate::menu::error_label(ui, egui::RichText::new("LiDAR points not counted").small())
                .on_hover_text(hover);
            if ui
                .small_button("Read again")
                .on_hover_text("Counts the LiDAR points by class again")
                .clicked()
            {
                model.counts_wait = Some(CountsWait::Counting);
            }
        }
        CountsWait::NotRead { why, .. } => {
            crate::menu::error_label(ui, egui::RichText::new("LiDAR points not read").small())
                .on_hover_text(hover);
            if ui
                .small_button("Read again")
                .on_hover_text("Reads the project's LiDAR points again")
                .clicked()
            {
                let why = why.clone();
                model.counts_wait = Some(CountsWait::NotRead { why, again: true });
            }
        }
    }
}

/// The points per class are known, or why not: what cannot begin without
/// them ([`Model::counts_wait`]).
pub fn known(model: &Model) -> Result<(), String> {
    model
        .counts_wait
        .as_ref()
        .map_or(Ok(()), |w| Err(w.words()))
}

/// Where the points per class would be listed: that they are not known yet,
/// and why. Whether it was said (they are not).
pub fn said_instead(ui: &mut egui::Ui, model: &Model) -> bool {
    let Some(wait) = &model.counts_wait else {
        return false;
    };
    ui.horizontal_wrapped(|ui| {
        if matches!(wait, CountsWait::Failed(_) | CountsWait::NotRead { .. }) {
            crate::menu::error_label(ui, wait.words());
        } else {
            ui.spinner();
            ui.label(format!("{}…", wait.words()));
        }
    });
    true
}
