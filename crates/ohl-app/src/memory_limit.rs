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

use eframe::egui;
use ohl_electrical::electric;

/// The key in the application's storage, GB.
const KEY: &str = "calculation.memory_gb";

/// The key of the most jumper cut lengths kept, in the application's
/// storage.
const CUTS_KEY: &str = "calculation.jumper_cuts_most";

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
}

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
