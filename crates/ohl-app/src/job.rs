// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A computation on its own thread for a window of the Checks menu: its
//! answer, how long it took, a spinner while it runs.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;

#[cfg(test)]
thread_local! {
    /// Tests: every run started from this thread is stopped as it starts,
    /// its answer waited for: one that never looks at its token gives a
    /// result all the same.
    pub static STOP_AT_ONCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What a run started that long ago says of how far it has got (none:
/// nothing yet).
type Told = dyn Fn(Duration) -> Option<crate::check_ui::Progress> + Send;

/// A background computation and its last answer.
pub struct Job<T> {
    running: Option<(Instant, Receiver<Result<T, String>>)>,
    /// The last answer (or why there is none).
    pub result: Option<Result<T, String>>,
    /// How long it took.
    pub took: Option<Duration>,
    /// What the answer was computed from ([`crate::revision`]).
    pub stamp: crate::revision::Stamp,
    /// Counts the answers taken (a new one opens the Results tab,
    /// [`crate::check_ui::tabs`]).
    pub generation: u64,
    /// The run's cancel token: Stop cancels it (a computation that looks
    /// at it ends early; one that does not finishes unseen).
    cancel: Option<ohl_core::budget::CancelToken>,
    /// How much the run under way computes, and the answer taken
    /// (objects × cases, as its window counts them): the next run's time
    /// is estimated from the last one ([`Job::estimate`]).
    pub run_units: usize,
    /// How far the run under way has got, as it says itself
    /// ([`Job::tell`]).
    told: Option<Box<Told>>,
    /// How much the last answer computed (0: not counted).
    pub units: usize,
    /// Its runs give what they have finished when they are stopped: Stop
    /// asks for it and waits ([`Job::end_early`]).
    pub gives_finished: bool,
    /// Stop was pressed on such a run.
    ending: bool,
}

impl<T> Job<T> {
    /// What of `uses`, or of what the window is set to (`asked`: what
    /// [`Job::start_at`] was given, as it is now), changed since the last
    /// answer was computed, in words (`None`: nothing, or no answer).
    pub fn out_of_date(
        &self,
        model: &crate::model::Model,
        uses: crate::revision::Uses,
        asked: impl FnOnce() -> crate::revision::Asked,
    ) -> Option<String> {
        matches!(self.result, Some(Ok(_)))
            .then(|| self.stamp.out_of_date(model, uses, asked))
            .flatten()
    }
}

impl<T> Default for Job<T> {
    fn default() -> Self {
        Self {
            running: None,
            result: None,
            took: None,
            stamp: Default::default(),
            generation: 0,
            cancel: None,
            run_units: 0,
            told: None,
            units: 0,
            gives_finished: false,
            ending: false,
        }
    }
}

impl<T: Send + 'static> Job<T> {
    /// A run asked for before the ground of the LiDAR points and their
    /// number per class are there
    /// ([`crate::model::Model::checks_wait`]): not started (true), however
    /// it was asked for. A result kept stays; without one the reason is the
    /// answer.
    pub fn must_wait(&mut self, model: &crate::model::Model) -> bool {
        let Some(why) = model.checks_wait() else {
            return false;
        };
        if self.result.is_none() {
            self.result = Some(Err(format!("not run: {why}")));
        }
        true
    }

    /// Whether it runs.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether it was started: running, or with an answer (tests).
    #[cfg(test)]
    pub fn started(&self) -> bool {
        self.running() || self.result.is_some()
    }

    /// Runs `work` on its own thread (unless it runs already), on the
    /// model at revision `now`, asked for `asked` (every setting of the
    /// window the answer depends on, [`crate::revision::Asked`]): its
    /// answer is out of date once either changes
    /// ([`crate::revision::Stamp`]).
    pub fn start_at(
        &mut self,
        ctx: &egui::Context,
        now: crate::revision::Revision,
        asked: crate::revision::Asked,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) {
        if self.running.is_some() {
            return;
        }
        self.stamp.started(now, asked);
        self.start(ctx, work);
    }

    /// About how long a run computing `units` takes, s, from the last
    /// answer's time (none before a counted run).
    pub fn estimate(&self, units: usize) -> Option<f64> {
        let took = self.took?.as_secs_f64();
        (self.units > 0 && self.result.as_ref().is_some_and(|r| r.is_ok()))
            .then(|| took * units as f64 / self.units as f64)
    }

    /// Since when it runs.
    pub fn elapsed(&self) -> Option<Duration> {
        self.running.as_ref().map(|(t, _)| t.elapsed())
    }

    /// The next run says how far it has got: asked while it runs, every
    /// frame its footer is drawn.
    pub fn tell(
        &mut self,
        say: impl Fn(Duration) -> Option<crate::check_ui::Progress> + Send + 'static,
    ) {
        if self.running.is_none() {
            self.told = Some(Box::new(say));
        }
    }

    /// How far the run under way has got (none: nothing runs).
    pub fn progress(&self) -> Option<crate::check_ui::Progress> {
        let elapsed = self.elapsed()?;
        if self.ending {
            return Some(crate::check_ui::Progress {
                fraction: None,
                text: "stopping: what is finished is kept…".into(),
            });
        }
        let told = self.told.as_ref().and_then(|say| say(elapsed));
        Some(told.unwrap_or_else(|| crate::check_ui::Progress::elapsed(elapsed)))
    }

    /// A cancel token for the next run ([`Job::start`]): Stop cancels it;
    /// a computation that checks it (a budget's token) ends early.
    pub fn cancel_token(&mut self) -> ohl_core::budget::CancelToken {
        let token = ohl_core::budget::CancelToken::new();
        #[cfg(test)]
        if STOP_AT_ONCE.get() {
            token.cancel();
        }
        // (While one runs none is started: Stop keeps its token.)
        if self.running.is_none() {
            self.cancel = Some(token.clone());
        }
        token
    }

    /// Stops the run (decided 2026-10-27: Stop in every check): its token
    /// cancelled, its answer not waited for; the previous answer stays.
    pub fn stop(&mut self) {
        if let Some(t) = self.cancel.take() {
            t.cancel();
        }
        self.running = None;
        self.told = None;
        self.ending = false;
    }

    /// Stops a run that gives what it has finished
    /// ([`Job::gives_finished`]): its token cancelled, its answer waited
    /// for. One with nothing finished answers with an error: the previous
    /// answer then stays.
    pub fn end_early(&mut self) {
        if let Some(t) = &self.cancel {
            t.cancel();
            self.ending = self.running.is_some();
        }
    }

    /// Runs `work` on its own thread (unless it runs already).
    pub fn start(
        &mut self,
        ctx: &egui::Context,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) {
        if self.running.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(on_ground(work));
            ctx.request_repaint();
        });
        self.running = Some((Instant::now(), rx));
    }

    /// Takes a finished answer.
    pub fn poll(&mut self) {
        let Some((t, rx)) = &self.running else {
            return;
        };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the computation stopped".into()),
        };
        // (Stopped with nothing finished: as if it had not run.)
        if std::mem::take(&mut self.ending) && r.is_err() && matches!(self.result, Some(Ok(_))) {
            self.running = None;
            self.told = None;
            self.cancel = None;
            return;
        }
        self.took = Some(t.elapsed());
        self.units = self.run_units;
        self.stamp.arrived();
        if let Err(e) = &r {
            log::warn!("{e}");
        }
        self.result = Some(r);
        self.running = None;
        self.told = None;
        self.cancel = None;
        self.generation += 1;
    }
}

