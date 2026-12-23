// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Construction outputs of a line (roadmap O30): what the stringing crew
//! takes to the field, from the line's own solves — post-processing only,
//! no calculation of its own besides the formulas said in each module
//! (`docs/theory/sagtension.md`, "Construction outputs").
//!
//! - [`chart`]: **stringing charts** for chosen sections over a range of
//!   temperatures, in the states asked (initial in the blocks as the
//!   section window's Sagging panel gives it; initial, final after creep
//!   and final after load as the line is solved): per span the sag, the
//!   horizontal tension, the catenary constant and the return times of
//!   two numbers of waves; the ruling span of each section.
//! - [`pull`]: **clipping offsets for one pull** through consecutive
//!   sections of one wire: per structure the offset of the clamp from the
//!   mark at the block, the sign said, and their total.
//! - [`pick`]: which sections a range of structures or a pull takes.
//! - [`report`]: both as CSV and as one printable HTML page.
//!
//! Every value is the solve's as it is: the same numbers the Sagging panel
//! ([`ohl_line::sagging::sagging_table`]) and the line's solve
//! ([`ohl_line::solve::solve_section`]) give for one temperature.

pub mod chart;
pub mod legs;
pub mod pick;
pub mod pull;
pub mod report;
pub mod stakes;
pub mod staking_report;

/// How the sections `ids` lie in the blocks, as said with their tables: the
/// option of the first one's own routes' parameters, else the line's.
pub(crate) fn blocks_of(line: &ohl_line::Line, ids: &[String]) -> ohl_line::InTheBlocks {
    let first = (ids.first()).and_then(|id| line.sections.iter().find(|s| s.id == *id));
    let own = first.and_then(|s| line.for_section_alone(s));
    own.as_deref().unwrap_or(line).solver.blocks
}

/// The threads a long run uses by default: half the computer's (at least
/// one), the other half left to the user's work.
pub fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1))
}

/// Runs `work` on each of `items` on `threads` threads (in the order of
/// `items` when one), the answers in the order of `items`; `done` is
/// called with the count finished after each. Each thread's whole run
/// goes through `around` (e.g. [`ohl_line::lookups::indexed`]: the
/// line's lookups made once per thread, not once per item). Also the
/// reports' (`ohl_reports`: the sections of a line summary).
pub fn parallel<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    around: &(dyn Fn(&mut dyn FnMut()) + Sync),
    work: &(dyn Fn(&T) -> R + Sync),
    done: &(dyn Fn(usize) + Sync),
) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let threads = threads.min(items.len()).max(1);
    if threads == 1 {
        let mut out = Vec::with_capacity(items.len());
        around(&mut || {
            for (k, x) in items.iter().enumerate() {
                out.push(work(x));
                done(k + 1);
            }
        });
        return out;
    }
    let next = AtomicUsize::new(0);
    let finished = AtomicUsize::new(0);
    let out: std::sync::Mutex<Vec<Option<R>>> =
        std::sync::Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                around(&mut || {
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some(x) = items.get(k) else {
                            return;
                        };
                        let r = work(x);
                        out.lock().expect("not poisoned")[k] = Some(r);
                        done(finished.fetch_add(1, Ordering::Relaxed) + 1);
                    }
                });
            });
        }
    });
    out.into_inner()
        .expect("not poisoned")
        .into_iter()
        .map(|r| r.expect("every item worked"))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::{Path, PathBuf};

    /// The repository's root.
    pub fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The example line with its weather cases (the final conditions'
    /// cases given) and the shipped wire library.
    pub fn example() -> (ohl_line::Line, ohl_cables::Library) {
        let ex = root().join("examples/synthetic-line");
        let mut line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
        let cases = ohl_weather::WeatherCases::load(&ex.join("weather-cases.ohlwc")).unwrap();
        line.set_weather_cases(&cases.cases);
        let library = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
        (line, library)
    }

    #[test]
    fn parallel_keeps_the_order() {
        let items: Vec<usize> = (0..50).collect();
        let count = std::sync::atomic::AtomicUsize::new(0);
        let out = super::parallel(&items, 4, &|f| f(), &|x| x * 2, &|_| {
            count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        assert_eq!(out, (0..50).map(|x| x * 2).collect::<Vec<_>>());
        assert_eq!(count.into_inner(), 50);
    }
}
