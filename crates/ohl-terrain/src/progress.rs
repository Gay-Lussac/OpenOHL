// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The progress of a long job on a surface (an import, a triangulation, a
//! surface read): its **stage** in words, how much of the stage is done
//! where that can be measured (bytes read, points triangulated), and a
//! **Stop** asked by the user. The job writes it, a window reads it from
//! another thread; updates are atomic counters, made every few thousand
//! lines or points (their cost is not measurable against the work).
//!
//! A stage without a measure (a plugin's reader, a bulk triangulation,
//! storing) says so: no share is shown for it, only its time.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::TerrainError;

/// Lines (or items) between two updates of a reader's progress and two
/// looks at Stop.
pub const EVERY: usize = 4096;

/// What a stopped job says: nothing of it was kept.
pub const STOPPED: &str = "stopped: nothing was kept";

/// Where `part` (a slice of `text`) starts in it, bytes.
pub fn offset(text: &str, part: &str) -> u64 {
    (part.as_ptr() as usize).saturating_sub(text.as_ptr() as usize) as u64
}

/// A job's progress, shared between the job and a window.
#[derive(Debug)]
pub struct Progress {
    stage: Mutex<Stage>,
    done: AtomicU64,
    total: AtomicU64,
    /// [`RUNNING`], [`STOP_ASKED`] or [`KEEPING`]: one value, so that a
    /// Stop asked as the job starts keeping is either taken or refused,
    /// never both.
    state: AtomicU8,
}

const RUNNING: u8 = 0;
const STOP_ASKED: u8 = 1;
const KEEPING: u8 = 2;

/// A stage of a job: its name, the unit of its measure, since when.
#[derive(Debug, Clone)]
struct Stage {
    name: String,
    unit: &'static str,
    started: Instant,
    /// The stages before it and their times.
    before: Vec<(String, Duration)>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            stage: Mutex::new(Stage {
                name: "starting".into(),
                unit: "",
                started: Instant::now(),
                before: Vec::new(),
            }),
            done: AtomicU64::new(0),
            total: AtomicU64::new(0),
            state: AtomicU8::new(RUNNING),
        }
    }
}

/// What a window shows of a [`Progress`].
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// The stage, in words ("reading the file").
    pub stage: String,
    /// Its unit ("bytes", "points"; empty: no measure).
    pub unit: &'static str,
    /// Done of the stage, in its unit.
    pub done: u64,
    /// The stage's whole, in its unit (`None`: not measured).
    pub total: Option<u64>,
    /// Time in the stage.
    pub in_stage: Duration,
    /// Whether Stop may still be asked (nothing kept yet).
    pub stoppable: bool,
    /// Whether Stop was asked.
    pub stopping: bool,
}

impl Seen {
    /// The share of the stage done, 0 to 1 (`None`: not measured).
    pub fn fraction(&self) -> Option<f32> {
        self.total
            .filter(|t| *t > 0)
            .map(|t| (self.done as f64 / t as f64).clamp(0.0, 1.0) as f32)
    }

    /// The time left in the stage at the rate measured so far (`None`:
    /// not measured, or too early to say: under 2 % done or 0.3 s).
    pub fn left(&self) -> Option<Duration> {
        let f = f64::from(self.fraction()?);
        if f < 0.02 || self.in_stage < Duration::from_millis(300) {
            return None;
        }
        Some(self.in_stage.mul_f64((1.0 - f) / f))
    }
}

impl Progress {
    /// A new stage: `name` in words, measured in `unit` up to `total`
    /// (`None`: not measured); done back to 0.
    pub fn stage(&self, name: impl Into<String>, unit: &'static str, total: Option<u64>) {
        let mut s = self.stage.lock().unwrap_or_else(|e| e.into_inner());
        let was = std::mem::replace(&mut s.name, name.into());
        let took = s.started.elapsed();
        s.before.push((was, took));
        s.unit = unit;
        s.started = Instant::now();
        self.total.store(total.unwrap_or(0), Ordering::Relaxed);
        self.done.store(0, Ordering::Relaxed);
    }

    /// Done of the stage so far (never less than said before: the bar
    /// only moves on).
    pub fn set(&self, done: u64) {
        self.done.fetch_max(done, Ordering::Relaxed);
    }

    /// `n` more done.
    pub fn add(&self, n: u64) {
        self.done.fetch_add(n, Ordering::Relaxed);
    }

    /// The stage's whole is known only now (`unit`, `total`): a reader
    /// measures the text it is given.
    pub fn measure(&self, unit: &'static str, total: u64) {
        self.stage.lock().unwrap_or_else(|e| e.into_inner()).unit = unit;
        self.total.store(total, Ordering::Relaxed);
    }

    /// Asks the job to stop; refused (false) once it keeps what it made
    /// ([`Progress::keeping`]).
    pub fn stop(&self) -> bool {
        matches!(
            self.state
                .compare_exchange(RUNNING, STOP_ASKED, Ordering::SeqCst, Ordering::SeqCst),
            Ok(_) | Err(STOP_ASKED)
        )
    }

    /// Whether Stop was asked (and taken).
    pub fn stopped(&self) -> bool {
        self.state.load(Ordering::Relaxed) == STOP_ASKED
    }

    /// `Err(Stopped)` when Stop was asked: the job ends there.
    pub fn check(&self) -> Result<(), TerrainError> {
        if self.stopped() {
            Err(TerrainError::Stopped)
        } else {
            Ok(())
        }
    }

    /// From here on the job keeps what it made (stores it): Stop is no
    /// longer taken. `Err(Stopped)` when it was asked before: the job
    /// ends without keeping anything.
    pub fn keeping(&self) -> Result<(), TerrainError> {
        match self
            .state
            .compare_exchange(RUNNING, KEEPING, Ordering::SeqCst, Ordering::SeqCst)
        {
            Ok(_) | Err(KEEPING) => Ok(()),
            Err(_) => Err(TerrainError::Stopped),
        }
    }