/// What `work` gives, refused where a piece of the ground it asked about
/// could not be made ([`ohl_terrain::pieces::failures`]): that is no place
/// without ground. Every run that takes a ground goes through it (or
/// [`GroundWatch`]): [`Job::start`], [`crate::survey_io::Job::start`] and
/// the windows with a thread of their own.
pub fn on_ground<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let watch = GroundWatch::begin();
    watch.refuse(work())
}

/// Watches for a piece of a ground that could not be made while a run
/// worked: its answer is then refused. The count is the program's
/// ([`ohl_terrain::pieces::failures`]), not the run's own: a piece of
/// another run's ground failing meanwhile refuses this run as well (the
/// safe side: refused, never taken without its ground; a run's own worker
/// threads, which no per-run mark could follow, are all counted).
#[derive(Clone, Copy, Debug)]
pub struct GroundWatch(usize);

impl GroundWatch {
    /// From now.
    pub fn begin() -> Self {
        Self(ohl_terrain::pieces::failures().0)
    }

    /// Why the answer is refused: a piece could not be made since
    /// [`GroundWatch::begin`]; none otherwise.
    pub fn failed(&self) -> Option<String> {
        let (failed, why) = ohl_terrain::pieces::failures();
        (failed > self.0).then(|| format!("the ground could not be made: {why}"))
    }

    /// `answer`, or the refusal ([`GroundWatch::failed`]).
    pub fn refuse<T>(&self, answer: Result<T, String>) -> Result<T, String> {
        let answer = answer?;
        match self.failed() {
            Some(why) => Err(why),
            None => Ok(answer),
        }
    }
}

/// Text for a value in a table, `-` without one.
pub fn or_dash(v: Option<f64>, digits: usize) -> String {
    v.map_or("-".into(), |v| format!("{v:.digits$}"))
}

/// A weather case chooser: `case` indexes the model's cases.
pub fn case_combo(ui: &mut egui::Ui, id: &str, names: &[String], case: &mut usize) {
    if names.is_empty() {
        return;
    }
    *case = (*case).min(names.len() - 1);
    egui::ComboBox::from_id_salt(id)
        .selected_text(names[*case].as_str())
        .width(180.0)
        .show_ui(ui, |ui| {
            for (k, n) in names.iter().enumerate() {
                ui.selectable_value(case, k, n);
            }
        });
}

/// Saves `bytes` where the user says, `name` proposed: what it came to and
/// whether it failed (none: no place chosen).
pub fn save_bytes(name: &str, bytes: &[u8]) -> Option<(String, bool)> {
    save_file(name, |path| {
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    })
}

/// [`save_bytes`] of a file that `write` writes itself (what it says of an
/// error names the file).
pub fn save_file(
    name: &str,
    write: impl FnOnce(&std::path::Path) -> Result<(), String>,
) -> Option<(String, bool)> {
    let ext = name.rsplit('.').next().unwrap_or_default();
    let path = rfd::FileDialog::new()
        .add_filter(ext.to_uppercase(), &[ext])
        .set_file_name(name)
        .save_file()?;
    Some(match write(&path) {
        Ok(()) => (format!("wrote {}", path.display()), false),
        Err(e) => (e, true),
    })
}

/// Saves `text` to a CSV file chosen by the user.
pub fn save_csv(name: &str, text: &str) {
    save_csv_with(name, |out| out.write_all(text.as_bytes()));
}

/// Saves what `write` writes, a piece at a time, to a CSV file chosen by
/// the user.
pub fn save_csv_with(
    name: &str,
    write: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>,
) {
    let to = |path: &std::path::Path| {
        use std::io::Write as _;
        let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
        write(&mut out)?;
        out.flush()
    };
    if let Some(path) = rfd::FileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name(name)
        .save_file()
        && let Err(e) = to(&path)
    {
        log::warn!("{}: {e}", path.display());
    }
}
