// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A layout run's progress, and its Cancel** (O44, decided 2026-12-11:
//! "give estimates of time … without a loading bar"): what a run of the
//! joint layout has done so far, read from another thread while it works,
//! and a request to stop it.
//!
//! A run lays the joints out in **passes** (the tower laid out, then again
//! with the turns weighed, the clash rounds' joints planned again, the
//! plates' thickness by the checks…): each pass plans its joints side by
//! side on the machine's cores (the plans kept: `memo.rs`), and two layouts may work
//! beside each other, so what is said here is the step and how many joint
//! plans were tried, no share. The caller makes a [`Progress`], watches
//! it on the thread the run is made on ([`watch`]; the threads the run
//! starts take it with them) and reads it ([`Progress::now`]) from its
//! own.
//!
//! **Cancel** ([`Progress::cancel`]): the next joint planned stops the run
//! — on every thread of it — by unwinding with [`Cancelled`] (not a
//! panic: no message); [`catch`] turns that into an `Err`. Nothing the run
//! made is kept: it works on a copy of the file, and the copy is dropped.
//! Without a watch nothing is counted and a run cannot be cancelled: as
//! before.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

/// A run's progress, shared between the run and whoever reads it.
#[derive(Debug)]
pub struct Progress {
    started: Instant,
    /// Joint plans worked out in all (every pass).
    planned: AtomicUsize,
    cancel: AtomicBool,
    /// The caller's words for each step so far and when it started, seconds
    /// (none: the layout alone).
    steps: Mutex<Vec<(String, f64)>>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            planned: AtomicUsize::new(0),
            cancel: AtomicBool::new(false),
            steps: Mutex::new(Vec::new()),
        }
    }
}

/// What a run has done, read at one moment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Now {
    /// Seconds since the run started.
    pub seconds: f64,
    /// Joint plans worked out in all: a run plans a joint many times, and
    /// may lay out twice side by side, so this is no share of the run.
    pub planned: usize,
    /// The caller's words for the step it is at (empty: none).
    pub step: String,
    /// Cancel asked.
    pub cancelled: bool,
}

/// The run was cancelled ([`Progress::cancel`]): the payload it unwinds
/// with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

impl Progress {
    /// A new run's progress (its clock starts now).
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// What the run has done so far.
    pub fn now(&self) -> Now {
        Now {
            seconds: self.started.elapsed().as_secs_f64(),
            planned: self.planned.load(Ordering::Relaxed),
            step: self
                .steps
                .lock()
                .ok()
                .and_then(|s| s.last().map(|x| x.0.clone()))
                .unwrap_or_default(),
            cancelled: self.cancel.load(Ordering::Relaxed),
        }
    }

    /// Asks the run to stop: it does at the next joint it plans.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Whether Cancel was asked.
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// The caller's words for the step it is at (shown with the counts).
    pub fn set_step(&self, words: &str) {
        let at = self.started.elapsed().as_secs_f64();
        if let Ok(mut s) = self.steps.lock() {
            s.push((words.to_owned(), at));
        }
    }

    /// Each step so far and how long it took, seconds (the last one until
    /// now).
    pub fn steps(&self) -> Vec<(String, f64)> {
        let now = self.started.elapsed().as_secs_f64();
        let s = self.steps.lock().map(|s| s.clone()).unwrap_or_default();
        (0..s.len())
            .map(|k| {
                let end = s.get(k + 1).map_or(now, |x| x.1);
                (s[k].0.clone(), end - s[k].1)
            })
            .collect()
    }

    /// A joint is planned; unwinds with [`Cancelled`] when
    /// Cancel was asked.
    pub(crate) fn planned_one(&self) {
        self.planned.fetch_add(1, Ordering::Relaxed);
        self.stop_if_asked();
    }

    /// Unwinds with [`Cancelled`] when Cancel was asked.
    pub(crate) fn stop_if_asked(&self) {
        if self.cancelled() {
            std::panic::resume_unwind(Box::new(Cancelled));
        }
    }
}

thread_local! {
    /// The progress watched on this thread.
    static WATCHED: RefCell<Option<Arc<Progress>>> = const { RefCell::new(None) };
}

/// While it lives, `p` is watched on this thread ([`watch`]).
pub struct Watch {
    before: Option<Arc<Progress>>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let before = self.before.take();
        WATCHED.with(|w| *w.borrow_mut() = before);
    }
}

/// The runs made on this thread while the guard lives count into `p` and
/// stop when it is cancelled.
#[must_use = "watched only while the guard lives"]
pub fn watch(p: &Arc<Progress>) -> Watch {
    let before = WATCHED.with(|w| w.borrow_mut().replace(Arc::clone(p)));
    Watch { before }
}

/// The progress watched on this thread (for a thread the run starts to
/// take with it).
pub(crate) fn current() -> Option<Arc<Progress>> {
    WATCHED.with(|w| w.borrow().clone())
}

/// The words for the step a run watched here is at (shown with its counts);
/// a Cancel stops it here too. Without a watch: nothing.
pub fn step(words: &str) {
    stop_if_asked();
    if let Some(p) = current() {
        p.set_step(words);
    }
}

/// Unwinds with [`Cancelled`] when the progress watched here was
/// cancelled.
pub(crate) fn stop_if_asked() {
    // (The borrow ends before the unwind: the guard's drop takes it.)
    let asked = WATCHED.with(|w| w.borrow().as_ref().is_some_and(|p| p.cancelled()));
    if asked {
        std::panic::resume_unwind(Box::new(Cancelled));
    }
}

/// `f`, with a cancel ([`Cancelled`]) as `Err(None)` and any other panic
/// as `Err(Some(its words))`.
pub fn catch<R>(f: impl FnOnce() -> R) -> Result<R, Option<String>> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => Ok(r),
        Err(e) if e.is::<Cancelled>() => Err(None),
        Err(e) => Err(Some(
            e.downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "the layout stopped (a fault in the program)".into()),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Counted while watched; cancel unwinds without a panic message and
    /// `catch` says so; nothing counted outside a watch.
    #[test]
    fn counts_and_cancels() {
        let p = Progress::new();
        step("outside");
        assert_eq!(p.now().step, "");
        {
            let _w = watch(&p);
            step("the joints laid out");
            current().unwrap().planned_one();
            stop_if_asked();
        }
        let n = p.now();
        assert_eq!(n.planned, 1);
        assert_eq!(n.step, "the joints laid out");
        let steps = p.steps();
        assert_eq!(steps.len(), 1);
        assert!(steps[0].1 <= p.now().seconds);
        assert!(current().is_none());
        p.cancel();
        let r = catch(|| {
            let _w = watch(&p);
            stop_if_asked();
            1
        });
        assert_eq!(r, Err(None));
        assert!(current().is_none(), "the guard's drop ran on the unwind");
        assert_eq!(catch(|| 2), Ok(2));
        assert_eq!(
            catch(|| -> i32 { panic!("boom") }),
            Err(Some("boom".to_owned()))
        );
    }
}
