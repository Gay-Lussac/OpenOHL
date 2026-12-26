// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The memory one calculation may take (decided 2026-11-12: "the limit
//! for the maximum RAM of those calculations should be a parameter that
//! can be set for the whole software and it should be able to detect the
//! maximum system RAM available"): today the electric field's tiled
//! floors ([`ohl_electrical::electric::floor_memory`]). Kept with the
//! application, for every project. And the most jumper cut lengths kept
//! between solves (O17, item 14's question 30, decided 2026-12-11: "okay
//! but still keep a limit on the list that can be set to avoid
//! overflows"; [`ohl_line::jumper::set_cuts_most`]).

use std::sync::atomic::{AtomicU64, Ordering};

use eframe::egui;
use ohl_electrical::electric;

use crate::model::Model;

/// The key in the application's storage, GB.
const KEY: &str = "calculation.memory_gb";

/// The key of the most jumper cut lengths kept, in the application's
/// storage.
const CUTS_KEY: &str = "calculation.jumper_cuts_most";

/// The key of the memory for the ground and the LiDAR points, GB (none:
/// the default, [`default_views`]).
const VIEWS_KEY: &str = "views.memory_gb";

/// The most that may be set: this share of the computer's memory (the
/// rest for the system, the application and the other floors solved at
/// the same time).
const SHARE: f64 = 0.75;

/// The limit set (the electric field takes it), from the application's
/// storage.
pub fn load(storage: &dyn eframe::Storage) {
    let gb = storage
        .get_string(KEY)
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);
    electric::set_floor_memory(gb.map(|g| g.min(most_gb()) * 1e9));
    set_views(
        storage
            .get_string(VIEWS_KEY)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0),
    );
    let cuts = storage
        .get_string(CUTS_KEY)
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| *n > 0);
    ohl_line::jumper::set_cuts_most(cuts);
}

/// Writes the limits in force.
pub fn save(storage: &mut dyn eframe::Storage) {
    storage.set_string(KEY, (electric::floor_memory() / 1e9).to_string());
    storage.set_string(CUTS_KEY, ohl_line::jumper::cuts_most().to_string());
    // (The default is not written: it follows the computer.)
    let views = match VIEWS.load(Ordering::Relaxed) {
        0 => String::new(),
        v => (v as f64 / 1e9).to_string(),
    };
    storage.set_string(VIEWS_KEY, views);
}