    /// What a window shows.
    pub fn seen(&self) -> Seen {
        let s = self.stage.lock().unwrap_or_else(|e| e.into_inner());
        let total = self.total.load(Ordering::Relaxed);
        Seen {
            stage: s.name.clone(),
            unit: s.unit,
            done: self.done.load(Ordering::Relaxed),
            total: (total > 0).then_some(total),
            in_stage: s.started.elapsed(),
            stoppable: self.state.load(Ordering::Relaxed) != KEEPING,
            stopping: self.stopped(),
        }
    }

    /// The stages gone through and their times (the last one, under way,
    /// up to now).
    pub fn stages(&self) -> Vec<(String, Duration)> {
        let s = self.stage.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<(String, Duration)> = s.before.iter().skip(1).cloned().collect();
        out.push((s.name.clone(), s.started.elapsed()));
        out
    }

    /// The stage made to have started `ago` before now (the window's
    /// pictures and tests: a fixed time).
    pub fn started_ago(&self, ago: Duration) {
        let mut s = self.stage.lock().unwrap_or_else(|e| e.into_inner());
        s.started = Instant::now().checked_sub(ago).unwrap_or(s.started);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write;

    /// A grid of `n` × `n` points as survey text, OBJ and LandXML.
    fn texts(n: usize) -> [String; 3] {
        let (mut points, mut obj, mut xml) = (String::new(), String::new(), String::new());
        xml.push_str(
            "<LandXML><Surfaces><Surface name=\"g\"><Definition surfType=\"TIN\"><Pnts>\n",
        );
        for i in 0..n {
            for j in 0..n {
                let (x, y, z) = (i as f64, j as f64, (i + j) as f64 * 0.1);
                writeln!(points, "{x} {y} {z}").unwrap();
                writeln!(obj, "v {x} {y} {z}").unwrap();
                writeln!(xml, "<P id=\"{}\">{y} {x} {z}</P>", i * n + j + 1).unwrap();
            }
        }
        xml.push_str("</Pnts><Faces>\n");
        for i in 0..n - 1 {
            for j in 0..n - 1 {
                let a = i * n + j + 1;
                writeln!(obj, "f {a} {} {}", a + n, a + 1).unwrap();
                writeln!(xml, "<F>{a} {} {}</F>", a + n, a + 1).unwrap();
            }
        }
        xml.push_str("</Faces></Definition></Surface></Surfaces></LandXML>\n");
        [points, obj, xml]
    }

    /// Each reader says its progress in bytes, only ever more, up to the
    /// whole text (the share 1) once read.
    #[test]
    fn every_reader_reports_its_progress_up_to_the_whole() {
        let texts = texts(300);
        for (k, text) in texts.iter().enumerate() {
            let p = Progress::default();
            p.stage("reading", "", None);
            let seen = std::thread::scope(|s| {
                let watcher = s.spawn(|| {
                    let mut seen = Vec::new();
                    while seen.last() != Some(&(text.len() as u64)) && seen.len() < 1_000_000 {
                        seen.push(p.seen().done);
                        std::thread::yield_now();
                    }
                    seen
                });
                match k {
                    0 => assert_eq!(crate::read_points_watched(text, &p).unwrap().len(), 90_000),
                    1 => {
                        crate::formats::read_obj_watched(text, "g", &p).unwrap();
                    }
                    _ => {
                        crate::formats::read_landxml_watched(text, &p).unwrap();
                    }
                }
                watcher.join().unwrap()
            });
            assert!(seen.windows(2).all(|w| w[0] <= w[1]), "reader {k}");
            let last = p.seen();
            assert_eq!(last.unit, "bytes");
            assert_eq!(last.total, Some(text.len() as u64));
            assert_eq!(last.fraction(), Some(1.0), "reader {k}");
        }
    }

    /// A Stop asked ends a reader with nothing read; once a job keeps
    /// what it made, Stop is refused, and a Stop asked before keeping
    /// wins over it.
    #[test]
    fn stop_ends_a_reader_and_is_refused_once_keeping() {
        let [points, obj, xml] = texts(20);
        let p = Progress::default();
        assert!(p.stop());
        assert_eq!(
            crate::read_points_watched(&points, &p),
            Err(TerrainError::Stopped)
        );
        assert!(crate::formats::read_obj_watched(&obj, "g", &p).is_err());
        assert!(crate::formats::read_landxml_watched(&xml, &p).is_err());
        assert_eq!(p.keeping(), Err(TerrainError::Stopped));
        assert_eq!(TerrainError::Stopped.to_string(), STOPPED);
        let q = Progress::default();
        assert!(q.seen().stoppable);
        q.keeping().unwrap();
        assert!(!q.stop());
        assert!(!q.stopped() && !q.seen().stoppable);
    }

    /// The time left: none until 2 % is done, then from the rate.
    #[test]
    fn the_time_left_follows_the_rate() {
        let p = Progress::default();
        p.stage("reading the file", "bytes", Some(1000));
        p.started_ago(Duration::from_secs(10));
        p.set(10);
        assert_eq!(p.seen().left(), None);
        p.set(250);
        let left = p.seen().left().unwrap().as_secs_f64();
        assert!((left - 30.0).abs() < 0.5, "{left}");
        p.stage("triangulating", "", None);
        assert_eq!(p.seen().fraction(), None);
        let stages: Vec<String> = p.stages().into_iter().map(|s| s.0).collect();
        assert_eq!(stages, ["reading the file", "triangulating"]);
    }
}