/// The memory set for the ground and the LiDAR points of the views, bytes
/// (0: the default). Roadmap O52.
static VIEWS: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
thread_local! {
    /// The limit of one test (its window's thread).
    pub static VIEWS_OF_TEST: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// The least that may be set, GB.
const VIEWS_LEAST_GB: f64 = 0.5;

/// The points of the views may always be this many, whatever the ground
/// takes: a view with none would seem to say that there are none.
pub const POINTS_LEAST: u64 = 500_000;

/// What a point of the 3D view takes, bytes: 13 in memory, some 20 on the
/// graphics card (the same memory on many computers), its part of what its
/// node holds. Measured 39 to 48 (2026-12-26,
/// docs/development/performance.md).
const POINT_BYTES: u64 = 45;

/// What the points take for each point drawn, bytes: half as many again
/// are kept ([`crate::octree`]).
const POINT_KEPT_BYTES: f64 = POINT_BYTES as f64 * 1.5;

/// A triangle of a ground in one part (an imported surface), with what is
/// drawn of it, bytes.
const TRIANGLE_BYTES: u64 = 42;

/// The default: half of this computer's memory (4 GB when it could not be
/// found out).
pub fn default_views() -> u64 {
    ohl_core::memory::system_bytes().unwrap_or(8 << 30) / 2
}

/// The memory the ground and the LiDAR points of the views may take,
/// bytes. Read on the window's thread.
pub fn views() -> u64 {
    #[cfg(test)]
    if let Some(v) = VIEWS_OF_TEST.get() {
        return v;
    }
    match VIEWS.load(Ordering::Relaxed) {
        0 => default_views(),
        v => v,
    }
}

/// Sets it, GB (none: the default).
fn set_views(gb: Option<f64>) {
    // (A test's own limit lies below the least: its page would take it into
    // the range, for every other test.)
    #[cfg(test)]
    if VIEWS_OF_TEST.get().is_some() {
        return;
    }
    let most = most_gb().max(VIEWS_LEAST_GB);
    let bytes = gb.map_or(0, |g| (g.clamp(VIEWS_LEAST_GB, most) * 1e9) as u64);
    VIEWS.store(bytes, Ordering::Relaxed);
}

/// What of [`views`] the pieces of the ground may take: all but what is
/// kept for [`POINTS_LEAST`].
pub fn ground_most() -> u64 {
    views().saturating_sub((POINTS_LEAST as f64 * POINT_KEPT_BYTES) as u64)
}

/// About what the ground of `model` takes, bytes, and its pieces.
fn ground(model: &Model) -> (u64, usize) {
    let Some(g) = &model.ground else {
        return (0, 0);
    };
    // (None is made to count them.)
    match g.pieces().len() {
        0 if g.is_part() => (0, 0),
        0 => (g.num_triangles() as u64 * TRIANGLE_BYTES, 0),
        n => (n as u64 * crate::lidar_edit::PIECE_BYTES, n),
    }
}

/// The points the views may draw: what [`views`] leaves beside the ground
/// and the points held, at least [`POINTS_LEAST`].
pub fn points(model: &Model) -> u64 {
    let held = std::mem::size_of_val(model.points.as_slice()) as u64;
    let left = views().saturating_sub(ground(model).0 + held);
    ((left as f64 / POINT_KEPT_BYTES) as u64).max(POINTS_LEAST)
}

/// What the 3D view says where it draws fewer points for the limit
/// ([`crate::octree::StreamStats::memory`]).
pub fn coarser(points: u64) -> String {
    format!(
        "LiDAR points: a coarser share than set, {:.1} million fit in the {:.1} GB for the \
         ground and the points (Calculation options, Memory). The checks read every point.",
        points as f64 / 1e6,
        views() as f64 / 1e9
    )
}

/// The setting of the memory for the ground and the LiDAR points: the
/// limit, what they take now, what it does.
pub fn views_ui(ui: &mut egui::Ui, model: &Model, drawn: Option<crate::octree::StreamStats>) {
    let mut gb = views() as f64 / 1e9;
    let most = most_gb().max(VIEWS_LEAST_GB);
    ui.horizontal_wrapped(|ui| {
        ui.label("Memory for the ground and the LiDAR points");
        let r = crate::style::field(
            ui,
            egui::DragValue::new(&mut gb)
                .range(VIEWS_LEAST_GB..=most)
                .speed(0.1)
                .max_decimals(1)
                .suffix(" GB"),
        )
        .on_hover_text(VIEWS_HELP);
        if r.changed() {
            set_views(Some(gb));
        }
        if VIEWS.load(Ordering::Relaxed) != 0
            && ui
                .small_button("Default")
                .on_hover_text("Half of this computer's memory")
                .clicked()
        {
            set_views(None);
        }
        ui.label(
            egui::RichText::new(match ohl_core::memory::system_bytes() {
                Some(b) => format!(
                    "this computer: {:.0} GB (at most {most:.1} GB offered); default half of it",
                    b as f64 / 1e9
                ),
                None => format!(
                    "this computer's memory not found out; default {:.1} GB",
                    default_views() as f64 / 1e9
                ),
            })
            .small()
            .weak(),
        );
    });
    let there = model.ground.as_ref().map(|g| g.pieces());
    let there = there.unwrap_or_default();
    let (mut bytes, pieces) = ground(model);
    // (Counted, not reckoned.)
    let counted: usize = there.iter().map(|p| p.bytes()).sum();
    if pieces > 0 {
        bytes = counted as u64;
    }
    let kept = drawn.map_or(0, |s| s.cached.1);
    let mut now = format!("Now about {:.2} GB of ground", bytes as f64 / 1e9);
    if pieces > 0 {
        now += &format!(" ({pieces} pieces of 1 km)");
    }
    let besides = ohl_terrain::pieces::held().1.saturating_sub(counted);
    if besides > 5_000_000 {
        now += &format!(
            ", {:.2} GB more held by work that is running",
            besides as f64 / 1e9
        );
    }
    now += &format!(
        " and {:.2} GB of points ({:.1} million kept); the 3D view may draw up to {:.1} million \
         points. {VIEWS_EFFECT}",
        (kept * POINT_BYTES) as f64 / 1e9,
        kept as f64 / 1e6,
        points(model) as f64 / 1e6,
    );
    ui.label(egui::RichText::new(now).small().weak());
    if let Some(all) = program_now(ui.ctx()) {
        ui.label(
            egui::RichText::new(format!(
                "The whole program now: {:.1} GB, with what the system moved to the disk or \
                 compressed (asked every 10 s while this is open).",
                all as f64 / 1e9
            ))
            .small()
            .weak(),
        );
    }
}

/// How often the program's memory is asked while it is shown.
const ASKED_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// What the whole program takes now, bytes, as the system last said: asked
/// on a thread (0.4 to 0.8 s on macOS, where a program of the system
/// answers), again [`ASKED_EVERY`]. None: not answered yet, or not known on
/// this system.
fn program_now(ctx: &egui::Context) -> Option<u64> {
    use std::sync::Mutex;
    use std::time::Instant;
    /// When it was asked, and the answer.
    static SAID: Mutex<(Option<Instant>, Option<u64>)> = Mutex::new((None, None));
    // (The tests' pictures show no number of this computer.)
    if cfg!(test) {
        return None;
    }
    ctx.request_repaint_after(ASKED_EVERY);
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.0.is_none_or(|at| at.elapsed() >= ASKED_EVERY) {
        said.0 = Some(Instant::now());
        let ctx = ctx.clone();
        crate::off_thread::spawn("the program's memory asked", None, move || {
            let now = program_bytes();
            SAID.lock().unwrap_or_else(|e| e.into_inner()).1 = now;
            ctx.request_repaint();
        });
    }
    said.1
}

/// What this program takes, bytes: its own memory, with what of it is on
/// the disk.
#[cfg(target_os = "macos")]
fn program_bytes() -> Option<u64> {
    let id = std::process::id().to_string();
    let out = std::process::Command::new("/usr/bin/top")
        .args(["-l", "1", "-pid", &id, "-stats", "mem"])
        .output()
        .ok()?;
    of_top(&String::from_utf8_lossy(&out.stdout))
}

/// The memory in the last line of `top -stats mem`: "33G", "1824K+".
#[cfg(any(target_os = "macos", test))]
fn of_top(said: &str) -> Option<u64> {
    let last = said.lines().rfind(|l| !l.trim().is_empty())?.trim();
    let last = last.trim_end_matches(['+', '-']);
    let digits = last.trim_end_matches(|c: char| !c.is_ascii_digit());
    let unit = match &last[digits.len()..] {
        "B" | "" => 1,
        "K" => 1 << 10,
        "M" => 1 << 20,
        "G" => 1 << 30,
        _ => return None,
    };
    Some(digits.parse::<u64>().ok()? * unit)
}

/// As above.
#[cfg(target_os = "linux")]
fn program_bytes() -> Option<u64> {
    let said = std::fs::read_to_string("/proc/self/status").ok()?;
    let of = |name: &str| -> Option<u64> {
        let line = said.lines().find_map(|l| l.strip_prefix(name))?;
        line.trim().strip_suffix("kB")?.trim().parse().ok()
    };
    Some((of("VmRSS:")? + of("VmSwap:").unwrap_or(0)) * 1024)
}

/// As above.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn program_bytes() -> Option<u64> {
    None
}

/// The effect of the memory for the ground and the points, measured.
const VIEWS_EFFECT: &str = "Changes what is drawn, never a result: the checks read their points \
    from the project and give the same numbers at any limit. Measured on an invented line \
    with 88 pieces of ground and 6.5 million points in view: at 2 GB and more all drawn, at \
    1 GB 2.4 million, at 0.5 GB the ground refused.";

/// What the memory for the ground and the points does (the setting's
/// help).
const VIEWS_HELP: &str = "The ground near the routes worked on comes first and is never \
    coarsened: the checks take it. The pieces of the ground elsewhere are let go beyond the \
    limit (made again when asked for), and the 3D view's LiDAR points get what is left: fewer \
    than the point budget of the Level of detail page asks for where that is little, and the \
    view says so. Where the ground of the routes worked on alone does not fit it is not made, \
    the checks say why and do not run: tick fewer routes or raise the limit. A surface \
    imported in one part is counted, never refused. What a check holds while it runs is not \
    counted. Kept for every project on this computer.";

/// The most jumper cut lengths that may be set.
const CUTS_RANGE: std::ops::RangeInclusive<usize> = 1_000..=100_000_000;

/// The setting's row for the jumpers' cut lengths kept: the most, what is
/// kept now and the memory it takes, what it does (only the time).
pub fn cuts_ui(ui: &mut egui::Ui) {
    use ohl_line::jumper;
    let mut most = jumper::cuts_most();
    let kept = jumper::cuts_kept();
    ui.horizontal(|ui| {
        ui.label("Jumper cut lengths kept at most");
        let r = crate::style::field(
            ui,
            egui::DragValue::new(&mut most)
                .range(CUTS_RANGE)
                .speed(1_000.0),
        )
        .on_hover_text(CUTS_HELP);
        if r.changed() {
            jumper::set_cuts_most(Some(most));
        }
    });
    ui.label(
        egui::RichText::new(format!(
            "Now {} kept ({} of them from earlier runs), about {:.1} MB (up to {} for the largest line solved, {} jumpers); \
             {} at most take about {:.0} MB (default {}). Changes the time only, never the \
             results.",
            kept.entries,
            kept.known,
            kept.bytes as f64 / 1e6,
            kept.limit,
            kept.jumpers,
            most,
            jumper::cuts_memory(most) as f64 / 1e6,
            jumper::CUTS_MOST,
        ))
        .small()
        .weak(),
    );
}

/// What the jumpers' cut lengths kept do (the setting's help).
const CUTS_HELP: &str = "A jumper given by its sag is cut once (its length found in still \
    air) and the length kept until something it depends on changes. The memo keeps about \
    twice the jumpers of the largest line solved (at least 20 000), never more than this \
    number; when full, the least recently used are dropped. Lower: less memory (42–50 bytes \
    per cut), and on a model with more jumpers than kept the cuts dropped are made again in \
    the next weather case (measured: about 2.5–3 ms per jumper; a 2 000-pylon synthetic \
    country's second case 4.4 s with its cuts kept, 21 s with every cut made again). Never a \
    different result: a cut made again is the same length. Kept for every project. The \
    lengths are also kept on this computer between runs (jumper-cuts.bin in OpenOHL's cache \
    folder, 6 MB at most; it may be deleted).";

/// The most that may be set, GB: [`SHARE`] of this computer's memory
/// (64 GB when it could not be found out).
pub fn most_gb() -> f64 {
    ohl_core::memory::system_bytes().map_or(64.0, |b| (b as f64 / 1e9 * SHARE).max(0.5))
}

/// The setting's row: the limit, this computer's memory, what it does.
pub fn ui(ui: &mut egui::Ui) {
    let mut gb = electric::floor_memory() / 1e9;
    let most = most_gb();
    ui.horizontal(|ui| {
        ui.label("Memory one calculation may take");
        let r = crate::style::field(
            ui,
            egui::DragValue::new(&mut gb)
                .range(0.5..=most)
                .speed(0.1)
                .max_decimals(1)
                .suffix(" GB"),
        )
        .on_hover_text(
            "Electric field on the tiled floor: a floor needing more is refused before the \
             run starts (coarser tiles, a smaller width or reach, or the plane under each \
             point). Larger: finer tiles allowed, but the computer slows down or stops \
             once the memory runs out. Kept for every project.",
        );
        if r.changed() {
            electric::set_floor_memory(Some(gb * 1e9));
        }
        ui.label(
            egui::RichText::new(match ohl_core::memory::system_bytes() {
                Some(b) => format!(
                    "this computer: {:.0} GB (at most {most:.1} GB offered); default {:.0} GB",
                    b as f64 / 1e9,
                    electric::FLOOR_MEMORY / 1e9
                ),
                None => format!(
                    "this computer's memory not found out; default {:.0} GB",
                    electric::FLOOR_MEMORY / 1e9
                ),
            })
            .small()
            .weak(),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system's words for a program's memory.
    #[test]
    fn the_memory_of_the_program_is_read() {
        let said = |v: &str| of_top(&format!("Processes: 1 total\n\nMEM  \n{v}\n"));
        assert_eq!(said("1824K"), Some(1824 << 10));
        assert_eq!(said("33G+"), Some(33 << 30));
        assert_eq!(said("712M-"), Some(712 << 20));
        assert_eq!(said("N/A"), None);
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        assert!(program_bytes().is_some_and(|b| b > 1_000_000));
    }
}
